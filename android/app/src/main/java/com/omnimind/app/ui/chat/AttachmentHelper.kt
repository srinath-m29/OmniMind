package com.omnimind.app.ui.chat

import android.content.ContentResolver
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.provider.OpenableColumns
import android.util.Base64
import com.omnimind.app.bridge.ChatAttachmentDto
import java.io.ByteArrayOutputStream
import java.util.UUID

object AttachmentReader {
    private const val MAX_IMAGE_DIM = 1024
    private const val MAX_TEXT_CHARS = 160_000
    private const val MAX_BINARY_BYTES = 10L * 1024L * 1024L

    private val TEXT_EXTENSIONS = setOf(
        "txt", "md", "markdown", "csv", "tsv", "json", "jsonl", "yaml", "yml",
        "xml", "html", "htm", "css", "js", "jsx", "mjs", "ts", "tsx", "py",
        "kt", "kts", "java", "rs", "toml", "go", "c", "cpp", "cc", "h", "hpp",
        "cs", "rb", "php", "sh", "bat", "ps1", "sql", "log", "ini", "cfg", "conf",
        "gradle", "properties", "env", "svg"
    )

    fun readFromUri(context: Context, uri: Uri): ChatAttachmentDto {
        val resolver = context.contentResolver
        val (name, reportedSize) = queryMeta(resolver, uri)
        val mime = resolveMimeType(resolver, uri, name)
        val ext = name.substringAfterLast('.', "").lowercase()

        return when {
            mime.startsWith("image/") -> readImage(resolver, uri, name, mime)
            mime.startsWith("text/") ||
                mime == "application/json" ||
                mime == "application/xml" ||
                mime == "application/javascript" ||
                ext in TEXT_EXTENSIONS -> readTextFile(resolver, uri, name, mime)
            mime.startsWith("audio/") -> readBinaryFile(resolver, uri, name, mime, "audio", reportedSize)
            mime.startsWith("video/") -> readBinaryFile(resolver, uri, name, mime, "video", reportedSize)
            else -> readBinaryFile(resolver, uri, name, mime, "file", reportedSize)
        }
    }

    private fun queryMeta(resolver: ContentResolver, uri: Uri): Pair<String, Long> {
        var name = uri.lastPathSegment?.substringAfterLast('/') ?: "attachment"
        var size = 0L
        resolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)
            ?.use { cursor ->
                if (cursor.moveToFirst()) {
                    val nameIdx = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                    val sizeIdx = cursor.getColumnIndex(OpenableColumns.SIZE)
                    if (nameIdx >= 0) {
                        cursor.getString(nameIdx)?.takeIf { it.isNotBlank() }?.let { name = it }
                    }
                    if (sizeIdx >= 0 && !cursor.isNull(sizeIdx)) {
                        size = cursor.getLong(sizeIdx)
                    }
                }
            }
        return name to size
    }

    private fun resolveMimeType(resolver: ContentResolver, uri: Uri, name: String): String {
        val detected = resolver.getType(uri)
        if (!detected.isNullOrBlank() && detected != "application/octet-stream") {
            return detected
        }
        return when (name.substringAfterLast('.', "").lowercase()) {
            "jpg", "jpeg" -> "image/jpeg"
            "png" -> "image/png"
            "webp" -> "image/webp"
            "gif" -> "image/gif"
            "pdf" -> "application/pdf"
            "json" -> "application/json"
            "csv" -> "text/csv"
            "md", "markdown" -> "text/markdown"
            "txt", "log", "kt", "rs", "py", "js", "ts", "java", "xml", "html", "yaml", "yml" -> "text/plain"
            "mp3" -> "audio/mpeg"
            "wav" -> "audio/wav"
            "m4a" -> "audio/mp4"
            "mp4" -> "video/mp4"
            else -> detected ?: "application/octet-stream"
        }
    }

    private fun readImage(
        resolver: ContentResolver,
        uri: Uri,
        name: String,
        mime: String
    ): ChatAttachmentDto {
        val rawBytes = resolver.openInputStream(uri)?.use { it.readBytes() }
            ?: throw IllegalStateException("Unable to read image: $name")

        val bounds = BitmapFactory.Options().apply { inJustDecodeBounds = true }
        BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size, bounds)
        val longest = maxOf(bounds.outWidth, bounds.outHeight)
        var sample = 1
        while (longest > 0 && longest / sample > MAX_IMAGE_DIM * 2) {
            sample *= 2
        }

        val decodeOpts = BitmapFactory.Options().apply { inSampleSize = sample }
        val decoded = BitmapFactory.decodeByteArray(rawBytes, 0, rawBytes.size, decodeOpts)
            ?: throw IllegalStateException("Unsupported image format: $name")

        val scaled = if (maxOf(decoded.width, decoded.height) > MAX_IMAGE_DIM) {
            val ratio = MAX_IMAGE_DIM.toFloat() / maxOf(decoded.width, decoded.height).toFloat()
            val w = (decoded.width * ratio).toInt().coerceAtLeast(1)
            val h = (decoded.height * ratio).toInt().coerceAtLeast(1)
            Bitmap.createScaledBitmap(decoded, w, h, true).also {
                if (it != decoded) decoded.recycle()
            }
        } else {
            decoded
        }

        val outBytes = ByteArrayOutputStream()
        val outMime = if (mime == "image/png" && rawBytes.size < 350_000 && scaled == decoded) {
            scaled.compress(Bitmap.CompressFormat.PNG, 100, outBytes)
            "image/png"
        } else {
            scaled.compress(Bitmap.CompressFormat.JPEG, 80, outBytes)
            "image/jpeg"
        }
        scaled.recycle()

        val compressed = outBytes.toByteArray()
        val b64 = Base64.encodeToString(compressed, Base64.NO_WRAP)
        return ChatAttachmentDto(
            id = UUID.randomUUID().toString(),
            name = name,
            mimeType = outMime,
            kind = "image",
            sizeBytes = compressed.size.toLong(),
            base64Data = b64,
            textContent = null
        )
    }

    private fun readTextFile(
        resolver: ContentResolver,
        uri: Uri,
        name: String,
        mime: String
    ): ChatAttachmentDto {
        val raw = resolver.openInputStream(uri)?.use { stream ->
            stream.bufferedReader(Charsets.UTF_8).readText()
        } ?: throw IllegalStateException("Unable to read file: $name")

        val text = if (raw.length > MAX_TEXT_CHARS) {
            raw.take(MAX_TEXT_CHARS) + "\n...[truncated at $MAX_TEXT_CHARS chars]"
        } else {
            raw
        }

        return ChatAttachmentDto(
            id = UUID.randomUUID().toString(),
            name = name,
            mimeType = mime,
            kind = "text_file",
            sizeBytes = raw.toByteArray(Charsets.UTF_8).size.toLong(),
            base64Data = null,
            textContent = text
        )
    }

    private fun readBinaryFile(
        resolver: ContentResolver,
        uri: Uri,
        name: String,
        mime: String,
        kind: String,
        reportedSize: Long
    ): ChatAttachmentDto {
        if (reportedSize > MAX_BINARY_BYTES) {
            throw IllegalStateException("$name exceeds 10 MB attachment limit")
        }
        val bytes = resolver.openInputStream(uri)?.use { it.readBytes() }
            ?: throw IllegalStateException("Unable to read file: $name")
        if (bytes.size.toLong() > MAX_BINARY_BYTES) {
            throw IllegalStateException("$name exceeds 10 MB attachment limit")
        }
        val b64 = Base64.encodeToString(bytes, Base64.NO_WRAP)
        return ChatAttachmentDto(
            id = UUID.randomUUID().toString(),
            name = name,
            mimeType = mime,
            kind = kind,
            sizeBytes = bytes.size.toLong(),
            base64Data = b64,
            textContent = null
        )
    }
}

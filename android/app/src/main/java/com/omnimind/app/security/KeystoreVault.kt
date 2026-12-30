package com.omnimind.app.security

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import java.security.SecureRandom
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

/**
 * Generates and protects a 256-bit AES master key for the Rust SQLite vault
 * using Android Hardware Keystore.
 */
object KeystoreVault {
    private const val KEYSTORE_PROVIDER = "AndroidKeyStore"
    private const val KEY_ALIAS = "omnimind_vault_wrapping_key"
    private const val PREFS_NAME = "omnimind_vault_prefs"
    private const val PREF_CIPHERTEXT = "wrapped_master_key"
    private const val PREF_IV = "wrapped_master_iv"

    fun getOrCreateMasterKeyBase64(context: Context): String {
        val prefs = context.getSharedPreferences(PREFS_NAME, Context.MODE_PRIVATE)
        val existingCt = prefs.getString(PREF_CIPHERTEXT, null)
        val existingIv = prefs.getString(PREF_IV, null)
        val wrappingKey = getOrCreateWrappingKey()

        if (existingCt != null && existingIv != null) {
            return unwrapMasterKey(wrappingKey, existingCt, existingIv)
        }

        val rawMaster = ByteArray(32)
        SecureRandom().nextBytes(rawMaster)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, wrappingKey)
        val ct = cipher.doFinal(rawMaster)
        val iv = cipher.iv

        prefs.edit()
            .putString(PREF_CIPHERTEXT, Base64.encodeToString(ct, Base64.NO_WRAP))
            .putString(PREF_IV, Base64.encodeToString(iv, Base64.NO_WRAP))
            .apply()

        return Base64.encodeToString(rawMaster, Base64.NO_WRAP)
    }

    private fun unwrapMasterKey(
        wrappingKey: SecretKey,
        ctB64: String,
        ivB64: String
    ): String {
        val ct = Base64.decode(ctB64, Base64.NO_WRAP)
        val iv = Base64.decode(ivB64, Base64.NO_WRAP)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, wrappingKey, GCMParameterSpec(128, iv))
        val rawMaster = cipher.doFinal(ct)
        return Base64.encodeToString(rawMaster, Base64.NO_WRAP)
    }

    private fun getOrCreateWrappingKey(): SecretKey {
        val ks = KeyStore.getInstance(KEYSTORE_PROVIDER).apply { load(null) }
        val existing = ks.getEntry(KEY_ALIAS, null) as? KeyStore.SecretKeyEntry
        if (existing != null) return existing.secretKey

        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, KEYSTORE_PROVIDER)
        val spec = KeyGenParameterSpec.Builder(
            KEY_ALIAS,
            KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
        )
            .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
            .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
            .setKeySize(256)
            .build()
        generator.init(spec)
        return generator.generateKey()
    }
}

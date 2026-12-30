# Keep JNI bridge classes and callback methods invoked from Rust omnimind-ffi
-keep class com.omnimind.app.bridge.RustBridge { *; }
-keep interface com.omnimind.app.bridge.StreamCallback { *; }
-keep class com.omnimind.app.bridge.** { *; }

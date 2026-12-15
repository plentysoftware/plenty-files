# plenty-shell's classes are called from Rust over JNI by name (storage, secrets, pickers, the family door): never
# renamed or dropped. The app's own stubs (SettingsEntry, ConnectJoinActivity) are named in the manifest.
-keep class org.plentysoftware.shell.** { *; }
-keep class org.plentysoftware.files.** { *; }
-keep class org.plentysoftware.connect.** { *; }
# zxing-android-embedded's ScanContract names androidx.activity's ActivityResultContract, which isn't in the app
# (Plenty Core's shell starts the scanner by intent, never through ScanContract)
-dontwarn androidx.activity.result.contract.ActivityResultContract

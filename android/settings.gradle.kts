// Plenty Files' Android wrapper: no code of its own. Android's NativeActivity starts the Rust library (built by
// `cargo ndk` into ../crates/app/jniLibs); plenty-shell's classes do the rest.
pluginManagement {
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}
dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
}
rootProject.name = "plenty-files"
include(":app")
include(":shell")
project(":shell").projectDir = file("../plenty-core/crates/plenty-shell/android")
// SMB shares (Plenty Core 0.33.0's client, shared with Plenty Music)
include(":shell-smb")
project(":shell-smb").projectDir = file("../plenty-core/crates/plenty-shell/android-smb")

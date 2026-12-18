import java.util.Properties

plugins { id("com.android.application") }

// the version, as 0.20.4 kept it: raising VERSION_NAME on main makes a release (.github/workflows/release.yml)
val props = Properties().apply { file("../../gradle.properties").inputStream().use { load(it) } }

// The emulator checks (screens, household) build with :app:checkDebug or :app:checkRelease: the Rust
// library for x86_64 first (tools/build-rust.sh), then one APK, not split by processor
val checkBuild = gradle.startParameter.taskNames.any { it.contains("checkDebug") || it.contains("checkRelease") }

android {
    namespace = "org.plentysoftware.files"
    compileSdk = 36
    defaultConfig {
        // the same app ID as 0.20.4, so the update keeps everything (Plenty Core guide §17)
        applicationId = "org.plentysoftware.files"
        minSdk = 26
        targetSdk = 36
        versionCode = props.getProperty("VERSION_CODE").toInt()
        versionName = props.getProperty("VERSION_NAME")
    }
    sourceSets["main"].jniLibs.directories.add("../../crates/app/jniLibs")

    // releases are signed with the Plenty Apps key, in GitHub Actions only (its secrets)
    signingConfigs {
        // debug builds (GitHub's and any computer's) signed with one key kept here (the same as Plenty Talk's), so each
        // new debug build installs over the last on the test phone (each GitHub runner made its own key, and Android
        // refused the update). A debug key is no secret: it signs only the .debug apps, never a release
        getByName("debug") {
            storeFile = file("debug.keystore")
            storePassword = "android"
            keyAlias = "androiddebugkey"
            keyPassword = "android"
        }
        create("release") {
            System.getenv("SIGNING_STORE_FILE")?.let { storeFile = file(it) }
            storePassword = System.getenv("SIGNING_STORE_PASSWORD")
            keyAlias = System.getenv("SIGNING_KEY_ALIAS")
            keyPassword = System.getenv("SIGNING_KEY_PASSWORD")
        }
    }
    packaging { jniLibs { useLegacyPackaging = false } }
    // one APK per phone processor (Declan, 14 December 2026): about a third the size of one APK carrying all three
    splits {
        abi {
            isEnable = !checkBuild
            reset()
            include("armeabi-v7a", "x86_64", "arm64-v8a")
            isUniversalApk = false
        }
    }
    buildTypes {
        // built here to check on the phone: its own ID beside the real app, signed with this computer's key
        debug {
            applicationIdSuffix = ".debug"
        }
        // releases are built and signed with the Plenty Apps key in GitHub Actions only
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            if (System.getenv("SIGNING_STORE_FILE") != null) signingConfig = signingConfigs.getByName("release")
        }
    }
}

dependencies {
    implementation(project(":shell"))
    implementation(project(":shell-smb"))
}

tasks.register<Exec>("buildRust") {
    workingDir = rootProject.projectDir.parentFile
    commandLine("bash", "tools/build-rust.sh")
}
tasks.register("checkDebug") { dependsOn("assembleDebug") }
tasks.register("checkRelease") { dependsOn("assembleRelease") }
if (checkBuild) {
    tasks.named("preBuild") { dependsOn("buildRust") }
}

// Each processor's APK gets its own version code: VERSION_CODE × 10, plus 1 (armeabi-v7a, old 32-bit phones),
// 2 (x86_64, emulators and a few tablets) or 3 (arm64-v8a, nearly every phone). arm64 is highest, so F-Droid gives an
// arm64 phone the arm64 APK; every code (231, 232, 233) is above 0.20.4's 22, so phones that have it update.
val abiCodes = mapOf("armeabi-v7a" to 1, "x86_64" to 2, "arm64-v8a" to 3)
androidComponents {
    onVariants { variant ->
        variant.outputs.forEach { output ->
            val abi = output.filters
                .find { it.filterType == com.android.build.api.variant.FilterConfiguration.FilterType.ABI }
                ?.identifier
            val extra = abiCodes[abi] ?: return@forEach
            output.versionCode.set(props.getProperty("VERSION_CODE").toInt() * 10 + extra)
        }
    }
}

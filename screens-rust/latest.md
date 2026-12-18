# screens-rust: failure

- commit: d49b1e7e7b56c054c2b181469887c44200ff4764
- ref: rust
- run: https://github.com/plentysoftware/plenty-files/actions/runs/50382215956
- time: 2026-12-18T20:49:27Z

## Errors
```
FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:packageDebug' (registered by plugin 'com.android.internal.application').
> Multiple task action failures occurred:
   > A failure occurred while executing com.android.build.gradle.tasks.PackageAndroidArtifact$IncrementalSplitterRunnable
   > A failure occurred while executing com.android.build.gradle.tasks.PackageAndroidArtifact$IncrementalSplitterRunnable
   > A failure occurred while executing com.android.build.gradle.tasks.PackageAndroidArtifact$IncrementalSplitterRunnable
```
## End of the log
```
> Task :app:generateDebugGlobalSynthetics
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :shell-smb:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell-smb:bundleLibRuntimeToDirDebug
> Task :shell:bundleLibRuntimeToDirDebug
> Task :shell:writeDebugAarMetadata
> Task :shell-smb:writeDebugAarMetadata
> Task :app:checkDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:compileDebugNavigationResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug

> Task :shell:processDebugManifest
/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:108:9-109:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:108 to replace other declarations but no other declaration present

> Task :shell-smb:extractDeepLinksDebug
> Task :shell-smb:processDebugManifest
> Task :app:mergeDebugResources

> Task :app:processDebugMainManifest
/home/runner/work/plenty-files/plenty-files/android/app/src/main/AndroidManifest.xml:25:37-70 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.
/home/runner/work/plenty-files/plenty-files/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.USE_FINGERPRINT was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present
/home/runner/work/plenty-files/plenty-files/android/app/src/debug/AndroidManifest.xml Warning:
	uses-permission#android.permission.REQUEST_IGNORE_BATTERY_OPTIMIZATIONS was tagged at AndroidManifest.xml:0 to remove other declarations but no other declaration present

> Task :app:processDebugManifest
> Task :app:processDebugManifestForPackage
> Task :shell:mapDebugSourceSetPaths
> Task :shell-smb:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources
> Task :shell-smb:compileDebugLibraryResources
> Task :app:mergeLibDexDebug
> Task :app:mergeDebugJniLibFolders
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell-smb:mergeDebugJniLibFolders
> Task :shell-smb:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :shell-smb:copyDebugJniLibsProjectOnly
> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :shell:checkDebugAarMetadata
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :app:mergeDebugNativeLibs
> Task :shell:copyDebugJniLibsProjectAndLocalJars
> Task :app:processDebugResources

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libocrs.so, libplenty_files.so, librten.so, libsevenz_rust2.so. Run with --info option to learn more.

> Task :app:mergeExtDexDebug
> Task :shell:extractDebugAnnotations
> Task :app:dexBuilderDebug
> Task :shell:extractDeepLinksForAarDebug
> Task :app:mergeProjectDexDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :shell:mergeDebugConsumerProguardFiles
> Task :shell:prepareDebugArtProfile
> Task :shell:mergeDebugJavaResource
> Task :shell-smb:checkDebugAarMetadata
> Task :shell:prepareLintJarForPublish
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug
> Task :shell-smb:stripDebugDebugSymbols NO-SOURCE
> Task :shell-smb:extractDebugAnnotations
> Task :shell-smb:extractDeepLinksForAarDebug
> Task :shell-smb:mergeDebugGeneratedProguardFiles
> Task :shell-smb:mergeDebugConsumerProguardFiles
> Task :shell-smb:prepareDebugArtProfile
> Task :shell-smb:prepareLintJarForPublish
> Task :shell-smb:copyDebugJniLibsProjectAndLocalJars
> Task :shell-smb:mergeDebugJavaResource
> Task :shell-smb:syncDebugLibJars
> Task :shell-smb:bundleDebugAar
> Task :shell-smb:assembleDebug

> Task :app:packageDebug
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:packageDebug FAILED
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1797626880512.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-files/plenty-files/android/build/reports/problems/problems-report.html

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:packageDebug' (registered by plugin 'com.android.internal.application').
> Multiple task action failures occurred:
   > A failure occurred while executing com.android.build.gradle.tasks.PackageAndroidArtifact$IncrementalSplitterRunnable
   > A failure occurred while executing com.android.build.gradle.tasks.PackageAndroidArtifact$IncrementalSplitterRunnable
   > A failure occurred while executing com.android.build.gradle.tasks.PackageAndroidArtifact$IncrementalSplitterRunnable

* Try:
> Run with --stacktrace option to get the stack trace.
> Run with --info or --debug option to get more log output.
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
> Get more help at https://help.gradle.org.

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD FAILED in 45s
90 actionable tasks: 90 executed
```

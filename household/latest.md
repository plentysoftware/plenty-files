# household: cancelled

- commit: c3a6b9c15892bedbb2a8818a73c12dcd3cb6bdc7
- ref: main
- run: https://github.com/plentysoftware/plenty-files/actions/runs/52546534064
- time: 2026-12-29T15:38:19Z

## Errors
```
```
## End of the log
```
   Compiling plenty-backup v0.34.8 (/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/plenty-core/crates/plenty-backup)
   Compiling slint-macros v1.20.0 (/home/runner/work/plenty-files/plenty-files/.household/slint/api/rs/macros)
   Compiling plenty-shell v0.34.8 (/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/plenty-core/crates/plenty-shell)
   Compiling slint v1.20.0 (/home/runner/work/plenty-files/plenty-files/.household/slint/api/rs/slint)
   Compiling connect-api v0.35.6 (/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/crates/api)
    Finished `release` profile [optimized] target(s) in 3m 18s
     Copying libraries to /home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/crates/app/jniLibs
To honour the JVM settings for this build a single-use Daemon process will be forked. For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/gradle_daemon.html#sec:disabling_the_daemon in the Gradle documentation.
Daemon will be stopped at the end of the build 
> Task :app:preBuild UP-TO-DATE
> Task :app:preDebugBuild UP-TO-DATE
> Task :app:mergeDebugNativeDebugMetadata NO-SOURCE
> Task :app:generateDebugResources
> Task :app:packageDebugResources
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preDebugBuild UP-TO-DATE
> Task :shell:processDebugNavigationResources
> Task :app:processDebugNavigationResources
> Task :shell:generateDebugResources
> Task :shell:packageDebugResources
> Task :app:parseDebugLocalResources
> Task :shell:parseDebugLocalResources
> Task :app:generateDebugRFile
> Task :shell:generateDebugRFile
> Task :shell:javaPreCompileDebug
> Task :shell:compileDebugKotlin NO-SOURCE

> Task :shell:compileDebugJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :app:javaPreCompileDebug
> Task :app:generateDebugAssets UP-TO-DATE
> Task :shell:generateDebugAssets UP-TO-DATE
> Task :shell:bundleLibCompileToJarDebug
> Task :shell:mergeDebugAssets
> Task :app:compileDebugKotlin NO-SOURCE
> Task :app:compileDebugJavaWithJavac
> Task :app:mergeDebugAssets
> Task :app:compressDebugAssets
> Task :app:generateDebugGlobalSynthetics
> Task :app:compressDebugJavaRes NO-SOURCE
> Task :shell:compressDebugJavaRes NO-SOURCE
> Task :app:mergeDebugJavaResource
> Task :app:desugarDebugFileDependencies
> Task :app:checkDebugDuplicateClasses
> Task :shell:bundleLibRuntimeToDirDebug
> Task :app:mergeExtDexDebug
> Task :shell:writeDebugAarMetadata
> Task :app:checkDebugAarMetadata
> Task :app:mapDebugSourceSetPaths
> Task :app:compileDebugNavigationResources
> Task :app:mergeDebugResources
> Task :app:createDebugCompatibleScreenManifests
> Task :app:extractDeepLinksDebug
> Task :shell:extractDeepLinksDebug
> Task :app:mergeLibDexDebug
> Task :shell:mapDebugSourceSetPaths
> Task :shell:compileDebugLibraryResources

> Task :shell:processDebugManifest
/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:139:9-140:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:139 to replace other declarations but no other declaration present

> Task :app:mergeDebugJniLibFolders

> Task :app:processDebugMainManifest
/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/android/app/src/main/AndroidManifest.xml:7:86-119 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processDebugManifest
> Task :shell:mergeDebugJniLibFolders
> Task :shell:mergeDebugNativeLibs NO-SOURCE
> Task :shell:copyDebugJniLibsProjectOnly
> Task :app:processDebugManifestForPackage
> Task :app:mergeDebugNativeLibs

> Task :app:stripDebugDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_connect.so. Run with --info option to learn more.

> Task :app:validateSigningDebug
> Task :app:writeDebugAppMetadata
> Task :app:writeDebugSigningConfigVersions
> Task :shell:checkDebugAarMetadata
> Task :shell:stripDebugDebugSymbols NO-SOURCE
> Task :shell:copyDebugJniLibsProjectAndLocalJars
> Task :app:processDebugResources
> Task :shell:extractDebugAnnotations
> Task :app:dexBuilderDebug
> Task :shell:extractDeepLinksForAarDebug
> Task :shell:mergeDebugGeneratedProguardFiles
> Task :shell:mergeDebugConsumerProguardFiles
> Task :app:mergeProjectDexDebug
> Task :shell:prepareDebugArtProfile
> Task :shell:prepareLintJarForPublish
> Task :shell:mergeDebugJavaResource
> Task :shell:syncDebugLibJars
> Task :shell:bundleDebugAar
> Task :shell:assembleDebug

> Task :app:packageDebug
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:createDebugApkListingFileRedirect
> Task :app:assembleDebug
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1798556934950.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 28s
63 actionable tasks: 63 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
```

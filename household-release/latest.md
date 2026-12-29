# household-release: cancelled

- commit: c3a6b9c15892bedbb2a8818a73c12dcd3cb6bdc7
- ref: main
- run: https://github.com/plentysoftware/plenty-files/actions/runs/52546534064
- time: 2026-12-29T15:38:21Z

## Errors
```
```
## End of the log
```
> Task :shell:processReleaseNavigationResources

> Task :app:stripReleaseDebugSymbols
Unable to strip the following libraries, packaging them as they are: libplenty_connect.so. Run with --info option to learn more.

> Task :app:extractReleaseNativeSymbolTables
> Task :app:mergeReleaseNativeDebugMetadata NO-SOURCE
> Task :shell:javaPreCompileRelease
> Task :shell:parseReleaseLocalResources
> Task :app:checkReleaseDuplicateClasses
> Task :app:generateReleaseResources
> Task :app:packageReleaseResources
> Task :shell:generateReleaseRFile
> Task :app:processReleaseNavigationResources
> Task :shell:compileReleaseKotlin NO-SOURCE

> Task :shell:compileReleaseJavaWithJavac
Note: Some input files use or override a deprecated API.
Note: Recompile with -Xlint:deprecation for details.

> Task :shell:mergeReleaseGeneratedProguardFiles
> Task :shell:exportReleaseConsumerProguardFiles
> Task :app:parseReleaseLocalResources
> Task :app:generateReleaseRFile
> Task :shell:bundleLibCompileToJarRelease
> Task :app:javaPreCompileRelease
> Task :app:compileReleaseKotlin NO-SOURCE
> Task :app:compileReleaseJavaWithJavac
> Task :shell:prepareReleaseArtProfile
> Task :app:mergeReleaseArtProfile
> Task :shell:writeReleaseAarMetadata
> Task :app:mapReleaseSourceSetPaths
> Task :app:checkReleaseAarMetadata
> Task :app:compileReleaseNavigationResources
> Task :app:createReleaseCompatibleScreenManifests
> Task :app:extractDeepLinksRelease
> Task :shell:extractDeepLinksRelease
> Task :app:mergeReleaseResources

> Task :shell:processReleaseManifest
/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/plenty-core/crates/plenty-shell/android/src/main/AndroidManifest.xml:139:9-140:96 Warning:
	activity#com.journeyapps.barcodescanner.CaptureActivity@android:screenOrientation was tagged at AndroidManifest.xml:139 to replace other declarations but no other declaration present

> Task :shell:mapReleaseSourceSetPaths

> Task :app:processReleaseMainManifest
/home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/android/app/src/main/AndroidManifest.xml:7:86-119 Warning:
	android:extractNativeLibs should not be specified in this source AndroidManifest.xml file. See https://d.android.com/guide/topics/manifest/application-element#extractNativeLibs for more information.
The AGP Upgrade Assistant can remove the attribute from the AndroidManifest.xml file and update the build file accordingly. See https://d.android.com/studio/build/agp-upgrade-assistant for more information.

> Task :app:processReleaseManifest
> Task :app:processReleaseManifestForPackage
> Task :shell:compileReleaseLibraryResources
> Task :shell:bundleLibRuntimeToJarRelease
> Task :app:extractProguardFiles
> Task :app:compressReleaseJavaRes NO-SOURCE
> Task :shell:compressReleaseJavaRes NO-SOURCE
> Task :app:mergeReleaseJavaResource
> Task :app:mergeReleaseStartupProfile
> Task :app:generateReleaseAssets UP-TO-DATE
> Task :shell:generateReleaseAssets UP-TO-DATE
> Task :shell:mergeReleaseAssets
> Task :app:mergeReleaseAssets
> Task :app:compressReleaseAssets
> Task :app:extractReleaseVersionControlInfo
> Task :shell:createFullJarRelease
> Task :shell:extractProguardFiles
> Task :app:processReleaseResources
> Task :shell:generateReleaseLintModel
> Task :app:mergeReleaseGeneratedProguardFiles
> Task :shell:prepareLintJarForPublish
> Task :app:expandReleaseArtProfileWildcards
> Task :app:generateReleaseLintVitalReportModel
> Task :shell:checkReleaseAarMetadata
> Task :shell:extractDeepLinksForAarRelease
> Task :shell:extractReleaseAnnotations
> Task :shell:mergeReleaseConsumerProguardFiles
> Task :shell:mergeReleaseJavaResource
> Task :shell:syncReleaseLibJars
> Task :shell:bundleReleaseLocalLintAar
> Task :shell:lintVitalAnalyzeRelease
> Task :shell:writeReleaseLintModelMetadata
> Task :app:lintVitalAnalyzeRelease
> Task :shell:generateReleaseLintVitalModel
> Task :app:lintVitalReportRelease
> Task :app:lintVitalRelease
> Task :app:collectReleaseDependencies
> Task :app:sdkReleaseDependencyData
> Task :app:writeReleaseAppMetadata
> Task :app:writeReleaseSigningConfigVersions
> Task :shell:stripReleaseDebugSymbols NO-SOURCE
> Task :shell:copyReleaseJniLibsProjectAndLocalJars
> Task :shell:bundleReleaseAar
> Task :shell:mergeReleaseResources
> Task :shell:verifyReleaseResources
> Task :shell:assembleRelease
> Task :app:minifyReleaseWithR8
> Task :app:convertShrunkResourcesToBinaryRelease
> Task :app:compileReleaseArtProfile
> Task :app:optimizeReleaseResources

> Task :app:packageRelease
There are no .so files available to package in the APK for armeabi-v7a.
There are no .so files available to package in the APK for arm64-v8a.

> Task :app:createReleaseApkListingFileRedirect
> Task :app:assembleRelease
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1798557139966.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-files/plenty-files/.household/plenty-connect/app/android/build/reports/problems/problems-report.html

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD SUCCESSFUL in 1m 13s
83 actionable tasks: 83 executed
Consider enabling configuration cache to speed up this build: https://docs.gradle.org/9.8.2/userguide/configuration_cache_enabling.html
```

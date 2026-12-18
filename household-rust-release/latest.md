# household-rust-release: failure

- commit: d49b1e7e7b56c054c2b181469887c44200ff4764
- ref: rust
- run: https://github.com/plentysoftware/plenty-files/actions/runs/50382216384
- time: 2026-12-18T20:40:13Z

## Errors
```
FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:minifyReleaseWithR8' (registered by plugin 'com.android.internal.application').
> A failure occurred while executing com.android.build.gradle.internal.tasks.R8Task$R8Runnable
   > Compilation failed to complete

* Try:
```
## End of the log
```

> Task :app:processReleaseManifest
> Task :app:mergeReleaseStartupProfile
> Task :app:generateReleaseAssets UP-TO-DATE
> Task :shell:generateReleaseAssets UP-TO-DATE
> Task :shell:mergeReleaseAssets
> Task :shell-smb:generateReleaseAssets UP-TO-DATE
> Task :shell-smb:mergeReleaseAssets
> Task :app:mergeReleaseAssets
> Task :app:extractReleaseVersionControlInfo
> Task :shell:createFullJarRelease
> Task :shell:extractProguardFiles
> Task :app:compressReleaseAssets
> Task :shell:generateReleaseLintModel
> Task :shell:prepareLintJarForPublish
> Task :shell-smb:createFullJarRelease
> Task :shell-smb:extractProguardFiles
> Task :shell-smb:generateReleaseLintModel
> Task :shell-smb:prepareLintJarForPublish
> Task :shell:checkReleaseAarMetadata
> Task :app:generateReleaseLintVitalReportModel
> Task :shell:extractDeepLinksForAarRelease
> Task :shell:extractReleaseAnnotations
> Task :shell:mergeReleaseConsumerProguardFiles
> Task :shell:mergeReleaseJavaResource
> Task :shell-smb:checkReleaseAarMetadata
> Task :shell:syncReleaseLibJars
> Task :shell:bundleReleaseLocalLintAar
> Task :app:processReleaseManifestForPackage
> Task :shell-smb:extractDeepLinksForAarRelease
> Task :shell-smb:extractReleaseAnnotations
> Task :shell-smb:mergeReleaseConsumerProguardFiles
> Task :shell-smb:mergeReleaseJavaResource
> Task :shell-smb:syncReleaseLibJars
> Task :shell-smb:bundleReleaseLocalLintAar
> Task :shell:writeReleaseLintModelMetadata
> Task :shell-smb:writeReleaseLintModelMetadata
> Task :shell:generateReleaseLintVitalModel
> Task :shell-smb:generateReleaseLintVitalModel
> Task :app:processReleaseResources
> Task :app:collectReleaseDependencies
> Task :app:mergeReleaseGeneratedProguardFiles
> Task :app:sdkReleaseDependencyData
> Task :app:writeReleaseAppMetadata
> Task :app:writeReleaseSigningConfigVersions
> Task :app:expandReleaseArtProfileWildcards
> Task :shell:lintVitalAnalyzeRelease
> Task :app:minifyReleaseWithR8
> Task :shell-smb:lintVitalAnalyzeRelease
> Task :app:lintVitalAnalyzeRelease
> Task :app:lintVitalReportRelease
> Task :app:lintVitalRelease
The Daemon will expire after the build after running out of JVM Metaspace.
The project memory settings are likely not configured or are configured to an insufficient value.
The daemon will restart for the next build, which may increase subsequent build times.
These settings can be adjusted by setting 'org.gradle.jvmargs' in 'gradle.properties'.
The currently configured max heap space is '512 MiB' and the configured max metaspace is '384 MiB'.
For more information on how to set these values, please refer to https://docs.gradle.org/9.8.2/userguide/build_environment.html#sec:configuring_jvm_memory in the Gradle documentation.
To disable this warning, set 'org.gradle.daemon.performance.disable-logging=true'.

> Task :app:minifyReleaseWithR8 FAILED
ERROR: R8: java.lang.OutOfMemoryError: Java heap space
	at java.base/java.lang.StringUTF16.newBytesFor(StringUTF16.java:53)
	at java.base/java.lang.StringUTF16.replace(StringUTF16.java:737)
	at java.base/java.lang.String.replace(String.java:2978)
	at com.android.tools.r8.keepradius.KeepRadiusHtmlReportGenerator.generateHtmlReport(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:6)
	at com.android.tools.r8.R8Command.a(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:12)
	at com.android.tools.r8.R8Command$$Lambda$4270/0x00007f1269c877a8.accept(Unknown Source)
	at com.android.tools.r8.shaking.m0.a(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:1718)
	at com.android.tools.r8.R8.a(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:1357)
	at com.android.tools.r8.R8.a(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:225)
	at com.android.tools.r8.R8.c(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:21)
	at com.android.tools.r8.R8.a(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:66)
	at com.android.tools.r8.R8$$Lambda$4278/0x00007f1269c89378.run(Unknown Source)
	at com.android.tools.r8.internal.zq0$$Lambda$4167/0x00007f1269baeac8.run(Unknown Source)
	at com.android.tools.r8.internal.zq0.a(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:29)
	at com.android.tools.r8.R8.run(R8_9.5.29_448fc88b2e1e1454a58e153c34e186eefdbb08ea62a6ecd8cac2398449934d89:8)
	at com.android.builder.dexing.R8Tool.runR8(r8Tool.kt:426)
	at com.android.build.gradle.internal.tasks.BaseR8TaskKt.invokeRunR8(BaseR8Task.kt:506)
	at com.android.build.gradle.internal.tasks.R8Task$Companion.shrink(R8Task.kt:439)
	at com.android.build.gradle.internal.tasks.R8Task$R8Runnable.execute(R8Task.kt:533)
	at org.gradle.workers.internal.DefaultWorkerServer.execute(DefaultWorkerServer.java:68)
	at org.gradle.workers.internal.NoIsolationWorkerFactory$1$1.create(NoIsolationWorkerFactory.java:64)
	at org.gradle.workers.internal.NoIsolationWorkerFactory$1$1.create(NoIsolationWorkerFactory.java:61)
	at org.gradle.internal.classloader.ClassLoaderUtils.executeInClassloader(ClassLoaderUtils.java:103)
	at org.gradle.workers.internal.NoIsolationWorkerFactory$1.lambda$execute$0(NoIsolationWorkerFactory.java:61)
	at org.gradle.workers.internal.NoIsolationWorkerFactory$1$$Lambda$3450/0x00007f12696dfc58.execute(Unknown Source)
	at org.gradle.workers.internal.AbstractWorker$1.call(AbstractWorker.java:44)
	at org.gradle.workers.internal.AbstractWorker$1.call(AbstractWorker.java:41)
	at org.gradle.internal.operations.DefaultBuildOperationRunner$CallableBuildOperationWorker.execute(DefaultBuildOperationRunner.java:210)
	at org.gradle.internal.operations.DefaultBuildOperationRunner$CallableBuildOperationWorker.execute(DefaultBuildOperationRunner.java:205)
	at org.gradle.internal.operations.DefaultBuildOperationRunner$2.execute(DefaultBuildOperationRunner.java:67)
	at org.gradle.internal.operations.DefaultBuildOperationRunner$2.execute(DefaultBuildOperationRunner.java:60)
	at org.gradle.internal.operations.DefaultBuildOperationRunner.execute(DefaultBuildOperationRunner.java:167)

gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_2-1797625887551.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-files/plenty-files/android/build/reports/problems/problems-report.html

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:minifyReleaseWithR8' (registered by plugin 'com.android.internal.application').
> A failure occurred while executing com.android.build.gradle.internal.tasks.R8Task$R8Runnable
   > Compilation failed to complete

* Try:
> Run with --stacktrace option to get the stack trace.
> Run with --info or --debug option to get more log output.
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
> Get more help at https://help.gradle.org.

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD FAILED in 8m 8s
109 actionable tasks: 109 executed
```

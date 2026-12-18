# household-rust-release: failure

- commit: 367312c2cde4226773502cbf7cebf08a305fffa5
- ref: rust
- run: https://github.com/plentysoftware/plenty-files/actions/runs/50388677144
- time: 2026-12-18T23:10:14Z

## Errors
```
FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:mergeReleaseNativeLibs' (registered by plugin 'com.android.internal.application').
> Could not resolve all files for configuration ':app:releaseRuntimeClasspath'.
   > Could not resolve com.google.guava:guava:31.1-android.
     Required by:
         project ':app' > project ':shell' > androidx.health.connect:connect-client:1.1.0
```
## End of the log
```
   Compiling plenty-photo v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-photo)
   Compiling byteorder v1.5.1
   Compiling plenty-privacy v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-privacy)
   Compiling dashmap v6.2.1
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling plenty-ui v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ui)
   Compiling rten v0.28.0
   Compiling bzip2 v0.6.1
   Compiling crc v3.4.0
   Compiling num-bigint v0.5.1
   Compiling csv v1.4.0
   Compiling plenty-audio v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-audio)
   Compiling lazy-regex v3.6.2
   Compiling plenty-sync v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-sync)
   Compiling ssh-key v0.7.0-rc.13
   Compiling russh-cryptovec v0.66.0
   Compiling yasna v0.6.0
   Compiling slint-build v1.20.0 (/home/runner/work/plenty-files/slint/api/rs/build)
   Compiling plenty-backup v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-backup)
   Compiling tokio-util v0.7.20
   Compiling russh-util v0.66.0
   Compiling rten-imageproc v0.28.0
   Compiling rten-sequence v0.28.0
   Compiling enum_dispatch v0.3.13
   Compiling ctr v0.10.1
   Compiling delegate v0.13.5
   Compiling quick-xml v0.37.5
   Compiling serde_bytes v0.11.19
   Compiling jiff-core v0.1.8
   Compiling jiff-tzdb v0.1.10
   Compiling data-encoding v2.11.1
   Compiling lzma-rust2 v0.26.1
   Compiling hex-literal v1.1.0
   Compiling ppmd-rust v1.6.0
   Compiling twox-hash v2.1.5
   Compiling ruzstd v0.8.3
   Compiling russh v0.66.1
   Compiling sevenz-rust2 v0.28.0
   Compiling jiff v0.2.46
   Compiling files v0.22.0 (/home/runner/work/plenty-files/plenty-files/crates/files)
   Compiling russh-sftp v4.0.0
   Compiling plenty-shell v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-shell)
   Compiling rcgen v0.14.12
   Compiling plenty-files v0.22.0 (/home/runner/work/plenty-files/plenty-files/crates/app)
   Compiling suppaftp v13.1.0
   Compiling lzma-rs v0.3.0
   Compiling slint-macros v1.20.0 (/home/runner/work/plenty-files/slint/api/rs/macros)
   Compiling slint v1.20.0 (/home/runner/work/plenty-files/slint/api/rs/slint)
   Compiling files-logic v0.22.0 (/home/runner/work/plenty-files/plenty-files/crates/logic)
   Compiling ocrs v0.14.0
warning: plenty-files@0.22.0: The property 'rotation-angle' has been deprecated: Please use 'transform-rotation' instead
warning: plenty-files@0.22.0:     --> /home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ui/ui/plenty.slint:6304:175
warning: plenty-files@0.22.0:      |
warning: plenty-files@0.22.0: 6304 | ...px; height: 16px; y: (parent.height - self.height) / 2; rotation-angle: 90deg; accessible-role: none; }
warning: plenty-files@0.22.0:      |                                                            ^^^^^^^^^^^^^^
warning: plenty-files@0.22.0:      |
warning: plenty-files@0.22.0: The property 'viewport-height' has been deprecated: Please use 'content-height' instead
warning: plenty-files@0.22.0:     --> /home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ui/ui/plenty.slint:6377:13
warning: plenty-files@0.22.0:      |
warning: plenty-files@0.22.0: 6377 |             viewport-height: rows.preferred-height;
warning: plenty-files@0.22.0:      |             ^^^^^^^^^^^^^^^
   Compiling plenty-ocr v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ocr)
    Finished `release` profile [optimized] target(s) in 4m 19s
     Copying libraries to /home/runner/work/plenty-files/plenty-files/crates/app/jniLibs

> Task :app:preBuild
> Task :app:preReleaseBuild
> Task :app:mergeReleaseJniLibFolders
> Task :shell:preBuild UP-TO-DATE
> Task :shell:preReleaseBuild UP-TO-DATE
> Task :shell:mergeReleaseJniLibFolders
> Task :shell:mergeReleaseNativeLibs NO-SOURCE
> Task :shell-smb:preBuild UP-TO-DATE
> Task :shell-smb:preReleaseBuild UP-TO-DATE
> Task :shell:copyReleaseJniLibsProjectOnly
> Task :shell-smb:mergeReleaseJniLibFolders
> Task :shell-smb:mergeReleaseNativeLibs NO-SOURCE
> Task :shell-smb:copyReleaseJniLibsProjectOnly
> Task :shell:generateReleaseResources
> Task :app:mergeReleaseNativeLibs FAILED
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_2-1797635083353.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-files/plenty-files/android/build/reports/problems/problems-report.html

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:mergeReleaseNativeLibs' (registered by plugin 'com.android.internal.application').
> Could not resolve all files for configuration ':app:releaseRuntimeClasspath'.
   > Could not resolve com.google.guava:guava:31.1-android.
     Required by:
         project ':app' > project ':shell' > androidx.health.connect:connect-client:1.1.0
      > Could not resolve com.google.guava:guava:31.1-android.
         > Could not get resource 'https://repo.maven.apache.org/maven2/com/google/guava/guava/31.1-android/guava-31.1-android.pom'.
            > Could not GET 'https://repo.maven.apache.org/maven2/com/google/guava/guava/31.1-android/guava-31.1-android.pom'.
               > Received status code 429 from server: Too Many Requests
   > Could not resolve org.jetbrains.kotlinx:kotlinx-coroutines-guava:1.9.0.
     Required by:
         project ':app' > project ':shell' > androidx.health.connect:connect-client:1.1.0
      > Repository MavenRepo is disabled due to earlier error below:
         > Could not resolve org.jetbrains.kotlinx:kotlinx-coroutines-guava:1.7.3.
            > Could not get resource 'https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-guava/1.7.3/kotlinx-coroutines-guava-1.7.3.pom'.
               > Could not GET 'https://repo.maven.apache.org/maven2/org/jetbrains/kotlinx/kotlinx-coroutines-guava/1.7.3/kotlinx-coroutines-guava-1.7.3.pom'.
                  > Received status code 429 from server: Too Many Requests
> There is 1 more failure with an identical cause.

* Try:
> Run with --stacktrace option to get the stack trace.
> Run with --info or --debug option to get more log output.
> Run with --scan to get full insights from a Build Scan (powered by Develocity).
> Get more help at https://help.gradle.org.

Deprecated Gradle features were used in this build, making it incompatible with Gradle 10.

You can use '--warning-mode all' to show the individual deprecation warnings and determine if they come from your own scripts or plugins.

For more on this, please refer to https://docs.gradle.org/9.8.2/userguide/command_line_interface.html#sec:command_line_warnings in the Gradle documentation.

BUILD FAILED in 5m 20s
8 actionable tasks: 8 executed
```

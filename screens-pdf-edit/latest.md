# screens-pdf-edit: failure

- commit: 8ff37a885fe391f5158b646d6730f5a48076dc40
- ref: pdf-edit
- run: https://github.com/plentysoftware/plenty-files/actions/runs/50421135372
- time: 2026-12-19T00:55:09Z

## Errors
```
FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:processDebugNavigationResources' (registered by plugin 'com.android.internal.application').
> Could not resolve all files for configuration ':app:debugRuntimeClasspath'.
   > Could not resolve com.google.guava:guava:31.1-android.
     Required by:
         project ':app' > project ':shell' > androidx.health.connect:connect-client:1.1.0
```
## End of the log
```
    Updating plenty-crypto v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-crypto) -> v0.33.0
    Updating plenty-model v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-model) -> v0.33.0
    Updating plenty-ocr v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ocr) -> v0.33.0
    Updating plenty-pdf v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-pdf) -> v0.33.0
      Adding plenty-photo v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-photo)
      Adding plenty-privacy v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-privacy)
    Updating plenty-protocol v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-protocol) -> v0.33.0
    Updating plenty-shell v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-shell) -> v0.33.0
    Updating plenty-store v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-store) -> v0.33.0
    Updating plenty-sync v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-sync) -> v0.33.0
    Updating plenty-ui v0.22.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ui) -> v0.33.0
      Adding proc-macro-error-attr3 v3.1.1
      Adding proc-macro-error3 v3.1.1
      Adding rust-embed v8.14.0
      Adding rust-embed-impl v8.14.0
      Adding rust-embed-utils v8.14.0
      Adding salsa20 v0.11.0
      Adding scrypt v0.12.0
      Adding secrecy v0.10.3
      Adding self_cell v1.3.0
      Adding sha3 v0.12.0
      Adding strsim v0.11.1
      Adding toml v0.5.11
      Adding ttf-parser v0.25.1
      Adding turboshake v0.7.1
      Adding type-map v0.5.1
      Adding unic-langid v0.9.6
      Adding unic-langid-impl v0.9.6
      Adding x-wing v0.1.1
      Adding x25519-dalek v3.0.0
   Compiling plenty-model v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-model)
   Compiling plenty-crypto v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-crypto)
   Compiling i-slint-renderer-skia v1.20.0 (/home/runner/work/plenty-files/slint/internal/renderers/skia)
   Compiling plenty-store v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-store)
   Compiling accesskit_android v0.9.1 (/home/runner/work/plenty-files/plenty-files/plenty-core/vendor/accesskit_android-0.9.1)
   Compiling plenty-pdf v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-pdf)
   Compiling i-slint-backend-android-activity v1.20.0 (/home/runner/work/plenty-files/slint/internal/backends/android-activity)
   Compiling plenty-protocol v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-protocol)
   Compiling plenty-photo v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-photo)
   Compiling plenty-ui v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ui)
   Compiling plenty-privacy v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-privacy)
   Compiling plenty-audio v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-audio)
   Compiling plenty-sync v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-sync)
   Compiling i-slint-backend-selector v1.20.0 (/home/runner/work/plenty-files/slint/internal/backends/selector)
   Compiling plenty-backup v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-backup)
warning: i-slint-backend-android-activity@1.20.0: ANDROID_BUILD_TOOLS_VERSION environment variable is not set, using '37.0.0'.
   Compiling files v0.22.0 (/home/runner/work/plenty-files/plenty-files/crates/files)
   Compiling plenty-files v0.22.0 (/home/runner/work/plenty-files/plenty-files/crates/app)
   Compiling plenty-shell v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-shell)
   Compiling slint v1.20.0 (/home/runner/work/plenty-files/slint/api/rs/slint)
   Compiling plenty-ocr v0.33.0 (/home/runner/work/plenty-files/plenty-files/plenty-core/crates/plenty-ocr)
   Compiling files-logic v0.22.0 (/home/runner/work/plenty-files/plenty-files/crates/logic)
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
    Finished `release` profile [optimized] target(s) in 1m 54s
     Copying libraries to /home/runner/work/plenty-files/plenty-files/crates/app/jniLibs
plenty-ocr models ready in android/app/src/main/assets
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
> Task :shell-smb:preBuild UP-TO-DATE
> Task :shell-smb:preDebugBuild UP-TO-DATE
> Task :shell-smb:processDebugNavigationResources
> Task :app:processDebugNavigationResources FAILED
gradle/actions: Writing build results to /home/runner/work/_temp/.gradle-actions/build-results/__run_4-1797641664881.json

[Incubating] Problems report is available at: file:///home/runner/work/plenty-files/plenty-files/android/build/reports/problems/problems-report.html

FAILURE: Build failed with an exception.

* What went wrong:
Execution failed for task ':app:processDebugNavigationResources' (registered by plugin 'com.android.internal.application').
> Could not resolve all files for configuration ':app:debugRuntimeClasspath'.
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

BUILD FAILED in 19s
5 actionable tasks: 5 executed
```

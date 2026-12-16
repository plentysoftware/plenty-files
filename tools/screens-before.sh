#!/usr/bin/env bash
# Before the Screens check's first start (screens.yml, after the APK is installed), with adb on hand:
#   - the made-up person has already answered "Allow screenshots in this app?" with Allow (shared_prefs/Prefs.xml,
#     which the Rust app takes over at its first start). Until it's answered the app hides itself from screenshots, so
#     every picture came out black (found by Price Tracker's check, 17 Dec);
#   - then the app's test data, if it has a seed script (PLENTY_PKG set, as plenty-apps' shared check ran it).
# A broken step fails the check.
# Usage: screens-before.sh <package> [seed script]
set -euo pipefail
pkg="${1:?the package of the app}"
seed="${2:-}"
adb shell am force-stop "$pkg"
tmp="$(mktemp)"
printf '%s\n' "<?xml version='1.0' encoding='utf-8' standalone='yes' ?>" '<map>' \
  '    <boolean name="plenty_screenshots_asked" value="true" />' \
  '    <boolean name="plenty_secure_screen" value="false" />' '</map>' > "$tmp"
# through /data/local/tmp, as the seeds do (adb exec-in doesn't run a quoted shell line)
adb push "$tmp" /data/local/tmp/plenty-prefs.xml >/dev/null
adb shell chmod 644 /data/local/tmp/plenty-prefs.xml
adb shell "run-as $pkg sh -c 'mkdir -p shared_prefs && cp /data/local/tmp/plenty-prefs.xml shared_prefs/Prefs.xml'"
adb shell rm -f /data/local/tmp/plenty-prefs.xml
rm -f "$tmp"
[ "$(adb shell "run-as $pkg cat shared_prefs/Prefs.xml" | grep -c 'plenty_secure_screen" value="false"')" = 1 ] || { echo "screenshots: not allowed"; exit 1; }
echo "screenshots allowed"
if [ -n "$seed" ]; then
  PLENTY_PKG="$pkg" bash "$seed"
fi

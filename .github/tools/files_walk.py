#!/usr/bin/env python3
"""Plenty Files' own walkthrough of the screens the shared screen check can't reach: every viewer (PDF, Word,
Excel, PowerPoint, OpenDocument, EPUB, Markdown, CSV, text, pictures, audio, video, archives), the PDF viewer's
Tools and More sheets and Select text, the scanner and Save scan, and the defaults page. In light, dark and with
big text. It records a screenshot of each, and lists any crash or "isn't responding" as a problem.

Usage: files_walk.py <apk> <out folder> <samples folder>
"""
import os
import re
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

APK, OUT, SAMPLES = sys.argv[1], sys.argv[2], sys.argv[3]
SHOTS = os.path.join(OUT, "shots")
os.makedirs(SHOTS, exist_ok=True)
DEST = "/sdcard/Download/Plenty samples"
report, problems = [], []
counter = [0]


def sh(*args, timeout=60):
    try:
        return subprocess.run(args, capture_output=True, text=True, timeout=timeout).stdout
    except subprocess.TimeoutExpired:
        return ""


def adb(*args, timeout=60):
    return sh("adb", *args, timeout=timeout)


def shell(cmd, timeout=60):
    return adb("shell", cmd, timeout=timeout)


def package_of(apk):
    tools = os.path.join(os.environ.get("ANDROID_HOME", "/usr/local/lib/android/sdk"), "build-tools")
    for v in sorted(os.listdir(tools), reverse=True):
        aapt = os.path.join(tools, v, "aapt2")
        if os.path.exists(aapt):
            out = sh(aapt, "dump", "packagename", apk).strip()
            if out:
                return out
    raise SystemExit("can't read the package name")


PKG = package_of(APK)
BASE = "org.plentysoftware.files"


def shot(name):
    unstick()
    counter[0] += 1
    safe = re.sub(r"[^a-zA-Z0-9]+", "-", name).strip("-").lower()[:60]
    path = os.path.join(SHOTS, f"{counter[0]:03d}-{safe}.png")
    with open(path, "wb") as f:
        f.write(subprocess.run(["adb", "exec-out", "screencap", "-p"], capture_output=True, timeout=60).stdout)
    report.append(f"![{name}](shots/{os.path.basename(path)})  \n{name}\n")


def dump():
    for _ in range(3):
        out = shell("uiautomator dump /sdcard/ui.xml >/dev/null 2>&1; cat /sdcard/ui.xml", timeout=40)
        if "<hierarchy" in out:
            try:
                return ET.fromstring(out[out.index("<hierarchy"):])
            except ET.ParseError:
                pass
        time.sleep(1)
    return None


def unstick():
    """The emulator's own launcher sometimes stops answering and covers the screen: say Wait and carry on."""
    for _ in range(3):
        root = dump()
        if root is None:
            return
        texts = [(n.get("text") or "") for n in root.iter("node")]
        if not any("isn't responding" in t or "isn’t responding" in t for t in texts):
            return
        for n in root.iter("node"):
            if (n.get("text") or "") == "Wait":
                m = re.findall(r"\d+", n.get("bounds", ""))
                if len(m) == 4:
                    x1, y1, x2, y2 = map(int, m)
                    shell(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
                break
        time.sleep(1.5)


def find(label):
    unstick()
    root = dump()
    if root is None:
        return None
    for n in root.iter("node"):
        if (n.get("content-desc") or "") == label or (n.get("text") or "") == label:
            return n
    return None


def tap_label(label):
    n = find(label)
    if n is None:
        return False
    m = re.findall(r"\d+", n.get("bounds", ""))
    if len(m) != 4:
        return False
    x1, y1, x2, y2 = map(int, m)
    shell(f"input tap {(x1 + x2) // 2} {(y1 + y2) // 2}")
    return True


def crashes(where):
    out = adb("logcat", "-d", "-b", "crash")
    if PKG in out and "FATAL EXCEPTION" in out:
        lines = [l for l in out.splitlines() if "Exception" in l or "at org.plentysoftware" in l][:8]
        problems.append(f"{where}: crashed\n  " + "\n  ".join(lines))
    anr = shell("dumpsys activity processes | grep -i 'not responding' | head -2")
    if PKG in anr:
        problems.append(f"{where}: isn't responding")
    adb("logcat", "-c", "-b", "crash")


def start(cls, extras="", data=""):
    shell("am force-stop " + PKG)
    cmd = f"am start -W -n {PKG}/{BASE}.{cls} {extras}"
    if data:
        cmd += f" -d '{data}'"
    shell(cmd, timeout=40)
    time.sleep(3)


def back():
    shell("input keyevent 4")
    time.sleep(1)


VIEWERS = [
    ("pdf.PdfActivity", "Invoice.pdf", True),
    ("office.DocViewerActivity", "Letter.docx", True),
    ("office.DocViewerActivity", "Budget.xlsx", True),
    ("office.DocViewerActivity", "Talk.pptx", False),
    ("office.DocViewerActivity", "Notes.odt", False),
    ("office.DocViewerActivity", "Short story.epub", True),
    ("office.DocViewerActivity", "Readme.md", False),
    ("office.DocViewerActivity", "Contacts.csv", False),
    ("open.MediaActivity", "Photo.png", False),
    ("open.MediaActivity", "Voice note.wav", False),
    ("open.MediaActivity", "Clip.mp4", False),
    ("open.ArchiveActivity", "Backup.tar.gz", False),
    ("open.ArchiveActivity", "Photos.7z", False),
]


def walk(mode):
    report.append(f"\n## {mode}\n")
    for cls, name, sheets in VIEWERS:
        if not os.path.exists(os.path.join(SAMPLES, name)):
            continue
        start(cls, f"--es path '{DEST}/{name}'")
        shot(f"{mode}: {name}")
        crashes(f"{mode}: {name}")
        if not sheets:
            continue
        if cls == "pdf.PdfActivity":
            if tap_label("Tools"):
                time.sleep(1.5)
                shot(f"{mode}: {name} > Tools")
                if tap_label("Select text"):
                    time.sleep(6)
                    shot(f"{mode}: {name} > Select text")
                    back()
                else:
                    back()
            if tap_label("More"):
                time.sleep(1.5)
                shot(f"{mode}: {name} > More")
                back()
            if tap_label("Tools") and tap_label("Draw"):
                time.sleep(2)
                shot(f"{mode}: {name} > Draw")
                back()
        elif name.endswith(".epub"):
            if tap_label("Contents"):
                time.sleep(1)
                shot(f"{mode}: {name} > Contents")
                back()
            if tap_label("Next"):
                time.sleep(2)
                shot(f"{mode}: {name} > Next chapter")
        else:
            if tap_label("Find"):
                time.sleep(1)
                shell("input text 'Kitchen'" if "docx" in name else "input text 'Rent'")
                time.sleep(1)
                shot(f"{mode}: {name} > Find")
                back()
                back()
            if tap_label("More"):
                time.sleep(1.5)
                shot(f"{mode}: {name} > More")
                if tap_label("File info"):
                    time.sleep(1.5)
                    shot(f"{mode}: {name} > File info")
                    if tap_label("Checksum (SHA-256)"):
                        time.sleep(2)
                        shot(f"{mode}: {name} > File info > checksum")
                    back()
                else:
                    back()
        crashes(f"{mode}: {name} sheets")
    # the scanner: the camera screen (no camera on the test phone, so it's dark) with the Auto switch
    start("scan.ScanActivity")
    shot(f"{mode}: scanner")
    if tap_label("Auto capture"):
        time.sleep(1)
        shot(f"{mode}: scanner, Auto capture on")
        tap_label("Auto capture")
    crashes(f"{mode}: scanner")
    # Save scan, with two sample pages handed over (debug builds only)
    start("scan.ScanActivity", f"--es plenty_screens_pages '{DEST}/Page photo.png,{DEST}/Photo.png'")
    time.sleep(4)
    shot(f"{mode}: Save scan")
    shell("input swipe 540 1800 540 600 400")
    time.sleep(1)
    shot(f"{mode}: Save scan, lower down")
    if tap_label("Crop"):
        time.sleep(2)
        shot(f"{mode}: Save scan > Crop")
        back()
    if tap_label("Select text"):
        time.sleep(8)
        shot(f"{mode}: Save scan > Select text")
        back()
    crashes(f"{mode}: Save scan")
    if mode == "light":
        # Save, as a PDF with selectable text, then check it was made
        if tap_label("Save"):
            time.sleep(15)
            made = shell("ls /sdcard/Documents/Scans/ 2>/dev/null; ls /sdcard/Documents/ 2>/dev/null")
            report.append(f"Saved scans: `{made.strip()}`\n")
            if ".pdf" not in made:
                problems.append("Save scan didn't make a PDF")
            crashes(f"{mode}: Save scan > Save")
    start("open.DefaultsActivity")
    shot(f"{mode}: Make Plenty Files your default")
    crashes(f"{mode}: defaults")


def main():
    adb("install", "-r", "-g", APK, timeout=300)
    shell(f"appops set {PKG} MANAGE_EXTERNAL_STORAGE allow")
    # the home screen app isn't needed and keeps freezing on the test phone
    shell("pm disable-user --user 0 com.google.android.apps.nexuslauncher")
    shell("settings put global window_animation_scale 0; settings put global transition_animation_scale 0; settings put global animator_duration_scale 0")
    shell(f"mkdir -p '{DEST}'")
    for n in os.listdir(SAMPLES):
        adb("push", os.path.join(SAMPLES, n), f"{DEST}/{n}", timeout=120)
    adb("logcat", "-c", "-b", "all")
    shell("cmd uimode night no")
    walk("light")
    shell("cmd uimode night yes")
    walk("dark")
    shell("cmd uimode night no")
    shell("settings put system font_scale 1.3")
    walk("big text")
    shell("settings put system font_scale 1.0")
    with open(os.path.join(OUT, "report.md"), "w") as f:
        f.write(f"# Plenty Files walkthrough: {PKG}\n\n")
        f.write("## Problems\n\n" + ("\n".join(f"- {p}" for p in problems) if problems else "None found.") + "\n")
        f.write("\n".join(report))
    print(f"{len(problems)} problems")


main()

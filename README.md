<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Files icon">
</p>

<h1 align="center">Plenty Files</h1>

<p align="center">
  <strong>All your files, in one place.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-files/releases"><img alt="Testing version" src="https://img.shields.io/github/v/release/plentysoftware/plenty-files?include_prereleases&label=testing&color=ffcd00"></a>
  <img alt="Android 8.0 or newer" src="https://img.shields.io/badge/Android-8.0%2B-0B6E4F">
  <img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-0F1F3A">
  <img alt="No account, no ads, no tracking" src="https://img.shields.io/badge/no%20account%20·%20no%20ads%20·%20no%20tracking-grey">
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-files/releases/latest"><img alt="Download the APK from GitHub" src="docs/badge-download-apk.svg" height="54"></a>
  <a href="https://apps.plentysoftware.org/files/#install"><img alt="Get it on F-Droid from the Plenty Apps repo" src="docs/badge-fdroid.svg" height="54"></a>
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-files"><img alt="Get it on Obtainium" src="https://raw.githubusercontent.com/ImranR98/Obtainium/main/assets/graphics/badge_obtainium.png" height="62"></a>
</p>

<p align="center">
  <a href="#install">Get it</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#build">Build it</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="#part-of-plenty-apps">All Plenty apps</a>
</p>


Plenty Files brings this phone, SD cards, USB drives and your own clouds (Nextcloud, OpenCloud, your NAS) together in one calm, private file manager. Scan documents, fill in and sign PDFs, edit text, free up space safely and send files to phones nearby. Your files never go anywhere you didn't send them.

> **Testing.** Plenty Files is in testing (versions 0.x; the badge above shows the newest). It works, but expect rough edges, and keep copies of anything important. Releases marked "(testing)" may not have been tried on a phone yet.

## What it does

The bottom bar has four tabs: **Clean**, **Browse**, **Scan** and **Share**.

- **Browse**: Downloads, Images, Videos, Audio, Documents and Apps at a tap; Favourites, a Safe folder and the Bin; this phone, SD cards and USB drives (with eject), and your clouds, all on one page.
- **Clouds and network shares**: Nextcloud, OpenCloud, ownCloud and Seafile; WebDAV, SMB (Windows shares and most NAS), SFTP, FTP/FTPS and S3-compatible storage; import remotes from an rclone config. Any folder another app offers (Google Drive, OneDrive, Dropbox apps) opens too. Browse, open, upload, download, rename and delete.
- **Scan**: finds the page, straightens it and cleans it up (colour, grey or crisp black and white), even crinkled receipts. Save as a PDF or pictures to any folder or cloud.
- **PDFs**: read, highlight, draw, type on the page, sign (your signatures are kept on the phone), fill in forms; add PDFs together, split, reorder, turn or remove pages, make smaller, add or remove a password, save pages as pictures, print. Every change can be undone, and saving over the original puts the old version in the bin.
- **Text and Markdown**: open and edit text, Markdown, JSON and other plain-text files. Zip files in and out (with passwords), tucked away in the menu.
- **Clean**: a storage map, then clean-up you check first: junk, duplicates, large files, old screenshots and downloads, installed APKs and app caches. Nothing is ticked that you might want, and everything goes to the bin for 30 days.
- **Share**: send to phones and computers nearby over Wi-Fi (works with the LocalSend app), by QR code, by Bluetooth or with any app. Receiving asks you first, every time.
- **Safe folder**: files only Plenty Files can see, behind your fingerprint or screen lock. It asks every time, however it's opened (a favourite, a shortcut, another app), locks again when you've been away a couple of minutes, and stays shut while another app is choosing a file.
- **Plenty Connect**: your settings and saved clouds (never their passwords) follow you to your other phones through your own server. Your files are never sent to it, and nor is anything about one phone (its folders, root access, its name for nearby sharing). A reinstall or a new phone gets your clouds back, and a cloud you remove is removed on your other phones too.
- **Make it yours**, **Accessibility**, **App lock** and **Hide from screenshots**, the same as every Plenty app.

Coming soon: Google Drive, OneDrive and Dropbox sign-in, Proton Drive, sending through Plenty Connect, folder sync, encrypted cloud folders, searchable text in scans, a Wi-Fi file server and sending straight into other Plenty apps.

## Install

| | |
|---|---|
| **F-Droid** (recommended) | Add the Plenty Apps repo: on your phone, open [https://apps.plentysoftware.org/files/](https://apps.plentysoftware.org/files/) and tap **Add the Plenty Apps repo**, or in F-Droid go to Settings → Repositories → + and paste the link below. Then search for Plenty Files. |
| **Obtainium** | [Add Plenty Files to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-files), or add `https://github.com/plentysoftware/plenty-files`. |
| **APK** | Download it from [Releases](https://github.com/plentysoftware/plenty-files/releases/latest). |

```
https://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87
```

Every Plenty app is signed with the same key, so all three give you exactly the same app. To check you have the
real thing (SHA-256):

- App signing certificate: `1A:5E:1A:45:D5:A3:11:F2:80:6E:65:D2:73:CE:D9:68:AE:A7:37:F7:D7:0C:9C:5C:8E:B4:BF:E6:2A:45:D8:3B`
- F-Droid repo key: `DA:44:D6:58:27:E4:71:D6:0B:62:37:02:1C:0D:F3:62:D2:08:F9:90:46:6E:1C:71:A3:60:FD:CD:46:9E:2A:87`

## Build

```
git clone --recurse-submodules https://github.com/plentysoftware/plenty-files
cd plenty-files
./gradlew :app:assembleFossDebug
```

## Credits

Built on [Fossify File Manager](https://github.com/FossifyOrg/File-Manager) and [Fossify Commons](https://github.com/FossifyOrg/Commons). Nearby sharing speaks the open [LocalSend](https://localsend.org/) protocol. PDFs are changed with [PdfBox-Android](https://github.com/TomRoush/PdfBox-Android); network shares use [smbj](https://github.com/hierynomus/smbj), [SSHJ](https://github.com/hierynomus/sshj), [Apache Commons Net](https://commons.apache.org/proper/commons-net/) and [OkHttp](https://square.github.io/okhttp/); also [Bouncy Castle](https://www.bouncycastle.org/), [Zip4j](https://github.com/srikanth-lingala/zip4j), [ZXing](https://github.com/zxing/zxing) and AndroidX CameraX. Thank you to everyone who made them.

## Privacy

No ads, no account, no analytics, no tracking. Your files stay on your phone and go only where you send them: a cloud or share you added, or a phone you share with. See [SECURITY.md](SECURITY.md).

## Part of Plenty Apps

<p align="center"><a href="https://apps.plentysoftware.org/"><img src="https://apps.plentysoftware.org/brand/plenty-apps-logo.svg" width="300" alt="Plenty Apps"></a></p>

<p align="center">A family of free, open-source, local-first Android apps. Private by design, open for anyone to
check, and built to keep working for years without anyone's cloud.</p>

<p align="center"><a href="https://apps.plentysoftware.org/talk/"><img src="https://apps.plentysoftware.org/brand/icons/talk.svg" width="52" alt="Plenty Talk" title="Plenty Talk"></a> <a href="https://apps.plentysoftware.org/phone/"><img src="https://apps.plentysoftware.org/brand/icons/phone.svg" width="52" alt="Plenty Phone" title="Plenty Phone"></a> <a href="https://apps.plentysoftware.org/messages/"><img src="https://apps.plentysoftware.org/brand/icons/messages.svg" width="52" alt="Plenty Messages" title="Plenty Messages"></a> <a href="https://apps.plentysoftware.org/contacts/"><img src="https://apps.plentysoftware.org/brand/icons/contacts.svg" width="52" alt="Plenty Contacts" title="Plenty Contacts"></a> <a href="https://apps.plentysoftware.org/calendar/"><img src="https://apps.plentysoftware.org/brand/icons/calendar.svg" width="52" alt="Plenty Calendar" title="Plenty Calendar"></a> <a href="https://apps.plentysoftware.org/notes/"><img src="https://apps.plentysoftware.org/brand/icons/notes.svg" width="52" alt="Plenty Notes" title="Plenty Notes"></a> <a href="https://apps.plentysoftware.org/to-do/"><img src="https://apps.plentysoftware.org/brand/icons/to-do.svg" width="52" alt="Plenty To Do" title="Plenty To Do"></a> <a href="https://apps.plentysoftware.org/clock/"><img src="https://apps.plentysoftware.org/brand/icons/clock.svg" width="52" alt="Plenty Clock" title="Plenty Clock"></a> <a href="https://apps.plentysoftware.org/calculator/"><img src="https://apps.plentysoftware.org/brand/icons/calculator.svg" width="52" alt="Plenty Calculator" title="Plenty Calculator"></a> <a href="https://apps.plentysoftware.org/voice-recorder/"><img src="https://apps.plentysoftware.org/brand/icons/voice-recorder.svg" width="52" alt="Plenty Voice Recorder" title="Plenty Voice Recorder"></a> <a href="https://apps.plentysoftware.org/wallet/"><img src="https://apps.plentysoftware.org/brand/icons/wallet.svg" width="52" alt="Plenty Wallet" title="Plenty Wallet"></a> <a href="https://apps.plentysoftware.org/maps/"><img src="https://apps.plentysoftware.org/brand/icons/maps.svg" width="52" alt="Plenty Maps" title="Plenty Maps"></a> <a href="https://apps.plentysoftware.org/connect/"><img src="https://apps.plentysoftware.org/brand/icons/connect.svg" width="52" alt="Plenty Connect" title="Plenty Connect"></a></p>

<p align="center"><a href="https://apps.plentysoftware.org/">See all the apps</a> · <a href="https://github.com/plentysoftware/plenty-apps">The shared code</a></p>

## Licence

GPL-3.0. See [LICENSE](LICENSE).

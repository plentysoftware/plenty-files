<p align="center">
  <img src="docs/icon.svg" width="112" alt="Plenty Files icon">
</p>

<h1 align="center">Plenty Files</h1>

<p align="center">
  <strong>All your files, in one place.</strong><br>
  Free and open source, for Android. Private by design: no account, no ads, no tracking.
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-files/releases"><img alt="Beta version" src="https://img.shields.io/github/v/release/plentysoftware/plenty-files?include_prereleases&label=beta&color=ffcd00"></a>
  <img alt="Android 8.0 or newer" src="https://img.shields.io/badge/Android-8.0%2B-0B6E4F">
  <img alt="Licence: GPL-3.0" src="https://img.shields.io/badge/licence-GPL--3.0-0F1F3A">
  <img alt="No account, no ads, no tracking" src="https://img.shields.io/badge/no%20account%20·%20no%20ads%20·%20no%20tracking-grey">
</p>

<p align="center">
  <a href="https://github.com/plentysoftware/plenty-files/releases"><img alt="Download the APK from GitHub" src="docs/badge-download-apk.svg" height="54"></a>
  <a href="https://plentysoftware.org/apps/files/#install"><img alt="Get it on F-Droid from the Plenty Apps repo" src="docs/badge-fdroid.svg" height="54"></a>
  <a href="https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-files"><img alt="Get it on Obtainium" src="https://raw.githubusercontent.com/ImranR98/Obtainium/main/assets/graphics/badge_obtainium.png" height="62"></a>
</p>

<p align="center">
  <a href="#install">Get it</a> ·
  <a href="#what-it-does">What it does</a> ·
  <a href="#build">Build it</a> ·
  <a href="#help">Help</a> ·
  <a href="#privacy">Privacy</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="#part-of-plenty-apps">All Plenty apps</a>
</p>


Plenty Files brings this phone, SD cards, USB drives and your own clouds (Nextcloud, OpenCloud, your NAS) together in one calm, private file manager. Scan documents, fill in and sign PDFs, edit text, free up space safely and send files to phones nearby. Your files never go anywhere you didn't send them.

> **Beta.** Plenty Files is in beta (versions 0.x; the badge above shows the newest). It works and is used every day, but expect the odd rough edge, and keep copies of anything important.
>
> **0.22.0 (beta), next:** a fix-up release on Plenty Core 0.33.0, the same shared code as every other Plenty app. It is built and checked on GitHub, and not released yet.

## What it does

The bottom bar has four tabs: **Clean**, **Browse**, **Scan** and **Share**.

- **Browse**: Downloads, Images, Videos, Audio, Documents and Apps at a tap; Favourites, a Safe folder and the Bin; this phone, SD cards and USB drives (with eject), and your clouds, all on one page.
- **Clouds and network shares**: Nextcloud, OpenCloud, ownCloud and Seafile; WebDAV, SMB (Windows shares and most NAS), SFTP, FTP/FTPS and S3-compatible storage; import remotes from an rclone config. Any folder another app offers (Google Drive, OneDrive, Dropbox apps) opens too. Browse, open, upload, download, rename and delete.
- **Scan**: finds the page, straightens it and cleans it up (colour, grey or crisp black and white), even crinkled receipts. Take each page yourself, or switch Auto on and it takes the page when you hold still (once per page). Save as a PDF or pictures to any folder or cloud. PDFs can have their words read on the phone and laid under the picture, so you can select, copy and search them anywhere.
- **PDFs**: read, find words, select and copy text (even from scanned pages), highlight, draw, type on the page, sign (your signatures are kept on the phone), fill in forms; add PDFs together, split, reorder, turn or remove pages, make smaller, add or remove a password, save pages as pictures, print. Share, Tools and More along the bottom, and a clear Save as soon as something's changed. Every change can be undone, and saving over the original puts the old version in the bin.
- **Opens almost anything, right in the app**: Word, Excel and PowerPoint (and OpenDocument, RTF and CSV) to read, e-books (EPUB), Markdown, pictures, songs and videos; look inside 7z, RAR, tar and other archives and take things out safely. Calendar invites, contact cards and passes go straight to Plenty Calendar, Contacts and Wallet when you have them. Apps (APKs) show what they are and what they ask for before you install. File info shows a SHA-256 checksum. A settings page walks you through making Plenty Files the app that opens them.
- **Search inside documents**: search finds PDFs, Word, Excel, PowerPoint, text and e-books by the words in them, from a small list kept on the phone.
- **Text and Markdown**: open and edit text, Markdown, JSON and other plain-text files. Zip files in and out (with passwords), tucked away in the menu.
- **Clean**: a storage map, then clean-up you check first: junk, duplicates, large files, old screenshots and downloads, installed APKs and app caches. Nothing is ticked that you might want, and everything goes to the bin for 30 days.
- **Share**: send to phones and computers nearby over Wi-Fi (works with the LocalSend app), by QR code, by Bluetooth or with any app. Receiving asks you first, every time. Through your Plenty Connect server, send full-quality files to someone in your household even when you're not home, sealed on your phone so only their phones can open them (up to 2 GB each to start; your server's admin can change that).
- **Safe folder**: files only Plenty Files can see, behind your fingerprint or screen lock. It asks every time, however it's opened (a favourite, a shortcut, another app), locks again when you've been away a couple of minutes, and stays shut while another app is choosing a file.
- **Plenty Connect**: your settings and saved clouds (never their passwords) follow you to your other phones through your own server. Your settings can also go straight to your other phone over Wi-Fi, or through a folder (Settings › Plenty Connect › Other ways to sync). Your files are never sent to it, and nor is anything about one phone (its folders, root access, its name for nearby sharing). A reinstall or a new phone gets your clouds back, and a cloud you remove is removed on your other phones too.
- **Make it yours**, **Accessibility**, **App lock** and **Hide from screenshots**, the same as every Plenty app.

**Planned, not built yet:** Google Drive, OneDrive and Dropbox sign-in, Proton Drive, folder sync, encrypted cloud folders, a Wi-Fi file server and sending straight into other Plenty apps.

## Install

| | |
|---|---|
| **F-Droid** (recommended) | Add the Plenty Apps repo: on your phone, open [https://plentysoftware.org/apps/files/](https://plentysoftware.org/apps/files/) and tap **Add the Plenty Apps repo**, or in F-Droid go to Settings → Repositories → + and paste the link below. Then search for Plenty Files. |
| **Obtainium** | [Add Plenty Files to Obtainium](https://apps.obtainium.imranr.dev/redirect?r=obtainium://add/https://github.com/plentysoftware/plenty-files), or add `https://github.com/plentysoftware/plenty-files`. |
| **APK** | Download it from [Releases](https://github.com/plentysoftware/plenty-files/releases). |

```
https://apps.plentysoftware.org/repo?fingerprint=DA44D65827E471D60B6237021C0DF362D208F990466E1C71A360FDCD469E2A87
```

Every Plenty app is signed with the same key, so all three give you exactly the same app. To check you have the
real thing (SHA-256):

- App signing certificate: `1A:5E:1A:45:D5:A3:11:F2:80:6E:65:D2:73:CE:D9:68:AE:A7:37:F7:D7:0C:9C:5C:8E:B4:BF:E6:2A:45:D8:3B`
- F-Droid repo key: `DA:44:D6:58:27:E4:71:D6:0B:62:37:02:1C:0D:F3:62:D2:08:F9:90:46:6E:1C:71:A3:60:FD:CD:46:9E:2A:87`

<!-- help:start (made by plenty-fdroid tools/make_readmes.py) -->
## Help

### Plenty Files

<details>
<summary><b>How do I add my Nextcloud, NAS or other cloud?</b></summary>

Add it as a cloud: Nextcloud, OpenCloud, ownCloud, Seafile, WebDAV, SFTP, FTP or S3 (SMB, for Windows shares, comes in a later version). Sign-ins are encrypted on the phone. Folders from other apps (like the Nextcloud app) open too.

</details>

<details>
<summary><b>What does Plenty Connect keep for Files?</b></summary>

Only Files' settings and your saved clouds, so a new phone has them. Never your files, and never your passwords.

</details>

<details>
<summary><b>How do I scan a document?</b></summary>

Use the scanner: it finds the page, straightens it and cleans it up. Add more pages, then save a PDF or pictures anywhere.

</details>

<details>
<summary><b>Can I fill in and sign a PDF?</b></summary>

Yes: open the PDF to highlight, draw, add text, fill in forms and sign. You can also merge, split, reorder, rotate or shrink PDFs.

</details>

<details>
<summary><b>What is the safe folder?</b></summary>

A folder only Plenty Files can open, behind your screen lock: other apps can't see what's in it.

</details>

<details>
<summary><b>Is the clean-up safe?</b></summary>

Nothing is deleted without you seeing it first, and anything cleaned up waits in the recycle bin for 30 days.

</details>

<details>
<summary><b>How do I send files to a computer or another phone?</b></summary>

Send to phones nearby over Wi-Fi (it works with LocalSend on computers too), by QR code, or with any app.

</details>

<details>
<summary><b>How do I send a file to someone through Plenty Connect?</b></summary>

Share › **Send through Plenty Connect**, pick the files, then the person. They're sealed on your phone so only that person's phones can open them (your server can't), and they wait on the server until picked up, for 7 days at most. The person opens the same page in Plenty Files to save them. Your server needs Plenty Connect 0.20.0 or newer: if it's older, the page says "Your Plenty Connect server needs an update".

</details>

### Every Plenty app

The same in every app, so you only learn it once. Also on [the help page](https://plentysoftware.org/apps/help/).

**Getting started**

<details>
<summary><b>Is it really free? What's the catch?</b></summary>

There isn't one. Every Plenty app is free and open source (GPL-3.0): no ads, no account, no analytics, no tracking and nothing to pay for. The code is all on GitHub for anyone to read and check.

</details>

<details>
<summary><b>Do I need a server or an account?</b></summary>

No. Every app works fully on its own phone, offline. **Plenty Connect** is an optional server you can run at home so your phones and your household stay in step and backed up. Two phones of your own can also stay in step with no server at all (**Settings › Plenty Connect › Other ways to sync**). Nobody needs an account anywhere.

</details>

<details>
<summary><b>Which Android do I need?</b></summary>

Android 8 or newer, on any phone or tablet. No Google Play services needed, so they run on GrapheneOS, CalyxOS, /e/OS and LineageOS too.

</details>

<details>
<summary><b>How do I get updates?</b></summary>

If you installed from the [Plenty F-Droid repo](https://plentysoftware.org/apps/#install), F-Droid updates them for you. If you installed by hand from GitHub, download the newest APK from the app's releases and open it: it installs over the old one and keeps everything.

</details>

<details>
<summary><b>Why is it called "beta"?</b></summary>

Versions starting with 0 (like 0.20.0) are beta releases: they work, and people use them every day, but expect the odd rough edge and keep a backup of anything important. Version 1.0 means the app is finished and checked on real phones.

</details>

<details>
<summary><b>Android says the app is from an unknown source, or blocks a setting</b></summary>

That's normal for apps not from the Play Store. Allow your app store (or browser) to install apps when Android asks. On Android 13 and newer, some settings (like being the default phone app, or reading notifications) are blocked for side-loaded apps until you allow them: open **Settings › Apps ›** the app, tap the three dots at the top right, then **Allow restricted settings**, and confirm with your screen lock.

</details>

<details>
<summary><b>I had the apps before December 2026, and now there are two of each</b></summary>

The apps moved to Plenty Software, so each one has a new app ID (`org.plentysoftware.…`; it was `family.plenty.…`) and Android treats it as a new app. Install the new one, bring your things across (join Plenty Connect again, or **Move your data** in the old app and bring it in on the new one), check everything is there, then uninstall the old one. If you used the F-Droid repo, remove the old repo and add the new one: the fingerprint is the same.

</details>

**Your data**

<details>
<summary><b>Where is my data kept? Is any of it sent anywhere?</b></summary>

On your phone. It only leaves when you send it: to your own Plenty Connect server, your other phone if you pair them, an account you added (like Nextcloud or Jellyfin), or a person you share with. There is no analytics, crash reporting or advertising ID in any Plenty app.

</details>

<details>
<summary><b>How do I back up?</b></summary>

Open **Settings › Your data › Choose what to export**: tick what goes in (your data, your settings, your Plenty Connect details) and save one file, locked with a password if you like. Keep it somewhere safe, like a USB stick or a cloud folder. **Settings › Backups** makes automatic backups to a folder you pick. With Plenty Connect, your things are on your server too, and the server backs itself up every night.

</details>

<details>
<summary><b>How do I move to a new phone?</b></summary>

**With Plenty Connect:** install the apps on the new phone and join (scan the QR code in the Plenty Connect app and tap **Join all my apps**, or answer **Use Plenty Connect?** when an app starts for the first time). Everything of yours comes straight down.

**Without a server:** on the old phone, open **Settings › Your data › Move to a new phone**, and follow the steps on both phones. Both phones need the same Wi-Fi (or one phone's hotspot). It's encrypted and goes straight from phone to phone. Or save a file with **Choose what to export** on the old phone and bring it in with **Choose what to import** on the new one.

</details>

<details>
<summary><b>Can my two phones stay the same without a server?</b></summary>

Yes. In **Settings › Plenty Connect › Other ways to sync**, choose **Sync with your other phone** on both phones and scan the code one shows with the other (check both show the same six numbers). After that they stay in step whenever they're on the same Wi-Fi, encrypted from phone to phone. The last change wins, and something deleted on one phone goes to the other's recycle bin. **Sync through a folder** does the same through a folder both phones can see (a USB stick, Syncthing, a cloud folder), locked with a password. Each app's page says what it keeps in step.

</details>

<details>
<summary><b>Does bringing something in replace what I have?</b></summary>

No. Bringing things in always adds: anything with the same name is kept twice rather than written over, and nothing you have is removed. With **Choose what to import**, you tick exactly what comes back.

</details>

<details>
<summary><b>I deleted something by mistake</b></summary>

Look in **Settings › Recycle bin** (some apps have it in their menu too): deleted things wait there for 30 days. With Plenty Connect, an admin can also put back anything deleted in the last 30 days from **Recently deleted** on the server's web page or in the Plenty Connect app, and it comes back on every phone it was on.

</details>

<details>
<summary><b>What does the backup password do? I forgot it.</b></summary>

It locks every automatic backup (in **Settings › Backups**), so a copied backup is no use to anyone else. It's kept sealed by your phone's secure hardware. If you forget it, backups made with it can't be opened: nobody (us included) can get it back. Set a new one and make a fresh backup straight away.

</details>

**Plenty Connect (optional)**

<details>
<summary><b>How do I join my household's server?</b></summary>

Easiest: install the **Plenty Connect** app, scan the QR code from the server's web page (**Add a device**), then tap **Join all my apps**. Every Plenty app on the phone joins as you. Apps installed later ask **Use Plenty Connect?** when they start, or say **Welcome back**: one tap and they're in. You can also join one app on its own from its **Settings › Plenty Connect › Scan the QR code**.

</details>

<details>
<summary><b>How do I share something with my family?</b></summary>

Join Plenty Connect first. Then open the list, calendar, note, card or recipe and tap **Share** (**Who sees it**), and choose **Shared with family**: **Everyone in the household** or the people you pick, each able to edit or view only. (**On your account** keeps it to yourself on all your phones; **This phone only** keeps it off the server altogether.) You stay the owner: only you can change who it's shared with, or delete it. Taking a share away takes it off their phones. Without a server, **Share with someone** sends one thing to a phone nearby with a QR code, or through any app.

</details>

<details>
<summary><b>Something shared with me says "View only"</b></summary>

Whoever shared it chose view only. Ask them to change you to **Can edit**.

</details>

<details>
<summary><b>How do I stop syncing, or leave the server?</b></summary>

In the app's **Settings › Plenty Connect**: **Disconnect this app** stops only that app (your data stays on the server). **Leave the server** takes you off on every phone: choose to keep your data on the server, or have it deleted in 30 days. What's on your phones stays on your phones either way.

</details>

<details>
<summary><b>An app asks me to join again</b></summary>

From version 0.20.0 the link between phone and server must be encrypted, and phones that joined before Plenty Connect 0.2.0 can't do that. Scan a new code (the server's **Add a device**, or **Join all my apps** in the Plenty Connect app) and everything carries on: nothing on the phone or the server is lost.

</details>

<details>
<summary><b>Is it safe? Who can see my things on the server?</b></summary>

Only you, and the people you share with. The link between phone and server is encrypted (even at home), the data is encrypted on the server's disk, and each app signs every request with its own key. Admins run the server, but each person has their own space.

</details>

<details>
<summary><b>Where do I find the full guide?</b></summary>

The [Plenty Connect guide](https://github.com/plentysoftware/plenty-connect/blob/main/docs/guide.md) covers setting the server up, people and admins, passphrases, phones, sharing, backups, updates, Home Assistant and getting to it away from home.

</details>

**Settings and privacy**

<details>
<summary><b>Every app's settings are in the same order</b></summary>

On purpose: **Plenty Connect** (with **Other ways to sync**), **Your data**, **Backups** and the **Recycle bin**, then the app's own settings, **Notifications**, **Permissions**, **Make it yours**, **Accessibility**, **Language and region**, **Format**, **Privacy and security**, and **Help**, **Send feedback** and **About**. An app with real technical settings has **Advanced** just before Help; rows an app has nothing for aren't there (Plenty Calculator has no Plenty Connect). **Search settings** at the top finds any setting.

</details>

<details>
<summary><b>How do I lock the app?</b></summary>

Open **Settings › Privacy and security › App lock** and choose fingerprint or face, a PIN or a pattern, and how long it stays unlocked after you leave it. The PIN and pattern are kept on the phone as a salted hash. Turn on **Hide from screenshots** there too: it also blanks the app's preview in your recent apps.

</details>

<details>
<summary><b>What does the Permissions page show?</b></summary>

**Settings › Permissions** lists every permission the app uses, what it's for in plain words and whether it's allowed. Tap one to allow it, or to open Android's page for it. **App permissions** at the bottom opens all of them in Android's settings.

</details>

<details>
<summary><b>Where are units, dates and the 12 or 24-hour clock?</b></summary>

**Settings › Format**: units and measurements, currency, how dates are written, 12 or 24-hour time and the first day of the week. Each starts from your region (**Settings › Language and region**), and you can change any of them. They're the same setting in every Plenty app.

</details>

<details>
<summary><b>Can I copy my look and settings to another app or phone?</b></summary>

Yes: **Settings › Your data › Choose what to export**, tick only **Settings**, then bring the file in on the other phone with **Choose what to import**. It holds settings only (colours, layout, accessibility), never your data or anything secret. **Reset all settings** (**Your data › On this phone**) puts every setting back without touching your data or app lock.

</details>

<details>
<summary><b>Reminders or notifications come late, or not at all</b></summary>

Some phones close apps in the background to save battery. In the app's **Settings › Permissions**, allow notifications and **Alarms and reminders** if it lists them, and set battery use to **Unrestricted**. [dontkillmyapp.com](https://dontkillmyapp.com/) has steps for each phone brand.

</details>

**Problems and ideas**

<details>
<summary><b>The app closed unexpectedly</b></summary>

Sorry about that. The next time you open it, it says so and offers **Copy details**. Those details stay on your phone: nothing is sent anywhere. Paste them into **Settings › Send feedback** (email Plenty Software, or report it on GitHub) and we'll fix it.

</details>

<details>
<summary><b>How do I report a problem or suggest something?</b></summary>

**Settings › Send feedback**: **Email Plenty Software** (no account needed; tick the box to add the app and Android versions and the phone's model, and it shows exactly what goes in), or **Report on GitHub** (needs a GitHub account; everyone can see it). Or email [support@plentysoftware.org](mailto:support@plentysoftware.org) yourself. Security problems: please follow the app's **SECURITY.md** instead of a public issue.

</details>

<details>
<summary><b>Can I help?</b></summary>

Yes: report bugs, suggest ideas, or send a pull request. Every app builds with Android Studio from its GitHub repo (see **Build** on its page).

</details>

Still stuck? [Open an issue](https://github.com/plentysoftware/plenty-files/issues/new) or email [support@plentysoftware.org](mailto:support@plentysoftware.org).
<!-- help:end -->

## Build

From 0.21.0 Plenty Files is written in Rust on [Plenty Core](https://github.com/plentysoftware/plenty-core), with Slint for its screens (branch `rust` until it's released). The Build workflow (`.github/workflows/build.yml`) is the recipe:

```
git clone --recurse-submodules https://github.com/plentysoftware/plenty-files
cd plenty-files
cargo test --workspace
sh plenty-core/tools/ocr-models.sh android/app/src/main/assets
cd crates/app && cargo ndk --platform 26 -t arm64-v8a -o jniLibs build --release && cd ../..
./gradlew -p android assembleDebug
```

`crates/files` is the engine (sorting, paths, kinds, settings, saved clouds, Clean's rules, the reading view's documents, WebDAV and S3, search inside documents, LocalSend's messages and the Receive QR code, the takeover of 0.20.4's files), `crates/logic` the app logic (archives, clouds including SFTP, FTP and another app's folder, Nearby's HTTPS server and multicast, parcels, Other ways to sync, Transfer between devices), `crates/app` the screens and `android/` the manifest. The text reader's two models are fetched by the build and checked against their pinned SHA-256; they're never kept in the repo. The Kotlin app (0.20.4) stays in `app/` until the Rust one is released.

## Credits

From 0.21.0: [Plenty Core](https://github.com/plentysoftware/plenty-core) and [Slint](https://slint.dev/) (GPL-3.0); nearby sharing speaks the open [LocalSend](https://localsend.org/) protocol; also serde_json, sha2, base64, unicode-normalization, jiff, rusqlite with SQLite, ureq and rustls, ring, rcgen, socket2, image, qrcode, zxing-android-embedded, zip, quick-xml, csv, flate2, tar, sevenz-rust2, bzip2 (libbz2-rs-sys), lzma-rs, ruzstd, pulldown-cmark, pdf-writer, lopdf, russh, russh-sftp, tokio, suppaftp, webpki-roots, symphonia (playing songs), ocrs with the ocrs-models (text reading, CC BY-SA 4.0) and Android's own PdfRenderer. Up to 0.20.4 it was built on [Fossify File Manager](https://github.com/FossifyOrg/File-Manager) and [Fossify Commons](https://github.com/FossifyOrg/Commons), with PdfBox-Android, smbj, SSHJ, Apache Commons Net, OkHttp, Bouncy Castle, Zip4j, ZXing, CameraX, Tesseract, libarchive, Media3 and commonmark-java. Thank you to everyone who made them.

## Privacy

No ads, no account, no analytics, no tracking. Your files stay on your phone and go only where you send them: a cloud or share you added, or a phone you share with. See [SECURITY.md](SECURITY.md).

## Part of Plenty Apps

<p align="center"><a href="https://plentysoftware.org/apps/"><img src="https://plentysoftware.org/apps/brand/plenty-apps-logo.svg" width="300" alt="Plenty Apps"></a></p>

<p align="center">A family of free, open-source, local-first Android apps. Private by design, open for anyone to
check, and built to keep working for years without anyone's cloud.</p>

<p align="center"><a href="https://plentysoftware.org/apps/talk/"><img src="https://plentysoftware.org/apps/brand/icons/talk.svg" width="52" alt="Plenty Talk" title="Plenty Talk"></a> <a href="https://plentysoftware.org/apps/phone/"><img src="https://plentysoftware.org/apps/brand/icons/phone.svg" width="52" alt="Plenty Phone" title="Plenty Phone"></a> <a href="https://plentysoftware.org/apps/messages/"><img src="https://plentysoftware.org/apps/brand/icons/messages.svg" width="52" alt="Plenty Messages" title="Plenty Messages"></a> <a href="https://plentysoftware.org/apps/contacts/"><img src="https://plentysoftware.org/apps/brand/icons/contacts.svg" width="52" alt="Plenty Contacts" title="Plenty Contacts"></a> <a href="https://plentysoftware.org/apps/calendar/"><img src="https://plentysoftware.org/apps/brand/icons/calendar.svg" width="52" alt="Plenty Calendar" title="Plenty Calendar"></a> <a href="https://plentysoftware.org/apps/notes/"><img src="https://plentysoftware.org/apps/brand/icons/notes.svg" width="52" alt="Plenty Notes" title="Plenty Notes"></a> <a href="https://plentysoftware.org/apps/to-do/"><img src="https://plentysoftware.org/apps/brand/icons/to-do.svg" width="52" alt="Plenty To Do" title="Plenty To Do"></a> <a href="https://plentysoftware.org/apps/clock/"><img src="https://plentysoftware.org/apps/brand/icons/clock.svg" width="52" alt="Plenty Clock" title="Plenty Clock"></a> <a href="https://plentysoftware.org/apps/calculator/"><img src="https://plentysoftware.org/apps/brand/icons/calculator.svg" width="52" alt="Plenty Calculator" title="Plenty Calculator"></a> <a href="https://plentysoftware.org/apps/voice-recorder/"><img src="https://plentysoftware.org/apps/brand/icons/voice-recorder.svg" width="52" alt="Plenty Voice Recorder" title="Plenty Voice Recorder"></a> <a href="https://plentysoftware.org/apps/wallet/"><img src="https://plentysoftware.org/apps/brand/icons/wallet.svg" width="52" alt="Plenty Wallet" title="Plenty Wallet"></a> <a href="https://plentysoftware.org/apps/music/"><img src="https://plentysoftware.org/apps/brand/icons/music.svg" width="52" alt="Plenty Music" title="Plenty Music"></a> <a href="https://plentysoftware.org/apps/recipes/"><img src="https://plentysoftware.org/apps/brand/icons/recipes.svg" width="52" alt="Plenty Recipes" title="Plenty Recipes"></a> <a href="https://plentysoftware.org/apps/weather/"><img src="https://plentysoftware.org/apps/brand/icons/weather.svg" width="52" alt="Plenty Weather" title="Plenty Weather"></a> <a href="https://plentysoftware.org/apps/warranty/"><img src="https://plentysoftware.org/apps/brand/icons/warranty.svg" width="52" alt="Plenty Warranty" title="Plenty Warranty"></a> <a href="https://plentysoftware.org/apps/gallery/"><img src="https://plentysoftware.org/apps/brand/icons/gallery.svg" width="52" alt="Plenty Gallery" title="Plenty Gallery"></a> <a href="https://plentysoftware.org/apps/mail/"><img src="https://plentysoftware.org/apps/brand/icons/mail.svg" width="52" alt="Plenty Mail" title="Plenty Mail"></a> <a href="https://plentysoftware.org/apps/maps/"><img src="https://plentysoftware.org/apps/brand/icons/maps.svg" width="52" alt="Plenty Maps" title="Plenty Maps"></a> <a href="https://plentysoftware.org/apps/plants/"><img src="https://plentysoftware.org/apps/brand/icons/plants.svg" width="52" alt="Plenty Plants" title="Plenty Plants"></a> <a href="https://plentysoftware.org/apps/connect/"><img src="https://plentysoftware.org/apps/brand/icons/connect.svg" width="52" alt="Plenty Connect" title="Plenty Connect"></a></p>

<p align="center"><a href="https://plentysoftware.org/apps/">See all the apps</a> · <a href="https://github.com/plentysoftware/plenty-apps">The shared code</a></p>

## Licence

GPL-3.0. See [LICENSE](LICENSE).

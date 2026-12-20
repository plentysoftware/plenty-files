# Plenty Files: status

## 0.22.0 released (19 Dec 2026)

- **Released:** https://github.com/plentysoftware/plenty-files/releases/tag/v0.22.0 (pre-release, beta), from `main` fc2d9b0, Release run 50463161815. With PDF marking up (Draw, Highlight, Type text, Sign, Fill in forms, Make it smaller, Password, Save pages as pictures, Print); the release body says so.
- **Signing:** all three APKs (arm64, armv7, x86_64) checked with `apksigner verify --print-certs`: SHA-256 `1a5e1a45d5a311f2806e65d273ced968aea737f7d70c9c5c8eb4bfe62a45d83b`, the family key.
- **F-Droid:** plenty-fdroid repo.yml 50465678543 green; https://apps.plentysoftware.org/repo/index-v1.json lists 0.22.0.
- **Website:** plentysoftware.org deploy.yml 50467247437 green; plentysoftware.org/apps/files/ shows 0.22.0.
- **Old releases:** 0.20.4 deleted; 0.21.0 kept as the fallback. Tags kept.

## Known faults

- Large text: Join Plenty Connect below the notes, out of view; put Join first as Weather a655be7 does. (Screens 50586299954 on the history check, large-text, picture 004: Settings › Plenty Connect shows the two notes and the Join button is off the bottom; found 20 Dec, not caused by the history clean-up.)

## PDF marking up (`pdf-edit`, 19 Dec): built, merged into `rust`

**Green on `pdf-edit` 8ff37a8 (19 Dec):** Build 50418466297, Screens 50421135372 (all six screens; re-run once after Maven Central's 429), Household 50421139244 (debug and release). Merged into `rust` with a merge commit; `rust`'s own checks run on the merge.

On branch `pdf-edit` (from `rust` 16ae641), pull request #1 into `rust`, merged once green. Everything 0.20.4's PDF screens did (`app/src/main/kotlin/…/pdf/`), with its words:

| 0.20.4 | How it's built now |
|---|---|
| Draw | `marks.rs`: one page full screen (screen 19); the line follows the finger (Slint `Path`), 4 inks, Thin/Medium/Thick; written into the page as a PDF line (`files_logic::pdfedit::draw_marks`, lopdf) |
| Highlight | dragged across; 4 highlighters; written as a see-through box (40%, Multiply), as PDFBox did |
| Text | tap where the words go, type them (the words dialog), Small/Medium/Large and the inks; drag to move, tap to change or remove; Helvetica when it has every letter, else the phone's Roboto carried in the PDF (once, with its letters so they can be found) |
| Sign | tap where it goes: your signatures (pictures) or New signature: a pad (dialog 40), Black ink/Blue ink, Clear, Keep it for next time (only on this phone, 0.20.4's `files/signatures/*.png`, so 0.20.4's kept signatures still show); drag to move, the dot to resize; forget one from the list |
| Undo, Done, leaving | Undo takes back the last mark; Done writes them as a new working copy (Undo in Tools has it); Back with marks asks Keep what I added / Throw away changes |
| Fill in | the PDF's form (`pdfedit::fields`, `fill`): words, switches, choices (a menu of its options), Lock the answers in (flattened: each box's look drawn on the page, the form taken away); each answer gets its own look, so it shows in every reader; no form: Add text instead |
| Make it smaller | Smaller (150 dpi, JPEG 72) or Smallest (110 dpi, JPEG 55): every page drawn by Android's renderer, kept as JPEG, made into "Name (smaller).pdf" beside it (`pdfedit::from_pictures`); "already about as small as it can be" when it isn't smaller |
| Password | typed twice, at least 4 characters; AES-256 (lopdf, the same password to open and change it) when the PDF is saved or shared; Take the password off. A locked PDF asks for its password (Locked PDF), opens unlocked as the working copy and is locked again when saved or shared |
| Save pages as pictures | each page a PNG at 150 dpi in a new folder "Name pages" |
| Print | Android's print screen through Plenty Core's `plenty_shell::print` (nothing missing in Core) |
| Share, Open in another app | a changed or locked PDF goes out as a copy with the file's own name, its password back on |

Help has five new questions (marking up, signing, forms, the More tools, saving). Tests: `pdfedit` (password on and off, wrong password, marks on a turned page, a form read, filled and locked in, a smaller copy, signatures kept newest first) and `marks.rs` (paths, simplifying a line, finding words under a finger).

Not as 0.20.4: words are typed on one line (the words dialog has one line; 0.20.4's box took several); the page can't be pinched bigger while marking it up (one finger draws; Slint's touch area has no pinch here); text dragged near a turned page's edge may sit a little differently than on screen.


## Alignment round (18 Dec): 0.22.0 ready on `rust` (not released)

**0.22.0 ready:** on Plenty Core v0.33.0 (the submodule at the tag, b75dbcd), `VERSION_CODE` 24, release note `.github/release-note.md`. **All green on `rust` e18dbad (19 Dec):** Build 50409762502, Screens 50409762389 (all six screens), Household 50409762790 (debug and release). 367312c added `android/gradle.properties` (Gradle 4 GB): Files had none, so with `-p android` packaging and R8 ran on Gradle's 512 MB default and failed. e18dbad shortened Settings › Plenty Connect's note so Join Plenty Connect shows on a small phone. **PDF marking up (`pdf-edit`) merged into `rust` (19 Dec); `rust`'s Build, Screens and Household run again on the merge before release.**

- **Core 0.32.0 (from 0.25.0):** Transfer between devices' buttons and What's stored through `Tapped::Move` (Files answered each in `more.rs`); Help, Plenty Software and the privacy policy through `Tapped::Open`; the scanner's From photos through Android's photo picker (`Pick::Image`), never the file picker; licence `GPL-3.0-only`; Slint from `plenty-core/tools/slint.sh` (Build, Release, Screens, `tools/build-rust.sh`); Household on `rust` too; Screens with 180 minutes a screen. With it, Core's walk carries on after Android's picker comes back (the walks ended at Accounts and clouds; alignment 2). With the move come Plenty Core's fixes for every app: About shows the Core version and Privacy is last; wrapped rows no longer drawn over the next; scrolling shared pages keep clear of the gesture bar; tap to type (a swipe over a text box no longer opens the keyboard); first open's buttons scroll with the words at large text; bottom-bar labels keep their room; the screens walk reaches Settings' end and reports one that stops early.
- **Browse's category tiles** show nothing for their size without All files access (they said "…" for ever; finding 3). With access, "…" while they're counted, as before.

### Feature parity (0.22.0)

Against 0.20.4 (Fossify File Manager) and everything agreed since (part A's passes and part B below).

- [x] Browse (categories, favourites, recent files, the Safe folder, the bin), folders, search (inside documents too); copy, move, rename, delete with Undo; root (Advanced)
- [x] Archives: zip and unzip, 7z, tar, gz, bz2, xz, zst, AES-256 zips with a password
- [x] Clouds: Nextcloud, OpenCloud, ownCloud, Seafile, WebDAV, S3, SFTP (Check this server), FTP and FTPS, another app's folder, rclone import
- [x] The reading view (text, Markdown, Word, Excel, PowerPoint, OpenDocument, EPUB, RTF, CSV, web pages) with find; PDF pages and PDF tools; songs and videos
- [x] The scanner into PDF, JPEG or PNG with the words as text; Clean
- [x] Phones nearby (LocalSend), Send through Plenty Connect, Waiting for you, QR sending; choosing files for another app; files shared into Files
- [x] Plenty Connect, Sync with another device and through a folder; Your data, Backups, Transfer between devices; App lock
- [ ] **SMB shares:** one SMB client in Plenty Core for Files and Music (family answer 81): Core.
- [x] **PDF marking up**: Draw, Highlight, Text, Sign, Fill in, Make it smaller, Password, Save pages as pictures, Print (branch `pdf-edit`, see the top)
- [ ] **Progress notifications for long copies:** not built in this round.

### Left, and why

- The three above.
- The full-screen All files request after Start fresh (finding 2) is how Files starts: it can't show files without it; Not now goes on.
- "Add a cloud or share" lists 15 kinds with no search (finding 5): a design question for the phone round.
- The Kotlin `app/` stays while `walkthrough.yml` opens 0.20.4's viewers by activity (alignment 5).
- Join with the camera denied (finding 1): Core 0.33.0's flow.
- Open question for Declan (alignment 3): a file chosen for another app, Share into Files and Move/Copy open at the phone's top folder; suggested: the Home folder setting.

> **For Plenty Gallery's helper (16 Dec):** the shell's reply piece is Plenty Core `files-core` commits **6961c35** and **de8ebd2** (its tests' clippy): `crates/plenty-shell/src/reply.rs`, `PlentyReply.java`, a row in `docs/SHELL.md`; self-contained (6961c35 also carries `plenty_sync::parcels` copied unchanged from `gallery-core` 7053741). API: `reply::asked(phone) -> Option<Asked>` (`question`: Choose, Make or Ringtone; `types`, `multiple`, `title`; `Asked::takes(mime)`, `Asked::new_file_type()`), `reply::give(phone, &paths, mime, write) -> bool` (one or more files back through `PlentyFiles`, then the app closes), `reply::cancel(phone)`. Cherry-pick both, or copy those three files. The manifest's `<intent-filter>`s are the app's (see Files' `android/app/src/main/AndroidManifest.xml`).

## Alignment round, first pass (18 Dec)

- Browse: three category tiles to a row, each a third of the row (hidden tiles took the row's spacing, so the tiles stepped like stairs and ran off the edge, their names cut to "Do…"); the bottom bar's pill is on Browse when Browse shows (the bar reads Clean, Browse, Scan, Share, the pages count Browse as 0). Commits 7beb602, 2facace, fd7f207 and 1bfe76a (rows never wider than the screen, a tile as tall as its words); last runs Build 50096263663 and Screens 50096263848 green, the pictures show three tiles to a row at normal and large text (a short last row's two tiles come out a little wider than a third). Long names are cut on a small phone ("Downlo…", "Docume…"). Check Browse on the Pixel at the next phone check.

## Version

Released: **0.21.0 (beta), rewritten in Rust** (16 Dec 2026, `v0.21.0 at 4f971bd`), on `main` and `rust`, VERSION_CODE 23 (APKs 231, 232, 233), on **Plenty Core 0.25.0** (612d5dd, Files' pieces released). Before it: 0.20.4 (beta), Kotlin. Going online now lists what Files reaches (it said "This app doesn't go online").

**On `rust`, not released (17 Dec, a6372e5, Build 49845680737 green):** the reading view's Find now shows its hits, underlined in the accent, the one Next and Previous are on in bold too (Plenty Core's `MarkdownView` has no highlight, so the hit's block is redrawn from its plain words while Find is open); SFTP's Check this server and changed-key warning show the fingerprint in groups of four (`files::misc::fingerprint_grouped`), so it wraps instead of being cut off at the right edge; the kept fingerprint is unchanged. Not yet looked at on the phone. They reach `main` at the next update.

## Rust rewrite: part A (16 Dec)

- **Third pass (16 Dec):** Build green on `rust` at 82691a2 (run 49664953679); Plenty Core `files-core` d30e8e5, Check green (run 49664880212), with Core 0.22.0 merged in (Gallery's pieces; the reply and parcels files were already the same). Screens green on all six screens at 67d8a6e (run 49653068215 failed on the old `dir: android`; fixed: `-p android` from the top; run 49654008467 passed); Household green, debug and release (run 49654017452).
  - Core: origin/main (0.21.0) merged into `files-core` (e50559d), then 0.22.0 (d30e8e5); `plenty-pdf` gains page work behind its `pages` feature (lopdf: arrange, turn, extract, merge, each page's words, find, page ranges).
  - Engine (43 tests): the Receive QR code (`plentyfiles://receive?…`, 0.20.4's), a file's SHA-256 from LocalSend senders, SSH server keys encoded as Java did (0.20.4's trusted fingerprints still match). Logic (23 tests): `nearby.rs` (LocalSend's HTTPS server on rustls, this phone's certificate, multicast discovery and announce, receiving with the person asked and each file checked, sending with the fingerprint checked), `places.rs` (SFTP on russh, FTP/FTPS on suppaftp, another app's folder through the shell's `DocTree`), `devices.rs` (Other ways to sync's one settings record).
  - App (`third.rs`, `othersync.rs`): phones nearby on the Share tab, Send to a phone nearby (selection's More), Receive (asks about each sender; My code, Waiting for you, Folder), QR code sending; songs play in Files (plenty-audio); PDF Tools (Find, Pages, Turn this page, Remove this page, Add another PDF, Split, Undo, Save changes, Save as a copy), pages drawn away from the screen's thread; SFTP's Check this server; Add a cloud › Another app's folder; Settings › Other ways to sync (pairing, folder sync), as Recipes.
- **Second pass:** Build green on `rust` at cbf3600 (run 49635400525: three debug APKs); Plenty Core `files-core` de8ebd2, Check green (run 49630503205). First pass: c25467c (run 49617410524), Core 627b78f.
- Outline: `the inbox/4-Apps/Files/20261216 Plenty Files Rust outline 1.0.0.md` (copy in `docs/handovers/`).
- Engine `crates/files` (40 tests): the first pass's, plus the reading view's documents (Word, Excel, PowerPoint, OpenDocument, EPUB, RTF, CSV, web pages), WebDAV and S3 requests and answers (S3 Signature V4), search inside documents' index, Nearby's LocalSend v2 messages.
- Logic `crates/logic` (16 tests): the first pass's, plus Zip and Unzip and other archives (7z, tar, gz, bz2, xz, zst; nothing written outside the folder, links never followed, free space checked; AES-256 zips), browsing WebDAV and S3 over Plenty Core's network (plain http only at home), Send through Plenty Connect and parcels waiting (0.20.4's inbox key kept), search inside documents, Transfer between devices.
- App `crates/app` (`more.rs` is the second pass): the reading view with find and chapters (e-books open where you were up to), PDF pages (Previous, Next, Go to page), inside an archive (open a file, Take out everything; a locked one asks its password), Zip and Compress with a password, browsing a cloud (open, Upload, New folder, Save to Downloads, Rename, Delete), the scanner (Plenty Core's) and Save scan (PDF, JPEG or PNG; the words too as a .txt, by Plenty Core's text reader), Send through Plenty Connect, Waiting for you (Share's Receive), choosing files for another app (GET_CONTENT, PICK, CREATE_DOCUMENT, ringtones), files shared into Files (save in a folder or send on), search inside documents on Browse, the grid's picture thumbnails, File arrived, Transfer between devices (file, share, phone nearby, both ways). Back twice now leaves on the second press (it took three).
- Plenty Core `files-core`: the shell's `storage` (first pass), the shell's `reply` (new), `plenty_sync::parcels` (Gallery's, copied unchanged). Core `main` is now 0.21.0 (Voice Recorder's); `files-core` is on 0.20.0, for the main session to merge.
- **Not in yet (part B):** progress notifications for long copies; SMB and PDF marking up are held.

## Part B: the Pixel 9a (16 Dec), done

Debug build ce52648 (Build run 49691342055, green; Core `files-core` 6ea5437) is on the Pixel; the first run was 90ebc37 (run 49688436955).

- **Black screen on first run is the screenshot lock:** a new install hides screens from screenshots (Plenty Core's default), so every screenshot and the uiautomator dump are black or empty. For testing, place `plenty_secure_screen=false` and `plenty_screenshots_asked=true` in `shared_prefs/Prefs.xml` before first open. Slint's accessibility tree isn't visible to uiautomator, so the phone is read by screenshots only.
- **Worked on the Pixel:** the takeover (Prefs sort and favourites, a saved cloud, the old bin entry was swept as over 30 days old), opening straight into a folder (VIEW file:// with resource/folder), the text editor, reading view on docx, pptx, epub, xlsx and md (Find shows 1 of 3), PDF pages, Find, Pages (remove, Done), Turn, Split every page, Save changes and Save as a copy, a locked zip's password, Take it all out (plain zip), Compress with a password (AES-256, opens with 7z), songs (mp3, m4a, flac start; leaving abandons audio focus), New folder, Rename, Copy to, Move to, Settings pages (Plenty Connect, Other ways to sync, Your data, Recycle bin, Browsing, Clean, Scanner, Sharing, Accessibility, Language and region, Format, Privacy and security, Make it yours with Theme changing live, About: App 0.21.0, Core 0.22.0), GET_CONTENT, PICK and CREATE_DOCUMENT cancel with Back at the top, SFTP (Check this server, browse, New folder, Rename, Delete), FTP (browse, New folder), S3 on MinIO (list).
- **Fixed:** a short list (Pages, inside an archive, a cloud's files) made the top and bottom bars grow to fill the screen; a locked archive's password dialog showed "Type the password for %s again (passwords never sync…)": now "Locked archive", and the taking out that asked goes on with the password; the bin's move now falls back to copy and remove if a rename into Android/data is refused (kept as a safeguard: the "Can't go in the bin" I saw first was my own doing, a bin folder pre-made by adb as the shell user; with the folder left to the app, delete, Undo's toast and Bring it back from Settings › Recycle bin all worked); WebDAV, Nextcloud and ownCloud never listed (ureq refuses PROPFIND, MKCOL, MOVE as non-standard methods: Core 6ea5437 allows them); a held row also opened the file on release.
- **After the fixes, checked on ce52648:** bars normal on the archive and cloud lists, WebDAV (list, New folder, Rename, Delete), delete to the bin with the Undo toast, Bring it back from the Recycle bin, a held row shows its menu without opening, App lock set and removed (PIN), Theme.
- **Not checked:** rename and delete in FTP and S3, upload (the picker would show Declan's folders), Pages after the fix, Help, Notifications and Permissions pages, Back twice, Share into Files (the save step opens at the phone's top folder, which lists Declan's folders), choosing a file for another app (also opens at the top folder: only Back to cancel was checked), phones nearby (needs a second phone), the scanner (camera), Add another PDF (picker), Clean, Storage map, Recent files and category views (they list Declan's files).
- **Slips (told plainly):** (1) a stray Back tap on plenty-test's top bar took the app up to Download for a moment; one screenshot was taken there and deleted unseen, and a long-press and a menu opened there were never carried out (no file touched); the app was reopened straight into plenty-test. (2) A swipe (scroll only) may have landed in another app (GitHub) that Declan had open. Nothing of Declan's was listed, read, copied, moved or changed.

## Questions for Declan

- Answered: Privacy and security's Going online used to say "This app doesn't go online." The released app lists what Files reaches (clouds you add, Plenty Connect and the text-reading models' download).
- Choosing a file for another app, Share into Files and Move/Copy all open at the phone's top folder, which lists every folder on the phone. Suggested: open them in the Home folder setting; needs your answer.

## Decisions made for Declan

- 16 Dec: Recent files are back (answer 69), a chip beside Favourites, Safe folder and Bin.
- 16 Dec: deleting goes straight to the bin with Undo (answer 36); only a drive without a bin, and a cloud, ask "Delete for good".
- 16 Dec: cloud passwords stay where 0.20.4 sealed them (`plenty_files_secrets`), read through Plenty Core's `secret::Sealed`: nothing moved, nothing to retype. The parcels' inbox key too (`secret_parcel_inbox_private`).
- 16 Dec: the clouds file says `"app":"plenty-files"` as 0.20.4 writes it (the handover said "files").
- 16 Dec: Storage and clouds are cards one under another; Browse's eight categories in a 3-column grid.
- 16 Dec (third pass): 0.20.4 played songs itself (Media3), so songs play in Files through Plenty Core's `plenty-audio` and the shell's speaker (Play, Back 10 s, Ahead 10 s, Share, Open with); videos open in the phone's own player (answer 48).
- 16 Dec: RAR, ISO and CAB open in another app (no free Rust reader for RAR; unrar's licence isn't free software). Zip, 7z, tar, gz, bz2, xz and zst open in Files.
- 16 Dec: a zip with a password is AES-256 (0.20.4's zip4j could do either); zips locked the old way still open.
- 16 Dec: libbzip2's own licence (BSD-style, GPL-compatible) allowed in `deny.toml`, for .bz2 and 7z.
- 16 Dec: Save scan asks the name (it starts as "Scan 2026-12-16 09.30") and saves as the Scan settings say; Read the words saves a .txt beside the scan.
- 16 Dec (third pass): Receive is a screen of its own: phones nearby may send while it's open (each sender asked, "Take them" or "No thanks"), with My code, Waiting for you (parcels) and Folder. Files go to Settings › Sharing's folder, else Download/Plenty Files (0.20.4's).
- 16 Dec (third pass): Nearby gets a new certificate, kept in the app's own folder (0.20.4's `files/localsend.p12` is left where it is): phones nearby see this phone's new fingerprint once. A LocalSend phone that wants a PIN is told to turn it off (0.20.4 couldn't send a PIN either).
- 16 Dec (third pass): Send to a phone nearby is in the selection's More menu; tapping a phone on the Share tab (or scanning its code) opens the files to choose from first.
- 16 Dec (third pass): PDF Pages picks pages by tapping and moves them with Earlier and Later (no dragging in the list yet); Done or Throw away changes on leaving. Save changes puts the old file in the bin (as 0.20.4), Save as a copy writes "name (edited).pdf" beside it.
- 16 Dec (third pass): SFTP server keys are checked as 0.20.4 kept them (over Java's encoding of the key), so servers trusted before stay trusted; a new one asks Check this server, a changed one warns first.
- 16 Dec (third pass): Other ways to sync syncs the one settings record 0.20.4 did (`settings`/`settings`, app key `files`), never clouds or files.
- 16 Dec: Transfer between devices carries the settings file and the clouds file in Plenty Core's Export everything (no passwords inside, so it isn't locked).
- 16 Dec: File arrived uses a new channel, `files_arrived` (0.20.4 had no notifications of its own).
- 16 Dec: a PDF page is drawn when it's shown (Android's renderer, one page at a time), 1,440 pixels wide.
- 17 Dec: the old Kotlin app/ stays on rust for now (Declan said to remove it; not yet): walkthrough.yml (.github/tools/files_walk.py) opens 0.20.4's Kotlin viewers by their Android activities (Archive, Defaults, DocViewer, Media, Pdf, Scan). The Rust app is one Android screen with none of these, so the check can't go through the same screens until it's rewritten for the Rust app; app/ goes then (and its model files with it), with the workflow moved to android/ as Budget's, Recipes' and To Do's were. Screens now checks the Rust app with Plenty Core's screens check on the six screens (it was plenty-apps' shared check on the Rust app), as Calendar and Camera do; before the first start, tools/screens-before.sh has the made-up person allow screenshots (shared_prefs/Prefs.xml, taken over at the first start); until that's answered the app hides itself, so every picture was black (Price Tracker's find, 17 Dec); a broken step fails the check.

## Held (suggested answer built)

- SMB shares (answer 81): one SMB client in Plenty Core for Files and Music, `smb2`, when either part B reaches it. Until then an SMB place keeps its details and says opening clouds comes next.
- PDF marking up (PDFium, answer 48): after reading, find and page work are checked on the Pixel.

## Part B checks first

- Phones nearby: the Share tab lists another Plenty Files phone and the LocalSend app; send both ways (Receive asks, the file lands in Download/Plenty Files); My code scanned from the other phone's QR code way; a phone with Receive closed refuses.
- Songs: an MP3, an M4A and a FLAC play, pause, skip; leaving stops; headphones out pauses.
- PDF Tools: Find, Pages (turn, Earlier/Later, remove, Done), Turn this page, Remove this page, Add another PDF (from Downloads), Split (every page, 1-2), Undo, Save changes (old one in the bin), Save as a copy; pages come in smoothly.
- SFTP (Check this server, then browse, upload, rename, delete), FTP at home, FTPS out; Add a cloud › Another app's folder (Google Drive or a USB stick) browses and saves.
- Other ways to sync: pair with a phone still on 0.20.4 and with this build; folder sync; a settings change arrives on the other phone.

- The update over 0.20.4: settings, favourites, per-folder sorts, clouds (no password retyped), the bin's files back where they were, the safe folder untouched.
- Choosing a file from another app (Gmail's attach, a ringtone, CREATE_DOCUMENT from a notes app): it opens Files, hands the file back and closes; Back at the top cancels.
- Share into Files from Photos: Save to a folder.
- The scanner: camera, corners, Add a page, Save scan (PDF and JPEG), Read the words (the models are in the APK).
- The reading view on a .docx, .xlsx, .pptx, .odt, .epub (where you were up to), .md, .csv; find jumps near each match.
- A PDF's pages; a .zip, a locked .zip, a .7z and a .tar.gz: open a file inside, Take out everything; Compress and Compress with a password.
- A Nextcloud and an S3 bucket: list, open, Upload, New folder, Rename, Delete.
- Send through Plenty Connect to someone on the test server, and Waiting for you on their phone; Transfer between devices both ways.
- Back twice on Browse with "Press Back twice" on: the second press leaves.

## For the Plenty Connect chat

- plenty-fdroid `tools/apps.py`: still says "Coming soon: Google Drive, OneDrive…". Reword or drop it; add the File arrived notification at 0.21.0.

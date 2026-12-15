# Plenty Files: status

> **For Plenty Gallery's helper (16 Dec):** the shell's reply piece is Plenty Core `files-core` commits **6961c35** and **de8ebd2** (its tests' clippy): `crates/plenty-shell/src/reply.rs`, `PlentyReply.java`, a row in `docs/SHELL.md`; self-contained (6961c35 also carries `plenty_sync::parcels` copied unchanged from `gallery-core` 7053741). API: `reply::asked(phone) -> Option<Asked>` (`question`: Choose, Make or Ringtone; `types`, `multiple`, `title`; `Asked::takes(mime)`, `Asked::new_file_type()`), `reply::give(phone, &paths, mime, write) -> bool` (one or more files back through `PlentyFiles`, then the app closes), `reply::cancel(phone)`. Cherry-pick both, or copy those three files. The manifest's `<intent-filter>`s are the app's (see Files' `android/app/src/main/AndroidManifest.xml`).

## Version

0.20.4 (beta) released. Rust rewrite on branch `rust`: 0.21.0, VERSION_CODE 23 (APKs 231 to 233), Plenty Core on `files-core`.

## Rust rewrite: part A (16 Dec)

- **Second pass:** Build green on `rust` at cbf3600 (run 49635400525: three debug APKs); Plenty Core `files-core` de8ebd2, Check green (run 49630503205). First pass: c25467c (run 49617410524), Core 627b78f.
- Outline: `/srv/plenty-inbox/4-Apps/Files/20261216 Plenty Files Rust outline 1.0.0.md` (copy in `docs/handovers/`).
- Engine `crates/files` (40 tests): the first pass's, plus the reading view's documents (Word, Excel, PowerPoint, OpenDocument, EPUB, RTF, CSV, web pages), WebDAV and S3 requests and answers (S3 Signature V4), search inside documents' index, Nearby's LocalSend v2 messages.
- Logic `crates/logic` (16 tests): the first pass's, plus Zip and Unzip and other archives (7z, tar, gz, bz2, xz, zst; nothing written outside the folder, links never followed, free space checked; AES-256 zips), browsing WebDAV and S3 over Plenty Core's network (plain http only at home), Send through Plenty Connect and parcels waiting (0.20.4's inbox key kept), search inside documents, Transfer between devices.
- App `crates/app` (`more.rs` is the second pass): the reading view with find and chapters (e-books open where you were up to), PDF pages (Previous, Next, Go to page), inside an archive (open a file, Take out everything; a locked one asks its password), Zip and Compress with a password, browsing a cloud (open, Upload, New folder, Save to Downloads, Rename, Delete), the scanner (Plenty Core's) and Save scan (PDF, JPEG or PNG; the words too as a .txt, by Plenty Core's text reader), Send through Plenty Connect, Waiting for you (Share's Receive), choosing files for another app (GET_CONTENT, PICK, CREATE_DOCUMENT, ringtones), files shared into Files (save in a folder or send on), search inside documents on Browse, the grid's picture thumbnails, File arrived, Transfer between devices (file, share, phone nearby, both ways). Back twice now leaves on the second press (it took three).
- Plenty Core `files-core`: the shell's `storage` (first pass), the shell's `reply` (new), `plenty_sync::parcels` (Gallery's, copied unchanged). Core `main` is now 0.21.0 (Voice Recorder's); `files-core` is on 0.20.0, for the main session to merge.
- **Not in yet (third pass or part B):** Nearby (LocalSend sending and receiving: the messages are in the engine; the HTTPS server and multicast aren't), QR, Other ways to sync (settings only), browsing SFTP, FTP and another app's folder (their details are kept; they say opening comes next), PDF page work and find in PDFs (PDFs are found by name), progress notifications for long copies.

## Paused (third pass of part A, 16 Dec): where it is

- **Done:** Plenty Core `files-core` has Core 0.21.0 merged in (e50559d, the shell's lib.rs conflict kept both sides) and `plenty-pdf`'s page work behind its `pages` feature (c235bdc: arrange, turn, extract, merge, each page's words, find, page ranges, on lopdf; its tests pass here; Check runs it). The app's `plenty-core` submodule points at c235bdc.
- **Decided:** 0.20.4 played songs itself (ExoPlayer in `MediaActivity`), so songs will play in Files through `plenty-audio` and the shell's speaker (as Voice Recorder's player); videos stay with the phone's own player.
- **Next, in order:** (1) logic `nearby.rs`: LocalSend's HTTPS server (rustls, a certificate made with rcgen, kept in the app's own folder), multicast discovery and announce (socket2; the multicast lock by the shell's `nearby::Wifi::advertise(&[], 0)`), receive with the person asked, send with the fingerprint checked; the QR text `plentyfiles://receive?h=…&p=…&f=…&n=…` in the engine; (2) remote places SFTP (russh with ring, russh-sftp), FTP/FTPS (suppaftp `rustls-ring`), another app's folder (the shell's `DocTree`); (3) logic `devices.rs` and app `othersync.rs` from Recipes' (the one `settings` record, 0.20.4's SettingsSource); (4) the app's screens for all of it, the PDF tools (Pages, Turn, Remove, Merge, Split, Find) and the song player; (5) push, Build and Check green, the screens and household workflows, then STATUS, README, release note, card, log.

## Decisions made for Declan

- 16 Dec: Recent files are back (answer 69), a chip beside Favourites, Safe folder and Bin.
- 16 Dec: deleting goes straight to the bin with Undo (answer 36); only a drive without a bin, and a cloud, ask "Delete for good".
- 16 Dec: cloud passwords stay where 0.20.4 sealed them (`plenty_files_secrets`), read through Plenty Core's `secret::Sealed`: nothing moved, nothing to retype. The parcels' inbox key too (`secret_parcel_inbox_private`).
- 16 Dec: the clouds file says `"app":"plenty-files"` as 0.20.4 writes it (the handover said "files").
- 16 Dec: Storage and clouds are cards one under another; Browse's eight categories in a 3-column grid.
- 16 Dec (second pass): songs and videos open in the phone's own player (answer 48), until Music's player pieces are on Plenty Core's main; then Files uses them.
- 16 Dec: RAR, ISO and CAB open in another app (no free Rust reader for RAR; unrar's licence isn't free software). Zip, 7z, tar, gz, bz2, xz and zst open in Files.
- 16 Dec: a zip with a password is AES-256 (0.20.4's zip4j could do either); zips locked the old way still open.
- 16 Dec: libbzip2's own licence (BSD-style, GPL-compatible) allowed in `deny.toml`, for .bz2 and 7z.
- 16 Dec: Save scan asks the name (it starts as "Scan 2026-12-16 09.30") and saves as the Scan settings say; Read the words saves a .txt beside the scan.
- 16 Dec: Share's Receive opens Waiting for you (parcels through Plenty Connect) until Nearby is in.
- 16 Dec: Transfer between devices carries the settings file and the clouds file in Plenty Core's Export everything (no passwords inside, so it isn't locked).
- 16 Dec: File arrived uses a new channel, `files_arrived` (0.20.4 had no notifications of its own).
- 16 Dec: a PDF page is drawn when it's shown (Android's renderer, one page at a time), 1,440 pixels wide.

## Held (suggested answer built)

- SMB shares (answer 81): one SMB client in Plenty Core for Files and Music, `smb2`, when either part B reaches it. Until then an SMB place keeps its details and says opening clouds comes next.
- PDF marking up (PDFium, answer 48): after reading, find and page work are checked on the Pixel.

## Part B checks first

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

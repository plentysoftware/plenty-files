# Plenty Files: status

> **For Plenty Gallery's helper (16 Dec):** the shell's reply piece is Plenty Core `files-core` commit **6961c35** (`crates/plenty-shell/src/reply.rs`, `PlentyReply.java`, a row in `docs/SHELL.md`; self-contained, nothing else in that commit but `plenty_sync::parcels` copied unchanged from `gallery-core` 7053741). API: `reply::asked(phone) -> Option<Asked>` (`question`: Choose, Make or Ringtone; `types`, `multiple`, `title`; `Asked::takes(mime)`), `reply::give(phone, &paths, mime, write) -> bool` (one or more files back through `PlentyFiles`, then the app closes), `reply::cancel(phone)`. Cherry-pick it, or copy those three files.

## Version

0.20.4 (beta) released. Rust rewrite on branch `rust`: 0.21.0, VERSION_CODE 23 (APKs 231 to 233), Plenty Core on `files-core`.

## Rust rewrite: part A, first pass (16 Dec)

- Build green on `rust` at c25467c (run 49617410524: three debug APKs); Plenty Core `files-core` 627b78f, Check green (run 49604408079).

- Outline: `/srv/plenty-inbox/4-Apps/Files/20261216 Plenty Files Rust outline 1.0.0.md` (copy in `docs/handovers/`).
- Engine `crates/files` (30 tests: sorting and views as 0.20.4, paths in words and chips, kinds, settings rules, clouds and their cleaning, the clouds file and the bin entries written as 0.20.4's org.json, the Plenty Connect record, Clean's rules, zip-slip safety, rclone, server keys, e-book places, the takeover of 0.20.4's shared_prefs).
- Logic `crates/logic` (10 tests: what's kept, the takeover end to end with the bin, listing, search, categories, recent files, copy and move a piece at a time, the bin as 0.20.4, the safe folder, Clean's look-through with duplicates by contents, Plenty Connect's settings record, Your data, Settings pages).
- App `crates/app`: Browse, Clean (Review, Storage map), Scan (recent scans), Share, a folder with path chips, Sort, View, Selecting, New, File info, Add a cloud or share and the sign-in form, the text editor, pictures, Settings, first open, Plenty Connect, App lock.
- `android/` keeps 0.20.4's MainActivity, SplashActivity (folder shortcuts), ReadTextActivity, MediaActivity, SettingsEntry; screens and household build the Rust app (`:app:checkDebug`, `tools/build-rust.sh`); walkthrough by hand only.
- **Not in yet (second pass):** the scanner and Save scan; PDF, document, e-book, media and archive viewers; browsing clouds; Nearby (LocalSend), Receive, QR, Send through Plenty Connect, parcels; choosing files for another app (GET_CONTENT, PICK, CREATE_DOCUMENT, ringtones: needs a shell result piece) and SEND into Files; Zip/Unzip; search inside documents; notifications; thumbnails in the grid; Transfer between devices.

## Decisions made for Declan

- 16 Dec: Recent files are back (answer 69), a chip beside Favourites, Safe folder and Bin.
- 16 Dec: deleting goes straight to the bin with Undo (answer 36); only a drive without a bin asks "Delete for good".
- 16 Dec: cloud passwords stay where 0.20.4 sealed them (`plenty_files_secrets`), read through Plenty Core's `secret::Sealed`: nothing moved, nothing to retype.
- 16 Dec: the clouds file says `"app":"plenty-files"` as 0.20.4 writes it (the handover said "files").
- 16 Dec: Storage and clouds are cards one under another (not sideways); Browse's eight categories in a 3-column grid.
- 16 Dec: Other ways to sync (settings only) waits for the second pass; Plenty Connect carries settings and clouds now.

## Held (suggested answer built)

- SMB shares (answer 81): one SMB client in Plenty Core for Files and Music, `smb2`, when either part B reaches it. Until then an SMB place keeps its details and says opening clouds comes next.
- PDF marking up (PDFium, answer 48): after reading, find and page work are checked on the Pixel.

## Part B checks first

- The update over 0.20.4: settings, favourites, per-folder sorts, clouds (no password retyped), the bin's files back to where they were, the safe folder untouched.
- All files access card on Browse; folders, Sort, View, Selecting, Move to bin with Undo, Copy to and Move to; File info's checksum.

## For the Plenty Connect chat

- plenty-fdroid `tools/apps.py`: still says "Coming soon: Google Drive, OneDrive…". Reword or drop it; add the File arrived notification at 0.21.0.

20261216 · Plenty Files Rust outline · 1.0.0

# Plenty Files in Rust: the outline

**For:** Declan, and the helpers on Plenty Files' Rust rewrite. **From:** the part A helper, 16 December 2026. **Built from:** the design handover 1.0.0 (14 December), the 11 mock-ups, the family review answers, the App rebuild playbook 1.0.0, and today's Kotlin (0.20.4, `main` at 22bc479). **Version:** 0.21.0 (beta), VERSION_CODE 23 (answer 73); each processor's APK gets VERSION_CODE × 10 + 1, 2 or 3 (231 to 233), all above 0.20.4's 22.

## What gets built, in what order

Part A (the laptop, this helper), then part B (the Pixel 9a, a separate helper). The main session releases Plenty Core and the app.

| # | Piece | Where | What |
|---|---|---|---|
| 1 | This outline | inbox | |
| 2 | Branch `rust` | `plenty-files` | A Cargo workspace beside the Kotlin, Plenty Core as a submodule on `files-core` |
| 3 | **The engine** | `crates/files` | Facts and rules with no phone: sorting exactly as 0.20.4 (Name, Size, Last changed, Type; numbers in names in order; per-folder keys `sort_folder_<path>`), view per folder, paths in words ("This phone › Download") and path chips, kinds of file and categories, sizes in words, every setting with its key, default and rules (scanner choices, this phone's own keys), saved clouds (the `plenty_files_clouds` JSON, cleaning for Plenty Connect, sign-ins taken out of addresses, merging with removed ones), the clouds file both ways (`{"app":"plenty-files","version":1,…}`), the Plenty Connect record (`files-<person>`, `{app, values: {settings, clouds, removed}}`), the http rule, SFTP server keys, Clean's rules (one copy of each duplicate always kept, never inside Android/ or hidden folders), archive path safety (no `..`, no absolute paths, no links out), rclone's config read, the file bin's entries (`{from, held, dir}`, "name (restored)"), File info, LocalSend's messages, e-book places, the takeover of 0.20.4's files byte for byte |
| 4 | **Plenty Core pieces** | `files-core`, worktree `~/plenty/plenty-core-files` | See "For Plenty Core" below |
| 5 | **App logic** | `crates/logic` | What's kept in Plenty Core's store, the takeover end to end, listing folders and categories, copy and move streamed (over 8 MB never held whole), rename, new, the bin with Undo, Clean's look-through, the safe folder's lock, Plenty Connect's round for the one settings record, Your data, Settings pages, the Phone trait with a fake |
| 6 | **Screens** | `crates/app` (Slint on `plenty-ui`) | Browse, a folder (and the category screens), Selecting, Sort, View, New, Favourites, Recent files, Safe folder, the bin, Clean with Review and Storage map, Scan (Plenty Core's scanner), Share, Add a cloud or share and its form, File info, the text editor, the viewers, first open, every Settings page |
| 7 | **Android** | `android/` | The manifest keeping every 0.20.4 component name (MainActivity, SettingsEntry, the viewers' activities, SaveAsActivity, SendActivity), every intent (VIEW, EDIT, GET_CONTENT, PICK, CREATE_DOCUMENT, ringtone picker, SEND, SEND_MULTIPLE, SEARCH, APPLICATION_PREFERENCES), the FileProvider, the permissions in handover §9 and nothing else |
| 8 | **Workflows** | `.github/workflows` | `build.yml` (engine, logic, licences, three APKs) and `release.yml` (signed, per processor); the old `screens.yml` and `household.yml` build the Rust app |

Part B checks every screen on the Pixel, fixes, takes the screenshots and writes STATUS, REWRITE, the release note and the README.

## The hard parts, and how

- **Big folders and big files:** listing is Rust's `std::fs` (All files access lets the app read storage directly, as 0.20.4 does), sorted by the engine; copies and moves stream in 1 MB pieces with progress, never holding a file whole. A move on the same drive is a rename.
- **The bin:** 0.20.4 moves a deleted file into `Android/data/org.plentysoftware.files/files/bin/<id>/` on the same drive and lists it in the shared bin as kind `file` with `{from, held, dir}`. The rewrite does exactly the same, through Plenty Core's bin (its takeover already reads the Kotlin bin with every kind), so old entries come back to where they were.
- **Cloud passwords:** 0.20.4 seals them with the Keystore key `plenty_files_secrets` in the preferences file of the same name (`secret_<id>`, 12-byte IV then AES-GCM). Plenty Core's `secret::Sealed` opens exactly that format, so the rewrite reads and writes them where they are: nothing to move, nothing to type again.
- **The safe folder:** `files/Safe folder/` stays exactly where it is; the rewrite only lists it, behind `biometric::unlock`, locking again after 2 minutes away.
- **Viewers:** PDF pages through Android's own `PdfRenderer` (answer 48, Plenty Core's `pdf`); Word, Excel, PowerPoint, OpenDocument and EPUB reading views from our own reading of their XML (`zip` + `quick-xml`), Markdown with Plenty Core's `markdown`, CSV with `csv`; pictures with Plenty Core's `picture`; songs and videos through Android's own player (answer 48); archives with `zip`, `sevenz-rust2`, `tar`, `flate2`, `lzma-rs`, `ruzstd`.
- **PDF editing** (draw, highlight, text, sign, fill in, pages, password, make smaller): PDFium through `pdfium-render` (answer 48 said yes to the C libraries). It's the biggest single piece; it comes after reading works (part A builds reading and page work with `lopdf`; marking up follows).
- **Nearby (LocalSend):** our own, on Plenty Core's network pieces: the protocol's JSON messages in the engine (tested), the HTTPS server and multicast in the logic.
- **Clouds:** WebDAV (Nextcloud, OpenCloud, ownCloud, Seafile) is our own PROPFIND/PUT/MOVE/DELETE on Plenty Core's http; SFTP with `russh-sftp`; FTP/FTPS with `suppaftp`; S3 with our own SigV4. **SMB is held** (family answer 81): one SMB client in Plenty Core for Files and Music, suggested `smb2` when either app's part B reaches it; until then an SMB place shows "Network shares come back in the next update" and its saved details stay.

## The takeover (byte for byte)

Read once from 0.20.4's own folder (same app ID), never changed:

- `shared_prefs/Prefs.xml`: every setting in handover §6 with today's keys, favourites (`favorites`), sort (`sort_order`, `sort_folder_<path>`), view (`view_type`, `view_type_folder_<path>`), column counts, the Opener's switch, the Plenty shared settings (Make it yours, App lock, Accessibility) through Plenty Core's takeover.
- `shared_prefs/plenty_files_clouds.xml` (`accounts`, up to 200), `plenty_files_sync.xml` (`removed` up to 500, `rev`, `dirty`), `plenty_files_parcels.xml`, `plenty_files_books.xml`, `plenty_files_host_keys.xml`.
- `plenty_files_secrets.xml`: left where it is and used as it is (above).
- `files/plenty_recycle_bin.json` (Plenty Core's bin takeover), `files/signatures/`, `files/Safe folder/`: left where they are.
- Not taken: `plenty_files_words.db` (search inside documents is built again in the background), `files/tess/` (the text reader is now Plenty Core's `ocrs`).

## For Plenty Core (`files-core`)

Only what `main` (0.20.0) lacks; everything else is already there (accent text at 4.5:1, the action tab pill for a viewer's main action, first open with Join, top-bar chips for the path chips, the scanner and text reading, parcels, streaming to Plenty Connect, the bin takeover, `secret::Sealed`, PDF pages, printing, shortcuts, biometric unlock).

1. The shell's `storage` (`PlentyStorage`, Java, no logic): All files access (allowed? and Android's page to allow it), the storage places mounted now (this phone, SD cards, USB drives, with size and free space), telling Android's media index a file changed or went, opening Android's storage settings (Eject safely), its default-apps page, its "Clear temporary app files" dialog, installing an APK, and opening any file on the phone in another app.
2. Nothing in `plenty-ui` beyond that: a viewer's action bar is `BottomBar` with the main action as an `action` tab (accent pill), and path chips are `TopBar`'s chips.

## Crates (to credit in About and the README)

`serde_json`, `sha2`, `base64`, `jiff`, `unicode-normalization` (MIT/Apache, names compared as 0.20.4 does), `zip` and `flate2` (MIT/Apache), `quick-xml` (MIT), `csv` (MIT/Unlicense), Plenty Core's own. With the viewers and clouds: `sevenz-rust2` (Apache-2.0), `tar`, `lzma-rs`, `ruzstd` (MIT/Apache), `lopdf` (MIT), `russh` and `russh-sftp` (Apache-2.0), `suppaftp` (Apache-2.0 or MIT), `pdfium-render` (MIT/Apache, on PDFium: BSD-3/Apache-2.0, **wraps C++**).

## Decisions made for Declan (review later)

- **Recents are back** (answer 69: "keep Recents, make it reachable"), though the handover said leave them out: a **Recent files** chip beside Favourites, Safe folder and Bin, listing the newest files on the phone.
- **Deleting goes straight to the bin with Undo** (answer 36), not the handover's "Move 2 items to the bin?" question. Files on a drive with no bin, and files in a cloud or share (another company's or person's storage), still ask, as answer 36 says.
- **Hide from screenshots starts on** (answer 23 and the playbook).
- **The clouds file says `"app":"plenty-files"`**, as 0.20.4 writes it (the handover said `"files"`); the code is what today's files contain.
- **"device" in pairing and Transfer** (answer 34); "Phones nearby see this phone as…" stays, as the handover says.

## Held (suggested answers, the suggestion built)

- **SMB shares** (answer 81): suggestion above.
- **PDF marking up** (Draw, Highlight, Text, Sign, Fill in, password, Make it smaller): suggestion, PDFium in part A's second pass or part B, after reading, find, select text and page work are checked on the Pixel.

## How long

Part A: one long session (engine, Core piece, logic, screens, workflows), likely with a second pass for the viewers and clouds. Part B: one to two sessions on the Pixel. The release follows when every check is green.

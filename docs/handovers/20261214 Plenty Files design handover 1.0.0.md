20261214 · Plenty Files design handover · 1.0.0

# Plenty Files: design handover for the Rust rewrite

**For:** Claude Code, building Plenty Files again in Rust on Plenty Core. **From:** the Plenty Files design chat, 14 December 2026. It read the repo (`main` at 0.20.4, shared code `plenty-apps` 3c7eaa8, and the screenshots on `ci-results`: `screens/` and `walkthrough/`), the Standard 2.4.0, the app layout sheet 1.0.0, the new-app starter 2.4.0, the Plenty Calculator design handover 1.0.0, "Plenty Core look changes" 1.2.0 and the app's card. **Replaces:** `20261212 Plenty Files rewrite handover 1.1.0.md`. Move that one to `9-Old/`.

Plenty Files is turn 8 of 14 in the move to Rust (leaving Fossify; sealed parcels; big files). Calculator set the pattern. Where this handover and `plenty-ui` disagree, fix `plenty-ui` first (Standard §17 rule 9), not the app.

## Contents

1. Read this first
2. Decisions Declan made (14 December 2026)
3. The app: what stays the same
4. Today's app against the Standard: every difference and its fix
5. The screens
6. Settings
7. Notifications, shortcuts and what other apps can ask for
8. Data: what's kept, the takeover, import and export
9. Inventory: the definition of done
10. Crates and the shell
11. For Plenty Core and the Plenty Connect chat
12. Order of work
13. Checks
14. Still open
15. Pictures and where the files go

---

## 1. Read this first

- **Rules that never bend:**
  - No Claude credit anywhere: no `Co-Authored-By`, no `Claude-Session`, nothing in commits, PRs, notes, files or comments.
  - Commits as `Declan Plenty <support@plentysoftware.org>`.
  - Hold new ideas and bugs in `docs/STATUS.md` under Held until Declan says "go".
  - Plain Australian English, "people" never "users".
  - Every document for Declan is named `YYYYMMDD Title X.Y.Z`, with the same as its first line.
  - Exact copy-paste commands with real values.
- **Outline first.** Before writing code, give Declan the rewrite outline (Standard §17 rule 7): what you'll build, in what order, the crates (§10), how long. Wait for his go. This handover is what the outline is built from.
- **Our own code.** Today's Kotlin is a guide to what the app does. Don't copy it, Fossify's, or any other project's code. Published Rust crates are fine when they fit (§10).
- **Android first.** No iPhone work, designs or documents.
- **Click-testing** is Declan's, on his Pixel 9a. Run every code check yourself, fully.
- **Pictures:** the mock-ups go in `4-Apps/Files/Designs/` (list in §15), drawn in the true black theme. Where a screen has no picture, today's screenshot is the design, with the fixes in §4. Today's screenshots are on `ci-results`, in `screens/shots/` (phone, 208 screens) and `walkthrough/shots/` (viewers, PDF tools, scanner, defaults). The CI folder is `screens/`, not `screens-phone/` as the old handover said.

## 2. Decisions Declan made (14 December 2026)

| Decision | Why |
|---|---|
| **Every feature of today's app is in the rewrite.** Nothing is dropped. | Declan: "have all features in the rewrite". §9 is the full list. |
| **Three small new things go into the rewrite release itself:** a "File arrived" notification (§7), the "+ Add" link beside Storage and clouds is dropped (the "Add a cloud or share" row stays), and the Settings page "Clean-up" becomes "Clean" | Declan's call, the same kind of exception Calculator got to Standard §19.6. Build and check everything today's app does first (§12), then these. The release note says so. |
| **No Backups row** | Declan: Plenty Files keeps people's files in their own folders, and its setup already travels by Your data, Transfer between devices and Plenty Connect. Settings skips Backups (§6.1). |
| **The Safe folder settings row moves into the app's own section** ("Files"), after Sharing | Today it sits next to Privacy and security on the main page, which breaks the fixed order (Standard §8). |
| **On a viewer's bottom bar, the one main action is an accent-filled pill** (Save on a PDF once something's changed, Save on Save scan, Take it all out on an archive) | Today it has the same pale pill as a chosen tab, so it reads as a tab. |
| **Approved earlier and still standing** | Files never go to the server except as sealed parcels someone chose to send. Cloud passwords never leave the phone. Plain http, FTP and SMB only on your own network, checked every time. Clean never deletes what people want, and everything goes to the bin for 30 days. Auto capture off by default with a clear indicator. Offer to be the default file app. No photo auto-backup. |

## 3. The app: what stays the same

- **Name:** Plenty Files · home screen "Files"
- **App ID:** `org.plentysoftware.files` (debug `.debug`), the same release key (alias `plenty-maps`), so it updates in place. Old app ID `family.plenty.files` is still recognised in sync records (`FilesSync.OLD_APP_IDS`). Keep that.
- **Colours:** app #8A5A14 · accent #1E6B47. **Icon:** `Designs/Plenty Files.svg`, unchanged (a cream folder with white and green pages on the app colour). Keep the themed one-colour icon.
- **Version:** next after 0.20.4. Use **0.21.0 (beta)** unless Declan says otherwise. `VERSION_CODE` must go up.
- **Bottom bar:** Clean / Browse / Scan / Share. It opens on Browse.
- **Plenty Connect:** settings and saved clouds (never passwords, never files), as one private `settings` record. Sealed file parcels between people (up to 2 GB each to start, 7 days, server admin sets the cap).
- **Internet:** only the clouds and shares the person adds, their Plenty Connect server, phones nearby (LocalSend protocol, same Wi-Fi), and the one-time download of the text-reading data (§10). Nothing else.

## 4. Today's app against the Standard: every difference and its fix

| # | Where | Today | The rewrite |
|---|---|---|---|
| 1 | Browse title | "Files" | **"Browse"**, the tab's name (Standard §5.1). Clean, Scan and Share already say their tab's name. |
| 2 | First open | Four pages: Welcome; "Your privacy, in plain words" with five cards and "I agree, carry on"; Bring in a backup?; Join your household server? | **One screen** (§5.9): icon, "Plenty Files", a 2 to 3 line promise, **Start fresh** (main), **Bring in a backup**, **Join Plenty Connect**, "Read the privacy policy". If this phone has already joined through another Plenty app, Plenty Core's **"Use Plenty Connect?"** shows instead of Join. All files access is asked for on Browse, when it's needed (§5.1), not on first open. |
| 3 | Category screens (Downloads, Images, Videos, Audio, Documents, Apps) | Fossify's own bar: plain title, a search icon, a sort icon that looks like a filter, ⋮ with "Change view type" and "Temporarily show hidden"; empty: "No items found." in italics | The **same frame as a folder** (§5.2): search bar in the top bar ("Search Images"), sort, view, ⋮. Empty: one line ("No pictures on this phone yet.") with no button, because there's nothing to add here. |
| 4 | A folder's ⋮ | Add to favourites · Show hidden files · Set as home folder · **Settings** | Settings comes out (sub-screens have no cog; Settings opens from the main screens' cog). The rest stays (§5.2). |
| 5 | Folder search bar | Says "Search in Download" even when the folder is This phone's top | Names the folder you're in: "Search This phone", "Search in Download". |
| 6 | Paths | "Internal › Download"; Settings values "Internal", "Internal/Download/Plenty Files" | **"This phone › Download"** everywhere. Settings values: "This phone › Download › Plenty Files". SD cards are "SD card", USB drives "USB drive". |
| 7 | Sort | Fossify's dialog: Name, Size, Last modified, Extension; Ascending, Descending; "Sort numeric parts by actual value"; "Use for this folder only" | The shared Plenty dialog (§5.4): **By** Name · Size · Last changed · Type; **Order** "A to Z, smallest or oldest first" · "Z to A, biggest or newest first"; ticks "Numbers in names in order (2 before 10)" and "Only for this folder"; Cancel · **Sort**. The same choices and stored values as today. |
| 8 | View | A dialog with no title: Grid, List, "Use for this folder only" | Title **"View"**: List · Grid; "Only for this folder"; Cancel · **Use**. Column count stays under ⋮ in grid view. |
| 9 | Clean | Seven filled Review buttons | **Review** is an outlined accent button on each row, so the screen has no competing filled buttons (Standard §5.1, one main action). "See storage map" is outlined too. |
| 10 | Clean's empty state | "Nothing to clean right now. Nice and tidy." | "Nothing to clean right now." (no jokes, Standard §5.3). |
| 11 | Selecting (long-press) | Fossify words in the bar and ⋮: Compress, Decompress, Properties, "Copy path to clipboard", Set as, Unhide | §5.3's words: **Zip**, **Unzip**, **File info**, **Copy where it is**, **Use as** (ringtone or wallpaper), **Stop hiding**. The title says "2 selected". |
| 12 | Leftover Fossify words | "Please select an audio file" · "This operation works only on rooted devices" · "File Editor" · "Storage analysis" · "Compression successful" / "Decompression successful" / "Compressing failed" · "Require pressing Back twice to leave the app" · "Press back again to exit" · "e.g. media" · "Invert colours" | "Pick a sound file" · "That needs a rooted phone" · "Text editor" · "Storage map" · "Zipped" / "Unzipped" / "Couldn't zip it" · (the setting is "Press back twice to leave") · "Press back again to leave" · "like media" · "Swap light and dark". |
| 13 | Other words | "The server's key has CHANGED since last time"; "Change it in Settings, Sharing" | "The server's key has changed since last time"; "Change it in Settings › Sharing" (the › everywhere). |
| 14 | Viewers' bottom bars (PDF, documents, pictures, media, archives, Save scan) | Action bars in the app colour (Declan's earlier decision, kept). The main action has the pale tab pill. | Kept as action bars. **The one main action gets the accent-filled pill** (§2). Others are plain icon and label. |
| 15 | Settings main page | A big "⚙ Settings" title on the plain background; no header card; Safe folder beside Privacy and security; "Files and clouds" label | Top bar titled "Settings" with the search bar in it, then the centred header card, then rows in the fixed order (§6.1). Label **"Files"** (the app's name, as Calculator does). Safe folder in that section. |
| 16 | Settings sub-pages | Top bar has only a back arrow; header card, then the search bar under it | The top bar holds the page's name and the search bar; the header card comes under it (layout sheet page 5). |
| 17 | Recycle bin page | Its own style (title in the bar, a bin icon to empty) | Plenty Core's `RecycleBin`: header card, **Bring it back** on each item, **Empty bin** in red at the bottom behind a dialog. |
| 18 | Make it yours | "Light or dark", "True black in dark mode", "Theme colour", "Use the Plenty Apps colours", Style, Corners, Spacing, Names under the tabs | Plenty Core's page (look changes 1.2.0): **Theme** (Light / Dark / True black), **App colour**, **Accent**, **Same colours in every Plenty app**; Style, Corners and Spacing kept; **Names under the tabs** kept (Files has a bottom bar). No Widgets section (Files has no widgets). On takeover keep what the person had chosen. |
| 19 | Sync words | "Sync with your other phone", "Move to a new phone", "Bring in" | Plenty Core's: **"Sync with another device"**, **"Transfer between devices"**, **"Take a copy"** / **"Bring in a copy"**. |
| 20 | About | Privacy is the third row; credits list Fossify and the Kotlin libraries | Version (tap to copy) · Made by Plenty Software · GPL-3.0 · Source code · What's new · Credits · **Privacy last**. Credits: the LocalSend protocol, plus each crate (§10). No Fossify: none of its code is in the rewrite. |
| 21 | Accent as text on true black | #1E6B47 values and icons are about 3:1 on cards (they fail 4.5:1 for text) | Filled buttons keep #1E6B47 with white text (6.5:1). Values, icons, links and outlined buttons on dark use a lighter tint of the accent (#5CC08C here, 7.7:1). That's for `plenty-ui` to do for every app (§11). |
| 22 | Notifications page | Only Android's row, though the app shows copy and move progress | The page lists Files' own kinds (§7) with a switch each, then Android's row last. |
| 23 | Recents | `RecentsFragment` and "Show recents" are in the code but not on any screen | Not a feature people can reach today. Leave it out, and say so in the outline. If Declan wants recent files, it's a new feature for after the rewrite. |

## 5. The screens

**The frame every screen shares:** the top bar in the app colour, edge to edge, curved bottom corners, behind the status bar. Rounded cards on the plain background. The bottom bar on the four main screens and on folders inside Browse. No light/dark toggle anywhere. Everything comes from `plenty-ui`. Nothing is typed into the app.

### 5.1 Browse (`Designs/20261214 Plenty Files Browse.png`)

- **Top bar:** "Browse" · cog. Search bar **"Search this phone"**: file names, plus **Found inside documents (n)** when Search inside documents is on.
- **Categories** (label), a 3-column grid of cards, each with a coloured icon, the name and its size: Downloads · Images · Videos · Audio · Documents · Apps. Tapping one opens that category (§5.2 frame). Zip files and Other are categories in the code too (`f_cat_archives`, `f_cat_other`): keep them where they show today.
- **Collections:** Favourites · Safe folder · Bin, three chips.
- **Storage and clouds** (label, no "+ Add" now): one card each, scrolling sideways: **This phone** (a used bar, "41.2 GB free"), each **SD card** and **USB drive** ("Eject safely": Android's storage settings open, with "Android lets you eject a card or drive from its storage settings. Opening them now."), each saved cloud or share, and **A folder from another app** (Google Drive, OneDrive, Dropbox through their apps). Hold a place: **Remove from Plenty Files** with "Nothing is deleted: the files stay where they are."
- **Add a cloud or share** row (§5.7).
- **+** (accent): **New** (folder or file) in the home folder, as today.
- **All files access:** until Android's "All files access" is allowed, Browse shows today's "See all your files" card in place of the content, with **Allow access** (main) and **Not now**. It's never asked on first open.

### 5.2 A folder, and the category screens (`…A folder.png`)

- **Top bar:** back · the folder's name, with where it is under it ("This phone", "SD card", the cloud's name) · Sort · View · ⋮. Search bar "Search in Download". The View icon is the app's own top-bar icon (the Standard change Calculator asked for, §11).
- **Path chips** under the bar: "This phone › Download", each a chip you can tap to go back to it. The one you're in is filled.
- **The list,** one card: folders first, then files. Each row: an icon in a coloured square by kind, the name, then size and date (folders: "4 items · 11 December"). Grid view shows thumbnails and names (the toggle filename setting stays).
- **⋮:** Add to favourites (or Remove from favourites) · Show hidden files (or Hide hidden files) · Set as home folder · Go to home folder · Go to a favourite · Column count (grid only).
- **+** (accent): **New**: folder or file (today's dialog, shared Plenty dialog).
- Pull down to refresh. Back goes up a folder; at the home folder it goes back to Browse.
- **Clouds and shares** (`RemoteActivity` today) use this same frame: upload ("Upload from this phone"), new folder, save to this phone, rename, delete ("Delete %1$s from %2$s? It doesn't go in this phone's bin."), with "Loading…" and "This folder is empty."

### 5.3 Selecting (`…Selecting.png`)

- Long-press selects. The top bar becomes: × · "2 selected" · **Share** · **Move to bin** · ⋮.
- **⋮:** Copy to · Move to · Rename · Zip (Unzip on a zip) · Move to safe folder · Open with · Open as · File info · Copy where it is · Add a home-screen shortcut · Hide (Stop hiding) · Use as · Select all. Only what applies to the selection shows (Rename for one item, Add a home-screen shortcut for one folder).
- **Move to bin:** "Move 2 items to the bin? You can put them back for 30 days." · Move to bin / Cancel. Then "Moved to the bin · Undo". On a drive with no bin: "Can't go in the bin" · "Some of these are on a drive Plenty Files can't keep a bin on. Delete them for good instead? This can't be undone." · **Delete for good** (red text) / Cancel.
- **Opening for another app** (GET_CONTENT, PICK, CREATE_DOCUMENT, ringtone picker): the bar shows "Choose" and a tick, as today (`cab_confirm_selection`). The safe folder stays shut while another app is choosing.

### 5.4 Sort and View (`…Sort dialog.png`)

As §4 #7 and #8. Remembered per folder when "Only for this folder" is ticked, otherwise for every folder. The stored keys and values don't change.

### 5.5 Clean (`…Clean.png`)

- **Top bar:** "Clean" · cog.
- **Storage card:** a ring with the percent used; "21.8 GB of 64 GB used"; "You can free up about 3.2 GB without losing anything."; **See storage map** (outlined).
- **Rows** (one card), each an icon, a title, one line, and **Review** (outlined): Junk files · Duplicate files · Large files · Old screenshots · Old downloads · Installed app files · App caches. Today's words, with the sizes and counts filled in. A row with nothing to clean hides. While looking: "Looking through your files…".
- **App caches** opens Android's own "Clear temporary app files" dialog.
- Note under the card: "Nothing is deleted until you've checked the list. Anything removed goes to the bin for 30 days."
- **Review** (`CleanReviewActivity` today): a sub-screen titled with the row's name; "n chosen · size" in the bar; **Choose all** / **Choose none** under ⋮; files in cards with tick boxes (duplicates grouped, "3 copies", one copy of each never ticked; "Leave at least one copy of each file unticked, so it isn't lost."); **Move to bin** as the full-width accent button at the foot. Then "Moved 14 files to the bin (620 MB)."
- **Storage map** (`StorageMapActivity`): a sub-screen with the ring by kind (Images, Videos, Audio, Documents, Downloads, Archives, Apps, Others, System (Android), Free) and **Free up space**, which goes to Clean.

### 5.6 Scan (`…Scan.png`), the scanner and Save scan

- **Scan tab:** "Scan" · cog. A card: scan icon, "Scan a document", today's line, **Start scanning** (main), **From your photos** (outlined). **Recent scans** (label) and cards: name, pages, PDF or picture, folder. Empty: "Your scans will show up here."
- **The scanner** (full screen, camera): × · "Scan" · flash (auto, on, off) · the **Auto · Off / Auto · On** chip (off by default, clearly shown). Kind chips at the foot: **Document · Receipt · ID card · Book**. The round shutter button; the photos button. Lines over the page: "Looking for the page…", "Page found · tap the button to take it", "Page found · hold still and it takes itself", "Taken · move to the next page". Auto takes each page once. Without the camera: "The scanner needs the camera. You can still scan from your photos." Camera failure: "The camera couldn't start."
- **Save scan:** back · "Save scan" with "2 pages". The page picture with "Page 1 of 2"; **Crop · Rotate · Select text · Remove** (red); All pages with **Add page**; **Look** chips Auto · Colour · Grey · B&W; Name ("Scan 9 Dec 2026 13.10"); Save as chips PDF · Picture (JPG) · Picture (PNG); **Make the text selectable**; **Save scans to**. Bottom action bar: Share · **Save** (accent pill). Corners: "Drag each corner onto the corner of the page.", **Whole photo** / **Done**. Leaving unsaved: "Throw away this scan?" · Throw away (red) / Keep editing.
- Pages are found, straightened and cleaned up (colour, grey or black and white), even crinkled receipts. Receipts and cards keep their own shape; documents use the Page size setting.

### 5.7 Add a cloud or share, and the sign-in form

- **Add a cloud or share** (sub-screen): header "Browse it like a folder on this phone. Your files stay where they are."; search bar "Search services"; groups with each service's logo:
  - **Self-hosted:** Nextcloud · OpenCloud · ownCloud · Seafile
  - **Online clouds:** Google Drive · OneDrive · Dropbox (each "through its app": pick its folder) · Proton Drive (the "doesn't have an open way for other apps to sign in yet" note)
  - **Home network and servers:** SMB share · SFTP · FTP · WebDAV · S3 storage
  - **Something else:** Your own service · rclone import
- **The form** (`AccountFormActivity`): Name · Server address · Username · Password (or App password, with its ⓘ) · Share name · Start in folder · Port · Bucket · Region · Access key · Secret key · Use FTPS (encrypted), only the ones the service needs. **Check and save** as the full-width accent button. "Checking…"; "Couldn't connect: …" in words; plain http refused unless it's on your own network (today's words). A new or changed server key: today's words, with **Trust it**.
- Note: "Sign-ins are encrypted on this phone. With Plenty Connect, your saved clouds (not their passwords) go to your server too."

### 5.8 Share (`…Share.png`), Receive and Send through Plenty Connect

- **Share tab:** "Share" · cog. **Send** (accent, main) and **Receive** (outlined) side by side. **Nearby on your Wi-Fi:** phones and computers with Plenty Files or LocalSend open (empty: today's line). **Other ways to send:** QR code · Bluetooth · Other apps · **Send through Plenty Connect**. Foot note: 'Phones nearby see this phone as "Pixel 9a". Change it in Settings › Sharing.'
- **Receive:** back · "Receive". "Ready to receive", today's line with the phone's name, and the QR code: "Or scan this with Plenty Files on the other phone". Receiving asks every time: "Kitchen tablet wants to send you" · the files · **Accept** / Decline. "Received …" · "Saved in …" · Open the folder.
- **Send:** pick files, then who. "Sending to …", "Sent to …", "… said no.", "… is busy with another transfer.", "Couldn't send: …". No Wi-Fi: "Connect to Wi-Fi to send and receive nearby."
- **Send through Plenty Connect** (`ServerSendActivity`): today's screen and words (`ps_*`): people on your server who have Plenty Files; "Sealing 1 of 3… 40%", "Sending…"; **Waiting for you** with each parcel ("From Sam · 2 files"), **Save to this phone** (main) / Turn it down; the "join first" and "needs an update" states. Parcels stream a piece at a time and are checked before saving.

### 5.9 First open (`…First open.png`)

- The icon, "Plenty Files", and: "Your files stay on this phone and in the clouds you add. Nothing goes anywhere you didn't send it, and there are no ads or tracking."
- **Start fresh** (main, accent) · **Bring in a backup** (outlined) · **Join Plenty Connect** (outlined, with the Plenty Connect icon) · "Read the privacy policy" (opens `https://apps.plentysoftware.org/privacy/` in the browser and stays on the screen).
- Plenty Core's `first_open::one_screen`, with the Join button added (Calculator has none). Then Browse.

### 5.10 Viewers and editors (today's screenshots are the design, with §4 #14)

Every viewer has back · the file's name, with its kind under it ("Word document · read only") · and the action bar at the foot.

- **PDF** (`Designs/…A PDF with a change made.png` shows the Save pill): pages to scroll and zoom, "1 / 2". Bar: **Share · Tools · More**, then **Save** (accent pill) once something's changed, and Undo in the top bar. Every change can be undone.
  - **Tools:** Mark it up (Draw · Highlight · Text · Sign · Fill in) · Text (Select text · Find) · Pages (Pages · Turn this page · Add another PDF · Split).
  - **More:** Save as a copy · Make it smaller · Password (add or take off) · Save pages as pictures · Print · Open in another app · File info.
  - Draw: colours, Thin · Medium · Thick. Sign: "Sign with your finger", "Keep it for next time (only on this phone)", Forget this signature. Fill in: the form's boxes, "Lock the answers in". Pages: drag to reorder, pick to turn or remove. Saving over the original puts the old version in the bin ("The old version goes to the bin for 30 days"). Locked PDFs ask for the password.
- **Documents** (Word, Excel, PowerPoint, OpenDocument, RTF, CSV, Markdown, plain text, HTML): a reading view with today's note ("A reading view: the words, tables and pictures are all here…"). Bar: Share · Find · Sheets or Slides (when there are more than one) · More. Find shows "1 / 2", Previous, Next, Close find.
- **E-books (EPUB):** chapters, Contents ("Showing now"), Back · Next · More. The chapter you were up to is remembered (`plenty_files_books`).
- **Text and Markdown editor** (`ReadTextActivity`): edit, Search, Save, Save as, Print, Open with. Leaving unsaved asks once.
- **Pictures, songs and videos:** Share · File info · Open with. Media has play, back 10 and forward 10 seconds, the time, and its settings (speed).
- **Archives** (zip, 7z, RAR, tar, tar.gz and the rest): the list inside, with folders; **Take it all out** (accent pill) · File info. Locked archives ask for the password. Unsafe paths and links are left out ("n things were left out to keep your phone safe…"). Not enough space: today's words.
- **Apps (APKs):** what it is, version, "On this phone now" or "Not installed", what it needs and asks for, then **Install**.
- **Calendar invites, contact cards and passes** go straight to Plenty Calendar, Contacts and Wallet when they're on the phone. Otherwise Android's chooser.
- **File info:** Type · Inside · Size · Where it is · Last changed · Checksum (SHA-256, "Tap to work it out").
- **Make Plenty Files your default** (`DefaultsActivity`, walkthrough 056): today's page and words, each kind with "Opens in Plenty Files", "Android asks each time" or "Opens in …", and **Set** with today's two-step help.

### 5.11 Safe folder

- Files only Plenty Files can see, in its own storage, behind fingerprint, face or screen lock. It asks every time, however it's opened (Browse, a favourite, a shortcut, another app). It locks again after 2 minutes away. It stays shut while another app is choosing a file. Without a screen lock: today's "needs a screen lock" words. "Move to safe folder" from Selecting: "Moved 3 to the safe folder".

## 6. Settings

### 6.1 The main page (`Designs/20261214 Plenty Files Settings main page.png`)

Built by `plenty-ui`'s shared main page, in the fixed order. Top bar: back arrow, "Settings", search bar "Search settings". Then the header card: icon, **Files**, "How Plenty Files looks and works, your clouds, the scanner and your data". No words under rows. Accent icons. › on rows that open a page.

1. **Plenty Connect · Other ways to sync**
2. **Your data · Recycle bin** (no Backups, §2)
3. **Files** (label): **Accounts and clouds · Browsing · Clean · Scanner · Sharing · Safe folder**
4. **Notifications**
5. **Permissions**
6. **Look and feel** (label): **Make it yours · Accessibility · Language and region · Format**
7. **Privacy and security**
8. **Advanced**: shown only on a rooted phone (Root access)
9. **Help and About** (label): **Help · Send feedback · About**

### 6.2 Accounts and clouds

Header: "Accounts and clouds" · "Your clouds and network shares. Sign-ins are encrypted on this phone." Each saved cloud is a row (name, service as the value). Tapping one gives a choice: Open · Change details · **Remove from Plenty Files** (red; "Forgets the sign-in. Nothing in the cloud is touched."). Then **Add a cloud or share**. Note: today's `fs_accounts_note`.

### 6.3 Browsing (`…Settings Browsing.png`)

Header: "Browsing" · "What you see in folders and how files open".

| Section | Row | Values · default | Key | ⓘ |
|---|---|---|---|---|
| In folders | Show hidden files | switch · **off** | `show_hidden` (Config `SHOW_HIDDEN`) | Files and folders whose names start with a dot. Most are settings other apps keep. |
| | Home folder | a folder · **This phone** | `home_folder` (phoneOnly) | Where This phone opens. |
| | Press back twice to leave | switch · **on** | `press_back_twice` | — |
| | Search inside documents | switch · **on** | `plenty_files_search_inside` | Today's `ix_setting_info`. |
| Opening files | Open documents in Plenty Files | switch · **on** | `Opener.PREF` | Today's `fs_open_as_info`. |
| | Make Plenty Files your default | opens §5.10's page | — | Open PDFs, documents, pictures and more in Plenty Files. |

Use the exact key strings in `helpers/Constants.kt` for the Config keys above.

### 6.4 Clean

Header: "Clean" · "What Clean looks for."

| Row | Values · default | Key |
|---|---|---|
| Large file size | 50 MB, 100 MB, 250 MB, 500 MB, 1 GB · **100 MB** | `plenty_files_large_mb` |
| Old screenshots after | 7, 30, 90, 365 days · **30 days** | `plenty_files_screens_days` |
| Old downloads after | 30, 90, 180, 365 days · **90 days** | `plenty_files_downloads_days` |

Note: today's `fs_clean_promise`. Clean's row lines (§5.5) use these numbers, not the fixed "100 MB", "30 days", "90 days" in today's words.

### 6.5 Scanner

Header: "Scanner" · "How scans are saved."

| Section | Row | Values · default | Key |
|---|---|---|---|
| Taking pictures | Take the picture by itself | switch · **off** | `plenty_files_scan_auto` |
| | Look | Auto / Colour / Grey / B&W · **Auto** | `plenty_files_scan_look` (AUTO, COLOUR, GREY, BLACK_WHITE) |
| Saving | Save as | PDF / Picture (JPG) / Picture (PNG) · **PDF** | `plenty_files_scan_format` (pdf, jpg, png) |
| | Make the text selectable | switch · **on** | `plenty_files_scan_text` |
| | Page size | A4 / US Letter / Same as the paper · **A4** | `plenty_files_scan_page` (a4, letter, fit) |
| | Save scans to | a folder · **This phone › Documents › Scans** | `plenty_files_scan_folder` (phoneOnly) |

### 6.6 Sharing

Header: "Sharing" · "Sending to phones nearby."

| Row | Values · default | Key |
|---|---|---|
| This phone's name | text · **the phone's model** | `plenty_files_share_name` (phoneOnly) |
| Visible to phones nearby | switch · **on** | `plenty_files_share_visible` |
| Work with LocalSend | switch · **on** | `plenty_files_share_localsend` |
| Save received files to | a folder · **This phone › Download › Plenty Files** | `plenty_files_share_folder` (phoneOnly) |

Note: today's `fs_sharing_note`.

### 6.7 Safe folder

Header: "Safe folder" · "Private files, behind your fingerprint or screen lock." Note (`fs_safe_note`), then **Open the safe folder**.

### 6.8 Advanced (rooted phones only)

**Root access**: switch · off · `enable_root_access`. ⓘ "On a rooted phone, lets Plenty Files open system folders. Only turn this on if you know what it does." Turning it on asks for root first.

### 6.9 The shared pages, as they apply here

- **Plenty Connect:** Plenty Core's page. What syncs: "Settings and saved clouds". Today's note (`fs_connect_note`): files never go there, only the setup.
- **Other ways to sync:** **Sync with another device** and **Sync through a folder**, settings only (Plenty Core's settings source).
- **Your data:** Choose what to export · Choose what to import (tick boxes: **Saved clouds** · **Settings** · Plenty Connect details) · **Transfer between devices** · the app's own format (§8) · On this phone: What's stored · Reset all settings (red). Today's note (`fs_data_note`).
- **Recycle bin:** files moved to the bin (kind `file`), with Bring it back and Empty bin (§4 #17). Bring it back puts each file back where it was.
- **Notifications:** §7.
- **Permissions:** All files · Camera · Notifications, each with today's reason (`fs_why_*`), then Android's App permissions row. Storage on older Android.
- **Make it yours:** §4 #18. **Accessibility, Language and region, Format:** shared.
- **Privacy and security:** App lock · Hide from screenshots · Our promise (today's `fs_privacy` words). The Safe folder row is no longer here (§2).
- **Help:** the repo's `#help`. **Send feedback:** shared. **About:** §4 #20.

## 7. Notifications, shortcuts and what other apps can ask for

**Notifications** (Settings › Notifications, a switch each, then Android's notification settings last):

| Kind | Title and words | Actions | Default |
|---|---|---|---|
| **Copying and moving** (today) | "Copying 12 files" · progress · "3 of 12 · 1.2 GB left" | Cancel | on |
| **File arrived** (new, §2) | **A parcel:** "Sam sent you 2 files" · "Through Plenty Connect. It waits 7 days." **Nearby:** "Received 3 files from Kitchen tablet" · "Saved in Download › Plenty Files" | Parcel: **Save to this phone** · Open. Nearby: **Open the folder** | on |

- A parcel notification comes from the background sync seeing a parcel waiting (no server change: today's `ParcelClient` already lists what's waiting). One notification per sender, not per file. Tapping opens Waiting for you (§5.8). Nearby receiving already asks first, so its notification only shows once the files are saved and the app isn't on screen.
- Permission: asked the first time a parcel or a nearby send could arrive (joining Plenty Connect, or opening Receive), with a plain reason. Never on first open.

**Home-screen shortcuts:** "Add a home-screen shortcut" pins a folder (today's `cab_create_shortcut`, opening through the manifest's folder-shortcut entry). Pinned shortcuts must keep working after the update: keep their intent shape and ids exactly.

**What other apps can ask Plenty Files for** (keep every one, checked as today):
- Opening files: VIEW and EDIT for the kinds in §5.10.
- Choosing files and folders for another app: GET_CONTENT, PICK, CREATE_DOCUMENT, the ringtone picker.
- Receiving shares: SEND and SEND_MULTIPLE ("Send nearby", Save to a folder).
- SEARCH. APPLICATION_PREFERENCES through the exported `.activities.SettingsEntry` alias.
- The FileProvider stays minimal. Plenty Files' own files (the safe folder, the bin) are never handed to another app ("Plenty Files keeps its own files private, so it won't open that for another app.").

## 8. Data: what's kept, the takeover, import and export

**What today's app keeps.** The takeover reads these once, checks them, and moves them into Plenty Core's store. Files on the phone, SD cards and clouds are never touched.

| Where (today) | Holds | Kept? |
|---|---|---|
| `Prefs` (shared preferences, the registered settings file `App.settingsFile`) | every setting in §6 with today's keys and defaults; favourites (Config `favorites`); per-folder sort and view; column counts; Opener's switch | Yes. phoneOnly keys stay this phone's own: `home_folder`, `plenty_files_scan_folder`, `plenty_files_share_folder`, `plenty_files_share_name`, the column counts, `temporarily_show_hidden`, `plenty_files_search_inside_at` |
| `plenty_files_clouds` › `accounts` | saved clouds (JSON list, up to 200) | Yes |
| `plenty_files_secrets` + Android Keystore key `plenty_files_secrets` | the clouds' passwords and keys, sealed with this phone's Keystore key | Yes, **on this phone only**. Keep using the same Keystore alias, so the rewrite can unseal them. Never exported, moved or synced |
| `plenty_files_host_keys` | SFTP server fingerprints the person trusted | Yes (this phone's own) |
| `plenty_files_sync` | sync state: removed clouds (up to 500), last sync | Yes (Plenty Core's sync takes it over) |
| `plenty_files_parcels` | parcel state (seen, saved) | Yes |
| `plenty_files_books` | where you're up to in each e-book | Yes (this phone's own) |
| `filesDir/signatures/` | saved signatures | Yes (this phone's own; never exported) |
| `filesDir/Safe folder/` | the safe folder's files | **Yes, left exactly where it is.** It's the person's files: the takeover must never move, copy or lose them |
| `bin/` under each volume's app folder, plus the shared bin entries (kind `file`, `{from, held, dir}`) | files in the recycle bin | Yes: Plenty Core's bin takeover keeps the kind `file` so old entries can be put back |
| `plenty_files_words.db` | the search-inside list | No: built again in the background |
| `filesDir/tess/` | the downloaded text-reading data | No, if the new crate uses different data (§10). Fetched again when it's next needed |

- **Settings file:** the shared readable JSON, with today's rules: `plenty_files_scan_format` only pdf, jpg or png; `plenty_files_scan_page` only a4, letter or fit; `plenty_files_scan_look` only a known look. Keys that look like this phone's own (`FilesSync`'s pattern: root, path, uri, tree, folder, otg, sd_, volume, device, share_name, column and the rest) are never taken from a file or a sync.
- **The app's own export format stays readable both ways:** `plenty-files-clouds-YYYY-MM-DD-HHmm.json`, `{"app":"files","version":1,"clouds":[…]}`, cleaned exactly as for Plenty Connect (no passwords). Import refuses files over 2 MB and more than 200 clouds; "That isn't a Plenty Files file."; "No saved clouds yet"; "Your saved clouds were already on this phone."; then each imported cloud asks for its password ("Type the password for … again (passwords never sync between phones).").
- **Plenty Connect record:** one private `settings` record, `{"app":"files","values":{…},"clouds":[…],"removed":[…]}` as today (`FilesSync`). A cloud removed on one phone is removed on the others. Protocol v1 doesn't change (Standard §19).
- **Parcels:** the same sealing (`plenty-parcel-v1`), the same streaming (`downloadStream`, a piece at a time, checked before saving), no size cap in the app. A parcel sent from the Kotlin app opens in the Rust one, and the other way round (§13).
- **Big files:** anything over 8 MB is streamed, never held whole (copying, moving, clouds, parcels, nearby, zips).

## 9. Inventory: the definition of done

Copy this into `docs/REWRITE.md` and tick each one off against the new app.

**Screens:** Browse · category screens (Downloads, Images, Videos, Audio, Documents, Apps, Zip files, Other) · a folder (list and grid) · Selecting · Sort · View · New · Favourites (and Manage favourites) · Safe folder · Bin · a cloud or share · Add a cloud or share · the sign-in form · rclone import · Clean · Review · Storage map · Scan · the scanner · Save scan · Corners · Share · Receive · Send · Send through Plenty Connect (and Waiting for you) · PDF (Tools, More, Draw, Highlight, Text, Sign, Fill in, Pages, Split, Make it smaller, Password, Save pages as pictures, Find, Select text) · document viewer · e-book · text editor · picture · media player · archive · APK info · File info · Make Plenty Files your default · Save as (for other apps) · First open · Settings and every page in §6 · Recycle bin.

**Features (from the website listing, checked against the code):**
- [ ] **Browse:** Downloads, Images, Videos, Audio, Documents and Apps at a tap; Favourites, Safe folder and Bin; this phone, SD cards and USB drives (with eject) and your clouds on one page; hidden files; home folder; per-folder sort and view
- [ ] **Clouds and shares:** Nextcloud, OpenCloud, ownCloud, Seafile; WebDAV, SMB, SFTP, FTP/FTPS, S3; rclone import; folders from other apps (Google Drive, OneDrive, Dropbox); browse, open, upload, download, rename, delete; plain http only on your own network; server keys checked
- [ ] **Scan:** finds the page, straightens it, cleans it up (Auto, Colour, Grey, B&W); Document, Receipt, ID card, Book; tap or Auto (once per page); from photos; PDF or pictures to any folder or cloud; selectable, searchable text
- [ ] **PDFs:** read, find, select and copy text (scanned pages too), highlight, draw, type, sign (signatures kept on the phone), fill in forms; add PDFs together, split, reorder, turn, remove pages; make smaller; add or remove a password; pages as pictures; print; every change undoable; saving over the original puts the old version in the bin
- [ ] **Opens almost anything:** Word, Excel, PowerPoint, OpenDocument, RTF, CSV, EPUB, Markdown, text, HTML, pictures, songs, videos; look inside 7z, RAR, tar and other archives and take things out safely; calendar invites, contact cards and passes to Plenty Calendar, Contacts and Wallet; APKs show what they are and what they ask for; File info with SHA-256; Make Plenty Files your default
- [ ] **Search inside documents:** PDFs, Word, Excel, PowerPoint, text and e-books, from a list kept on the phone
- [ ] **Text and Markdown:** open and edit; zip in and out (with passwords), tucked away in the menu
- [ ] **Clean:** storage map; junk, duplicates, large files, old screenshots and downloads, installed APKs, app caches; nothing ticked you might want; everything to the bin for 30 days
- [ ] **Share:** nearby over Wi-Fi (works with LocalSend), QR code, Bluetooth, any app; receiving asks every time; send through Plenty Connect, sealed, up to 2 GB each, waiting 7 days
- [ ] **Safe folder:** fingerprint or screen lock every time, however it's opened; locks after 2 minutes away; shut while another app is choosing
- [ ] **Plenty Connect:** settings and saved clouds (never passwords) follow you; Sync with another device; Sync through a folder; files and this phone's own things never sent; a removed cloud is removed everywhere
- [ ] **Your data:** export and import saved clouds and settings; Transfer between devices
- [ ] Root access on rooted phones; press back twice to leave; home-screen folder shortcuts; every intent in §7
- [ ] **New (§2):** File arrived notification · no "+ Add" link · Settings page "Clean"

**Permissions:** All files access (MANAGE_EXTERNAL_STORAGE; read and write storage on older Android); install apps (REQUEST_INSTALL_PACKAGES); notifications; internet, network and Wi-Fi state, multicast (nearby); camera; biometrics. Nothing else.

**Notifications:** Copying and moving · File arrived (§7).

## 10. Crates and the shell

These are candidates. Test each on the Pixel 9a, run `cargo deny`, credit each in About and the README, and name them in the outline. Where a job is shared with other apps (the scanner and text reading with Warranty and Budget; QR codes with Plenty Connect's join; networking), use Plenty Core's piece, or add it to Plenty Core first (rule 9).

| Job | Crate | Licence | Notes |
|---|---|---|---|
| PDF showing, text, forms, annotations, signing, printing to pictures | `pdfium-render` (on Google's PDFium) | MIT or Apache-2.0 (PDFium: BSD-3 / Apache-2.0) | **Wraps C++**: the outline must say so. The most complete for rendering, text selection and forms. Test speed and APK size. |
| PDF page work (add together, split, reorder, turn, remove, password, make smaller) | `lopdf`, with PDFium where it falls short | MIT | Pure Rust. Check its encryption covers adding and removing a password (AES-128/256); if not, use PDFium for that. |
| Zip (with passwords) | `zip` (with `aes-crypto`) | MIT | Pure Rust. Zip in and out with AES. |
| 7z | `sevenz-rust2` | Apache-2.0 | Pure Rust. |
| RAR, tar and the rest | `compress-tools` (on libarchive) | MIT (libarchive: BSD-2) | **Wraps C.** Read only. Unsafe paths and links refused before anything is written (today's `ZipPaths` rules, as our own code). |
| tar, gzip, xz, zstd (pure Rust where it's enough) | `tar`, `flate2`, `lzma-rs`, `ruzstd` | MIT / Apache-2.0 | Prefer these over libarchive for the common kinds. |
| WebDAV (Nextcloud, OpenCloud, ownCloud, Seafile, WebDAV) | our own PROPFIND/PUT/MOVE/DELETE on Plenty Core's network piece (or `ureq` with `rustls`) | MIT or Apache-2.0 | Small and specific; redirects followed safely; `PlentyNet.safeToConnect` rules. |
| SMB | `smb` (pure Rust SMB2/3 client) | MIT | Test against TrueNAS and Windows. If it falls short, `pavao` (libsmbclient, GPL-3.0, **wraps C**). |
| SFTP | `russh` + `russh-sftp` | Apache-2.0 | Pure Rust. Host keys checked against `plenty_files_host_keys`. |
| FTP / FTPS | `suppaftp` (with `rustls`) | Apache-2.0 or MIT | Plain FTP only on your own network. |
| S3 | `rust-s3` (with `rustls`) | MIT | Or our own SigV4 if it's simpler. |
| rclone config | our own reading of the INI file | — | WebDAV, SMB, SFTP, FTP and S3 remotes; passwords are typed in, never taken from the file. |
| Word, PowerPoint, OpenDocument, EPUB reading views | our own, on `zip` + `quick-xml` | MIT | Like today's own `OfficeHtml`, `Epub` and `Xml` (as a guide, not copied). |
| Excel and OpenDocument sheets | `calamine` | MIT | Pure Rust. |
| Markdown | `pulldown-cmark` | MIT | Pure Rust. No raw HTML or scripts run (today's walkthrough checks `<script>` shows as text). |
| CSV | `csv` | MIT or Unlicense | |
| The scanner (finding the page, straightening, cleaning up) | `image` + `imageproc`, with our own page finding | MIT | Shared with Warranty and Budget: Plenty Core first. |
| Text reading (selectable scans, Select text on pictures) | the family's OCR crate (`ocrs`, pure Rust, or a Tesseract binding) | MIT / Apache-2.0 | The Standard names one OCR crate for Camera, Recipes and Budget: use that one. Today's is a one-time 20 MB download; keep the download if the new one needs data, with today's words. |
| QR codes | `qrcode` (make), `rqrr` (read) | MIT or Apache-2.0 | Probably already in Plenty Core for joining. |
| Nearby (the LocalSend protocol) | our own, on `rustls`, `rcgen` (self-signed certificate) and a small HTTPS server | MIT or Apache-2.0 | The protocol is open; credit it. Multicast discovery on the Wi-Fi only. |
| Parcels, sealing, sync, settings file, bin, Transfer between devices | Plenty Core (`plenty-sync`, `plenty-crypto`, `plenty-backup`, `plenty-ui`) | — | Never written in the app. |
| SHA-256 | `sha2` | MIT or Apache-2.0 | |
| APK info | our own reading of the APK's manifest (on `zip`) | — | Or Android's package manager through the shell (§14). |

**The shell (Kotlin, as small as possible), within Standard §17's list:** entry points (activities for every intent in §7, the share receiver, the FileProvider); Keystore (the secrets key and the safe folder's lock); notifications; the system pickers (a folder from another app, the share sheet, Bluetooth through the share sheet); the camera preview for the scanner; biometric unlock; opening Android's storage, default-app and notification settings; pinning shortcuts; installing an APK; printing; storage volumes and USB drives; MediaStore updates after a change; root (`su`) only when Root access is on. Anything not on that list waits for Declan's yes (§14).

## 11. For Plenty Core and the Plenty Connect chat

**Plenty Core first (Standard §17 rule 9), because other apps need them too:**
1. `plenty-ui` **accent on dark:** text, values, icons, links and outlined buttons on dark themes use a lighter tint of the accent when the accent fails 4.5:1 (§4 #21). Filled buttons keep the accent.
2. `plenty-ui` **action bar:** a bottom bar of actions for a thing's own screen (viewers), in the app colour, plain icons and labels, and one main action as an accent-filled pill. It's never mistaken for tabs (§2, §4 #14). Warranty and Wallet's viewers need it too.
3. `plenty-ui` **first open one screen with Join Plenty Connect** (Calculator's has no Join).
4. `plenty-ui` **path chips** under the top bar, and the **app's own top-bar icon** (View) between sort and ⋮.
5. The **document scanner** and **text reading** pieces, shared with Warranty and Budget.
6. **Bin takeover** keeps the kind `file`, and items are put back to their own folders on their own volume.

**For the Plenty Connect chat** (it owns the Standard, the layout sheet and the listings):
1. Standard §5.1 and the layout sheet: allow an **action bar** on a thing's own screen (viewers), with the main action as an accent pill. Today the Standard only describes a bottom bar of tabs.
2. Standard §5.1: allow an app's own top-bar icons (Files' View, Calculator's History) after sort and before ⋮ (Calculator's item 1 still stands).
3. Standard §19.6: note Declan's exception for Plenty Files (File arrived notification, no "+ Add", "Clean").
4. Standard §8: Backups is "every app that keeps people's things *inside the app*"; Plenty Files has none (Declan, 14 December 2026).
5. Standard §5.2 / §13: the accent-on-dark rule (Plenty Core item 1).
6. `plenty-fdroid` `tools/apps.py`: still says "Coming soon: Google Drive, OneDrive and Dropbox sign-in, Proton Drive, folder sync, encrypted cloud folders, a Wi-Fi file server…". Reword it or drop it (from the 12 December STATUS). Add the File arrived notification to the listing when 0.21.0 is released.
7. Nothing new for the server: parcels, the `settings` record and `hello.features` stay as they are.

## 12. Order of work

1. **Outline** to Declan (crates, the shell, order, time). Wait for go.
2. **Plenty Core gaps** in §11 first, each with tests, in a new Plenty Core release.
3. **Files on the phone:** listing, sorting, hidden files, categories, favourites, copy, move, rename, new, bin, streaming over 8 MB, SD cards and USB drives, the safe folder.
4. **Browse, a folder, Selecting, Sort, View** and every intent in §7.
5. **Clouds and shares:** each kind, the form, rclone import, server keys, the http rule.
6. **Viewers:** PDF (reading first, then Tools and More), documents, e-books, the text editor, pictures and media, archives, APKs, File info, Make Plenty Files your default.
7. **Scan:** the scanner, Save scan, text reading, search inside documents.
8. **Clean:** the scans, Review, Storage map.
9. **Share:** nearby (LocalSend protocol), Receive, QR, Bluetooth and other apps, Send through Plenty Connect.
10. **Settings,** every page in §6.
11. **Data:** the takeover (§8), export and import both ways, Transfer between devices, Plenty Connect, Other ways to sync.
12. **Check against the inventory (§9)** with every check green, before the new items.
13. **The new items (§2):** File arrived, no "+ Add", "Clean".
14. **Release 0.21.0 (beta)** when every check passes. Release note: "Rewritten in Rust on Plenty Core. Everything is where it was. New: a notification when someone sends you a file." Then the wrap-up, STATUS and the card.

## 13. Checks

- **Unit tests** for everything with logic: sorting (numbers in names), paths and path chips, the http rule, server key checks, Clean's rules (one copy of each duplicate always kept), zip and archive path safety (links and `..` refused), the settings rules, the export format both ways, parcel sealing (shared vectors).
- **Build, screens** (all six: phone, small phone, tablet, sideways, large text, dim dark) **and the walkthrough** (the sample files: PDF, docx, xlsx, pptx, odt, epub, md, csv, png, wav, mp4, tar.gz, 7z, the scanner, Save scan, defaults). Read every screenshot: this is a first release on Plenty Core.
- **Household check,** debug and release: settings and saved clouds come back on a new phone (asking for passwords); a removed cloud goes from the other phone; a work phone stays its own; a parcel sent from a Kotlin 0.20.4 phone opens on the Rust app and the other way round.
- **Takeover test:** install 0.20.4; add two clouds with passwords, favourites, a safe folder with files, items in the bin, a saved signature, an e-book half read, changed settings in every page, a trusted SFTP key; update to the new app; everything is there, the clouds open without retyping passwords, the safe folder's files are untouched, the bin's items come back to where they were, and first open doesn't show.
- **Nearby:** send to and from the LocalSend app (Android and a computer); receiving asks every time.
- **Big files:** copy, move, upload, download and parcel a 3 GB file with memory staying flat.
- **Accessibility:** every icon spoken; 48dp targets; contrast (§4 #21) in all three themes; largest text with nothing cut off; Selecting and the radio and tick states announced.

## 14. Still open

- **Media playback:** pictures, songs and videos need a player. Rust has no good video player, and the Standard's shell list doesn't name one. Recommended: Android's own media player through the shell, for the media screen only. That needs Declan's yes (Standard §17, "Anything else needs Declan's yes"). Ask him in the outline.
- **APK info:** our own manifest reading (recommended) or Android's package manager through the shell.
- **PDFium:** the one large C++ piece. If Declan wants pure Rust only, PDF forms and signing get harder. Ask in the outline, after testing.
- **Make it yours extras** (Style, Corners, Spacing): kept, as Plenty Core decided. A family-wide call if they ever go.
- **"Phone" or "device"** in the nearby words ("Phones nearby see this phone as…"): left as today. Plenty Core's open question covers it for every app.

## 15. Pictures and where the files go

**Declan puts these in the inbox:**
- This handover → `/srv/plenty-inbox/4-Apps/Files/Handovers/`
- The pictures → `/srv/plenty-inbox/4-Apps/Files/Designs/`
- `20261212 Plenty Files rewrite handover 1.1.0.md` → `/srv/plenty-inbox/9-Old/`
- Then Claude Code updates the card (`4-Apps/Files/README.md`) and adds a line to `Inbox-log.md`.

**The pictures** (390 px wide at 2×, true black theme):

| Picture | Shows |
|---|---|
| `20261214 Plenty Files Browse.png` | Browse, titled "Browse", no "+ Add" (§5.1) |
| `20261214 Plenty Files A folder.png` | A folder: path chips, Sort, View, ⋮ (§5.2) |
| `20261214 Plenty Files Selecting.png` | Two selected, with the ⋮ menu in today's new words (§5.3) |
| `20261214 Plenty Files Sort dialog.png` | The shared Sort dialog (§5.4) |
| `20261214 Plenty Files Clean.png` | Clean with outlined Review buttons (§5.5) |
| `20261214 Plenty Files Scan.png` | The Scan tab (§5.6) |
| `20261214 Plenty Files Share.png` | The Share tab (§5.8) |
| `20261214 Plenty Files First open.png` | First open, one screen (§5.9) |
| `20261214 Plenty Files Settings main page.png` | The main page in its fixed order, without Backups (§6.1) |
| `20261214 Plenty Files Settings Browsing.png` | A sub-page: header card, values, switches, ⓘ (§6.3) |
| `20261214 Plenty Files A PDF with a change made.png` | The action bar with Save as the accent pill (§5.10) |

The live design canvas these came from is Declan's, in Claude ("Plenty Files design").

# Plenty Files: status

## Version

0.20.1 (beta), December 2026. Shared code: plenty-apps 807f0c0.

## What it does now

Browse, clean up, scan and share files on the phone; saved clouds and network shares (Nextcloud, WebDAV, SMB, SFTP, FTP, S3); a safe folder; send full-quality files to people in the household through Plenty Connect, or nearby.

## In 0.20.1

- Saved clouds now go in Your data's Export and Move to a new phone (`data/FilesData.kt`), without passwords.
- The server's reason in plain words when it doesn't keep your setup.
- This phone's folders, name and columns are `phoneOnly` (kept out of settings files, Move and phone sync).
- Shared code 807f0c0; Screens and Household (debug and release) run on p3-* branches.

## Held (waiting for Declan's go)

- Settings › Coming soon: keep the row or remove it? (Asked, no answer yet.)

## Known issues

- None known. See the latest screens report for checker noise.

## Click-test first

- Your data › Choose what to export with Plenty Files ticked, then import on another phone: the clouds come across and ask for their passwords.
- Move to a new phone: saved clouds arrive.

## For the Plenty Connect chat

- Nothing.

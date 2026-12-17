# WhereDidISave user guide

[← Back to README](../README.md)

This guide covers the development preview. Begin with a disposable test folder and retain copies of important files until native filesystem testing is complete.

## 1. Choose and scan

Open **Organize**. Select Downloads, Desktop, Documents or use **Browse** for a custom folder. Choose a grouping mode. By default, only top-level files are considered. Enable **Include subfolders** to inspect eligible nested folders.

Click **Scan folder** after configuring the mode and custom rules. Newly modified files may be skipped. The scan indexes metadata for eligible files and records proposed moves locally. File moves require clicking Apply, unless you separately enabled automatic organization for that folder.

### Grouping and custom rules

- **Type** groups standard extensions into PDFs, Documents, Presentations, Spreadsheets, Images, Videos, Audio, Archives, Installers, Code and Others.
- **Type + date** uses the modified date and groups by type, year and month.
- **Source** uses an available source label. Unknown-source files go to `Unknown source`.
- **Smart** uses detected categories from filenames and small portions of eligible text files, with file type as the fallback.

Open **Custom rules**, enter the conditions and a destination relative to the selected folder. An example is extension `.pdf`, filename contains `invoice`, destination `Finance/Invoices`. Both conditions must match if both are populated. Rules are evaluated in their displayed order, and the first matching rule wins.

Use **Save preset** to store the rule list, and **Load preset** to reuse it.

## 2. Review the proposed moves

The preview lists the current location beside the planned destination. The left panel groups files by destination and shows counts. Select a group to inspect its rows. Clear a group checkbox to exclude the entire category. Clear individual row checkboxes to exclude specific files.

The summary updates to reflect the reviewed selection. Preview rows are paginated. **Dry run CSV** exports selected moves to a new file containing source, destination, category and file size. Choose a filename that does not already exist. No files are moved when producing this report.

Files can change between scan and apply. If a source changes or a destination appears after the preview, the backend skips the affected move and you can scan again to obtain a fresh plan.

## 3. Apply and undo

Click **Apply** to execute selected moves. Runs above 100 files require confirmation. During scanning, applying or undoing, use **Pause** to stop between files or **Cancel** to stop further work. A cancelled apply may have already completed some moves, which are recorded in History.

After applying, check the summary. **Undo this run** restores available recorded moves. If the original filename is occupied, the restoration uses a numbered suffix. Undo validates the recorded content fingerprint and skips files that are unavailable, changed or detected as locked. History supports retrying eligible remaining moves.

To undo an older run, open **History**, locate the run and select **Undo**. If a later run moved one of the files again, restore that later run first. Run histories survive restart while the database is retained.

## 4. Find indexed files

Open **Search** to match local indexed filenames, paths, source labels, URLs or category keywords. Enter `invoice`, `WhatsApp`, or a filename from a previous scan. The current search uses FTS5 keywords. Full natural-language queries, date parsing and semantic search are planned.

Source context is determined from available platform metadata and path hints, which can be missing or inaccurate. The app has no reliable way to retrieve sender names from ordinary downloaded files.

## 5. Set organization defaults

Open **Settings** and choose default grouping, filename style, ignore terms, minimum file age and subfolder behavior. Save changes using **Save settings**.

The ignore list contains case-insensitive substrings of file paths, one per line. Organizer rules use relative destination paths. Never use custom rules to target system or project locations.

### Auto-organize

1. Under **Auto-organize**, browse to a folder and click **Add**. New entries start disabled and use the current organization options.
2. Set the check interval in minutes and enable that folder explicitly.
3. Click **Save settings**. Periodic checks occur while the app is running. Files with available creation timestamps before opt-in are excluded from auto runs. If creation time is unavailable, modified time is used.
4. Files younger than the configured age and common incomplete-download suffixes are skipped. Auto-organize batches of more than 100 files require manual review and approval.
5. To stop scheduling, clear **Enabled** or remove the entry, then save settings.

## Safety and limitations

- Moves use platform-specific no-replacement operations. Files are not intentionally deleted or overwritten. Cross-volume exclusive moves may fail and are skipped.
- The organizer excludes detected system, application, project, hidden, shortcut, incomplete-download and recently modified files or folders. Directory and lock checks are best effort and can depend on operating system permissions and filesystem behavior.
- Organizer-created destination folders are tracked in SQLite and skipped during recursive scans. Undo restores files but leaves destination directories in place.
- History and index data are plain SQLite. Do not share the database or exported reports with sensitive names or URLs.
- The initial implementation is scan-based. External file changes and moves are not automatically reconciled, and native platform and large-folder testing are pending.

See [Privacy](../PRIVACY.md) for deleting application data and [Security](../SECURITY.md) to report a vulnerability.

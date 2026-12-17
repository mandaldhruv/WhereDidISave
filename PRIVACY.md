# Privacy

**Effective date:** 17 December 2026

WhereDidISave is designed for local file discovery and organization. This statement describes the development preview in this repository.

## Processing and storage

- The app reads the directory you select and, if enabled, eligible subdirectories. Auto-organize checks enabled folders while the process is running.
- It reads file metadata, names and available source cues. On Windows, it may read `Zone.Identifier`. On macOS, it may read `com.apple.quarantine`. Category detection reads up to 64 KiB of eligible plain text, Markdown and CSV files and examines filenames.
- The local `organizer.sqlite` database stores file paths, names, sizes, modified times, source labels, URLs when available, categories, planned moves, settings, presets, move history and fingerprints of moved files. It contains an FTS5 keyword index. Temporary database sidecar files may also exist.
- The organizer reads file bytes to compute SHA-256 fingerprints for recovery and undo. It does not upload those bytes.
- Dry-run CSV exports contain source paths, destination paths, categories and file sizes. You select where they are saved.

## Network and third parties

The application code does not implement accounts, telemetry or remote analytics. Search and classification run locally. Installing development dependencies or downloading software from GitHub requires network access. GitHub processes activity on its own service under its own privacy terms.

## Your control

Choose folders explicitly. Subfolder scanning and automatic organization are optional. Use an ignore list to exclude matching paths. Review planned manual moves and use the undo action to restore eligible files. You can disable automatic organization for any saved folder.

To erase app data, first restore any moves you want to undo, disable automatic organization, and note the data directory in **Settings → Local data**. Quit the application fully and remove `organizer.sqlite` and its matching `-wal` and `-shm` files from that directory. You may also remove any separately saved dry-run reports. The database and move history are then unavailable for recovery. Files previously moved remain at their current paths.

## Security and limitations

The SQLite database is stored locally and is currently unencrypted at the application layer. Operating system permissions and disk encryption may provide additional protection. Paths and URLs can contain sensitive information, which is why reports and screenshots should be reviewed before sharing.

Source labels are inferred from available metadata and path cues. They may be incomplete and typically cannot identify the sender. File locking and platform filesystem behavior have limitations. Use a sample folder for early testing and retain backups of important files.

## Contact

Contact the maintainer through [GitHub](https://github.com/mandaldhruv). For vulnerability reporting, follow [SECURITY.md](SECURITY.md).

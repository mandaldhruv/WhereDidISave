<div align="center">

<img src="docs/assets/logo-placeholder.svg" alt="WhereDidISave logo placeholder" width="112" />

# WhereDidISave

**Find the context behind your files. Give every folder a place for everything.**

[![License: PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/license-PolyForm%20Noncommercial%201.0.0-blue)](LICENSE)
[![GitHub release](https://img.shields.io/github/v/release/mandaldhruv/WhereDidISave?include_prereleases)](https://github.com/mandaldhruv/WhereDidISave/releases)
[![Target platforms: Windows and macOS](https://img.shields.io/badge/platform-Windows%20%7C%20macOS-657582)](https://v2.tauri.app/start/prerequisites/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-24C8D8?logo=tauri&logoColor=white)](https://tauri.app/)
[![Rust](https://img.shields.io/badge/Rust-stable-DEA584?logo=rust&logoColor=white)](https://www.rust-lang.org/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5-3178C6?logo=typescript&logoColor=white)](https://www.typescriptlang.org/)
[![PRs welcome](https://img.shields.io/badge/PRs-welcome-2e8b57)](CONTRIBUTING.md)

[![Download Windows installer (.exe)](https://img.shields.io/badge/Download_for_Windows-64--bit_EXE-0078D4?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/mandaldhruv/WhereDidISave/releases/download/v0.1.1/WhereDidISave-0.1.1-windows-x64-setup.exe)
[![Download macOS installer (.dmg)](https://img.shields.io/badge/Download_for_macOS-Universal_DMG-333333?style=for-the-badge&logo=apple&logoColor=white)](https://github.com/mandaldhruv/WhereDidISave/releases/download/v0.1.0/WhereDidISave-0.1.0-macos-universal.dmg)

**Windows 10/11 (x64) · [v0.1.1](https://github.com/mandaldhruv/WhereDidISave/releases/tag/v0.1.1)** · **macOS 12+ (Intel & Apple Silicon) · [v0.1.0](https://github.com/mandaldhruv/WhereDidISave/releases/tag/v0.1.0)**

[Features](#features) · [Installation](#installation) · [User guide](docs/user-guide.md) · [Roadmap](#roadmap) · [Contributing](CONTRIBUTING.md)

</div>

> **Development preview** · Native regression tests and installer installation and launch checks have passed on Windows and macOS. The Windows v0.1.1 update fixes a folder-safety false positive affecting scans of personal folders. Start with a disposable folder containing copies of sample files.

## Table of contents

- [Why this exists](#why-this-exists)
- [Features](#features)
- [Demo](#demo)
- [How it works](#how-it-works)
- [Installation](#installation)
- [Quick start](#quick-start)
- [Usage](#usage)
- [Keyboard shortcuts](#keyboard-shortcuts)
- [Configuration](#configuration)
- [Privacy and security](#privacy-and-security)
- [Comparison](#comparison)
- [Roadmap](#roadmap)
- [FAQ](#faq)
- [Troubleshooting](#troubleshooting)
- [Contributing](#contributing)
- [Tech stack](#tech-stack)
- [Acknowledgements](#acknowledgements)
- [License](#license)
- [Author](#author)

## Why this exists

`document (4).pdf` tells you very little about where it came from. A file might have arrived through a message, a browser download, a class or an email. Months later, opening folder after folder to find it wastes time.

WhereDidISave is a desktop project built around two ideas. Preserve available source context when indexing files, and make organizing cluttered folders a transparent, reversible operation. The goal is to make retrieval and organization work together on your own device.

## Features

| Area | Available in the development preview |
| --- | --- |
| 📍 **Provenance tracking** | Eligible files are indexed during organizer scans. Windows web-download metadata, macOS quarantine metadata and recognizable path hints can provide a source label. The index retains source metadata through organizer moves and undo. |
| 🔎 **Search** | Local SQLite FTS5 keyword search across indexed filenames, paths, source labels, categories and captured URLs. Natural-language time filters and semantic search are planned. |
| 🗂️ **Smart Organizer** | Group files by type, type and date, source or detected category. Review exact proposed destinations, exclude files/categories, export a CSV dry run, apply, pause or cancel and restore moves from the SQLite history. Custom rules and presets support recurring workflows. |
| 🕒 **Auto-organize** | Optional per-folder periodic checks while the app is running, with an interval and minimum file age. Large batches require manual review. |
| 🔒 **Privacy** | Local processing and local storage. The application code contains no telemetry, accounts or cloud processing. |

### Organization modes

| Mode | Example destination |
| --- | --- |
| Type | `PDFs/fee.pdf` |
| Type + date | `PDFs/2026/November/fee.pdf` |
| Source | `WhatsApp/fee.pdf` when the available metadata indicates WhatsApp |
| Smart | `Invoices/invoice.pdf` based on simple category detection |
| Custom rule | `.pdf` and filename contains `invoice` → `Finance/Invoices/` |

## Demo

Capture assets using the [screenshot checklist](docs/screenshot-checklist.md). The following filenames are reserved for the README. The assets are pending capture.

| View | Expected file in `docs/assets/` |
| --- | --- |
| Project banner | `banner.png` |
| File search and provenance | `search-provenance.png` |
| Organizer folder and mode selection | `organizer-scan.png` |
| Before/after preview | `organizer-review.png` |
| Apply and undo demonstration | `organizer-undo.gif` |
| Move history | `organizer-history.png` |
| Rules, presets and settings | `organizer-settings.png` |

<!-- After capture, replace the table with the corresponding image links or add them beneath it. -->

**Try today** with indexed sample data: `invoice`, `WhatsApp`, `Notes`, `fee`.

**Planned natural-language queries** include “the fee PDF from last week's WhatsApp” and “that invoice I downloaded from Airtel's site in November.” The current search accepts keywords and does not yet interpret these sentences as date or source filters.

## How it works

```mermaid
flowchart LR
    A[Choose a folder] --> B[Rust organizer]
    B --> C[Safety checks and classification]
    C --> D[(Local SQLite and FTS5)]
    C --> E[Review planned moves]
    E --> F{Apply?}
    F -->|Yes| G[Exclusive filesystem moves]
    F -->|No| H[Leave files in place]
    G --> I[Move journal and updated index]
    I --> D
    I --> J[Undo]
    D --> K[Search and history]
```

The React frontend calls Rust through Tauri. The backend enumerates the selected directory, checks eligible files, classifies them, indexes metadata and stores the proposed moves. Applying a plan rechecks file metadata and uses a platform-specific exclusive move, with a persistent journal for recovery and undo.

### Provenance by operating system

| Platform | Current implementation |
| --- | --- |
| Windows | Reads the `Zone.Identifier` alternate data stream when accessible and selects `ReferrerUrl` or `HostUrl` if available. Recognizable path hints are also considered. A web URL alone does not identify the downloading browser. |
| macOS | Reads the downloading application from the `com.apple.quarantine` extended attribute when present. Recognizable app-directory hints are also considered. Other download metadata, such as `kMDItemWhereFroms`, is planned. |

Metadata can be missing, stripped or misleading. Source labels based on path hints are heuristics, and the app displays `Unknown source` when it finds no available cue. Sender names are generally unavailable. Source detection is currently performed during scans, and external moves or renames are not continuously tracked.

## Installation

### Download and install on Windows

**[⬇ Download WhereDidISave for Windows (.exe)](https://github.com/mandaldhruv/WhereDidISave/releases/download/v0.1.1/WhereDidISave-0.1.1-windows-x64-setup.exe)**

| | Details |
| --- | --- |
| Version | v0.1.1 (development preview) |
| Supported platform | Windows 10/11, 64-bit (x64) |
| Download size | 2.9 MB |
| Installer integrity | [SHA-256 checksum](https://github.com/mandaldhruv/WhereDidISave/releases/download/v0.1.1/WhereDidISave-0.1.1-windows-x64-setup.exe.sha256) |

1. Click the download link above to save the `.exe` setup file.
2. Double-click `WhereDidISave-0.1.1-windows-x64-setup.exe` and follow the installer prompts. Close the app first if updating an existing installation.
3. Open **WhereDidISave** from the Windows Start menu.

**No development tools are required to install the app.** The installer uses WebView2, which Windows 11 includes and the installer can acquire if missing. The preview is unsigned, so Windows may show an unknown-publisher prompt. See [all releases](https://github.com/mandaldhruv/WhereDidISave/releases) for version history.

### Download and install on macOS

**[⬇ Download WhereDidISave for macOS (.dmg)](https://github.com/mandaldhruv/WhereDidISave/releases/download/v0.1.0/WhereDidISave-0.1.0-macos-universal.dmg)**

| | Details |
| --- | --- |
| Version | v0.1.0 (development preview) |
| Target platform | macOS 12 or later |
| Architecture | Universal (Intel x86_64 and Apple Silicon arm64) |
| Download size | 8.3 MB |
| Installer integrity | [SHA-256 checksum](https://github.com/mandaldhruv/WhereDidISave/releases/download/v0.1.0/WhereDidISave-0.1.0-macos-universal.dmg.sha256) |

1. Click the download link above to save the `.dmg` file.
2. Double-click the disk image and drag **WhereDidISave** into **Applications**.
3. Open **WhereDidISave** from Applications or Launchpad.

The macOS preview uses an ad-hoc code signature and is not notarized by Apple. macOS may ask you to approve the app in Privacy & Security. [Apple's app-opening guidance](https://support.apple.com/en-us/102445) explains this process.

### Build from source

**Prerequisites**

- Git, Node.js 22 or newer, npm and a current stable Rust toolchain with Cargo.
- Windows 10/11: Microsoft C++ Build Tools (Desktop development with C++), Windows SDK and WebView2 Runtime.
- macOS 12+: Xcode Command Line Tools. Run `xcode-select --install` if they are missing.

See the [Tauri v2 requirements](https://v2.tauri.app/start/prerequisites/) for exact platform setup. The OS versions above are target platforms and are awaiting release qualification.

```sh
git clone https://github.com/mandaldhruv/WhereDidISave.git
cd WhereDidISave
npm ci
npm run tauri dev
```

Run the UI production build and native unit tests:

```sh
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

Generate a local platform bundle:

```sh
npm run tauri build
```

Bundle output is under `src-tauri/target/release/bundle/` by default. Build on the target operating system. The Windows and macOS release workflows run the native Rust tests, create installers, check the installed application and publish the resulting assets to GitHub Releases. Developer-verified signing and Apple notarization remain on the roadmap.

## Quick start

1. Create a disposable sample folder and add copies of a few PDF, image and text files. Allow the files to age for at least five minutes.
2. Open **Organize** and choose the folder using **Browse** or the path input.
3. Select a mode and click **Scan folder**. Review the destination groups and exact proposed paths.
4. Exclude any unwanted rows or groups and optionally export a dry-run CSV.
5. Click **Apply**. A confirmation appears if the reviewed selection exceeds 100 files.
6. Use **Undo this run** or **History** to restore the completed moves. Open **Search** to look up scanned files.

## Usage

- **Search** — enter a filename, category or source label. The index includes eligible files encountered during organizer scans.
- **Organize** — scan, review and apply. Existing destinations receive numbered filename suffixes during planning. If a new conflict appears after preview, the move is skipped so you can rescan.
- **Custom rules** — open the rules editor, enter an extension and/or filename condition, and enter a relative destination folder. Both conditions must match when both are provided. The first matching rule takes priority over the selected mode.
- **History** — view runs and restore recorded moves. Undo verifies the file fingerprint and uses conflict-safe filenames if an original path is occupied. Changed or unavailable files may be skipped.
- **Settings** — set default grouping, naming style, ignore terms, minimum age and folder recursion. Add a folder to auto-organize and explicitly enable it before saving.

See the [user guide](docs/user-guide.md) for details, including safety limitations and auto-organize behavior.

## Keyboard shortcuts

| Shortcut | Current behavior |
| --- | --- |
| `Tab` / `Shift` + `Tab` | Navigate to the next or previous focusable control. |
| `Enter` or `Space` | Activate a focused button or toggle a focused checkbox, according to webview control behavior. |
| `Ctrl`/`Cmd` + `Shift` + `Space` | Planned global search palette shortcut. |

## Configuration

| Setting | Default | Behavior |
| --- | --- | --- |
| Grouping | Type | Set one of four organization modes. |
| Include subfolders | Off | Inspect eligible nested directories when enabled. |
| Minimum file age | 5 minutes | Files modified too recently and known partial-download suffixes are skipped. The minimum configurable age is 3 minutes. |
| Naming | Keep original | Optionally lowercase names or replace spaces with underscores. |
| Ignore terms | Empty | Case-insensitive substring matches against file paths. |
| Rules | Empty | Save and load ordered rule presets. |
| Auto-organize | Off | Enable individually for a selected folder, with configurable check interval (5 minutes for newly added entries). |

Settings and history are stored in `organizer.sqlite` inside Tauri's application data directory. The app displays the actual directory in **Settings → Local data**.

## Privacy and security

The application stores metadata, paths, detected source labels and URLs, classification results, settings, previews, move history and SHA-256 fingerprints of moved files. Text classification reads a bounded amount of supported text files. The current index is ordinary local SQLite and is not encrypted by the app.

To delete application data, first undo any runs you want to restore and disable automatic organization. Note the data folder displayed in Settings, close the app completely, then manually remove the `organizer.sqlite` database and any matching `organizer.sqlite-wal` or `organizer.sqlite-shm` sidecar files from that folder. This clears the index and move history. Organized files stay at their current destinations, and existing dry-run exports remain where you saved them. In-app data deletion is planned.

For details see [PRIVACY.md](PRIVACY.md). Report security issues through [SECURITY.md](SECURITY.md).

## Comparison

The tools below serve overlapping but different workflows. Availability and behavior depend on OS version and configuration.

| Tool | Platform | Primary strength | Organization and provenance |
| --- | --- | --- | --- |
| **WhereDidISave** (development preview) | Windows, macOS targets | Organizer and source-aware keyword search for scanned files | Preview, custom rules, move journal and source hints |
| [Windows Search](https://learn.microsoft.com/en-us/windows/win32/search/-search-indexing-process-overview) | Windows | Integrated filename, properties and supported content indexing | File retrieval through Windows; dedicated organizer and origin timeline outside its primary scope |
| [Spotlight](https://support.apple.com/guide/mac-help/find-what-you-need-with-spotlight-mchlp1008/mac) | macOS | Integrated search across apps, files and other supported data | Systemwide retrieval; organization handled separately |
| [Everything](https://www.voidtools.com/faq/) | Windows | Fast file and folder name search | Advanced filename queries and optional content search; rules-based organization is outside its primary scope |
| [Hazel](https://www.noodlesoft.com/) | macOS | Powerful rule-based automatic folder management | Mature automation with configurable actions and file conditions |

## Roadmap

Development checkboxes describe code present in the repository. Native testing and release qualification remain separate tasks.

- [x] Tauri v2 desktop shell with React/TypeScript UI and SQLite FTS5 index
- [x] Scan-based indexing and best-available Windows/macOS provenance hints
- [x] Smart Organizer modes, review, rules/presets, report export, move journal and undo
- [x] Per-folder opt-in scheduled organization
- [ ] Run native safety and integration tests on Windows and macOS, including 50,000-file benchmarks
- [ ] Configurable background filesystem watcher, hashing-based external rename tracking and first-run indexing
- [ ] Richer provenance capture (macOS where-froms, browser extension and native messaging)
- [ ] PDF/Office extraction, OCR and richer content detection
- [ ] Offline natural-language query parser, ranking, typo tolerance and optional local Ollama integration
- [ ] Global search hotkey, result actions, timeline, filter sidebar, tray, themes and onboarding
- [ ] In-app data export/deletion, optional encryption and launch-at-login
- [x] Automated Windows x64 and universal macOS preview installer release workflows
- [ ] Developer-verified Windows/macOS code signing, Apple notarization and screenshots

## FAQ

**Can the app tell me who sent a file?**

Usually no. Files rarely contain sender names. The source label is based on available metadata or path hints.

**Will scanning change my files?**

Scanning reads metadata and prepares a local preview. Manual moves begin when you click Apply.

**What happens if two files have identical names?**

The preview reserves available filenames using ` (1)`, ` (2)` and subsequent suffixes. Exclusive filesystem moves guard against overwriting a destination that appears later.

**Can I undo after a restart?**

The SQLite move journal supports history-based undo after restarting. Undo can skip unavailable, locked or modified files. It cannot restore history after you delete the database.

**Does Smart mode read documents?**

The initial version uses filename clues and a bounded amount of TXT, Markdown and CSV text. PDF and Office content extraction and OCR are planned.

## Troubleshooting

| Symptom | What to check |
| --- | --- |
| Tauri command fails | Install the platform prerequisites, rerun `npm ci` and check `rustc --version`, `cargo --version`, `node --version`. |
| Folder is rejected | Choose a normal personal folder outside system, application, hidden and detected project directories. |
| Files do not appear in preview | Check age, hidden/shortcut/partial-download status, locks, ignore terms and whether subfolder inclusion is enabled. |
| Source says unknown | Source metadata may be absent or stripped. The file may still be found by indexed name. |
| Undo skips a file | Close applications using it and avoid changing the file contents. Check the move history and retry if appropriate. |
| UI builds but native launch fails | Verify local Rust, compiler, Windows SDK or Xcode tools with the Tauri prerequisites. |

## Contributing

Contributions are welcome. Read [CONTRIBUTING.md](CONTRIBUTING.md) and the [Code of Conduct](CODE_OF_CONDUCT.md), then open an [issue](https://github.com/mandaldhruv/WhereDidISave/issues) or submit a focused pull request. Check the [changelog](CHANGELOG.md) for changes.

## Tech stack

| Layer | Technology |
| --- | --- |
| Desktop runtime | [Tauri v2](https://tauri.app/) |
| Native backend | [Rust](https://www.rust-lang.org/) |
| UI | [React](https://react.dev/), [TypeScript](https://www.typescriptlang.org/), [Tailwind CSS](https://tailwindcss.com/), [Vite](https://vite.dev/) |
| Local database | [SQLite](https://www.sqlite.org/) and [FTS5](https://www.sqlite.org/fts5.html), via rusqlite |
| Icons | [Lucide](https://lucide.dev/) |

## Acknowledgements

Thanks to the maintainers and communities behind the libraries above, and to users who share feedback and reproduce filesystem edge cases.

WhereDidISave is an independent project. It is not affiliated with, endorsed by, or sponsored by WhatsApp, Meta, Microsoft or Apple. Product names and trademarks belong to their owners.

## License

Copyright © 2026 Dhruv Mandal. Licensed under the [PolyForm Noncommercial License 1.0.0](LICENSE). The source is available for permitted noncommercial use, modification and distribution under the license terms. Commercial uses require separate permission. This is a source-available license with noncommercial restrictions.

## Author

**Dhruv Mandal** — [@mandaldhruv](https://github.com/mandaldhruv)

If WhereDidISave sounds useful, [star this repository](https://github.com/mandaldhruv/WhereDidISave) to follow its development.

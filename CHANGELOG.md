# Changelog

All notable changes to WhereDidISave will be documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project aims to follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.1.1] - 2026-12-17

### Fixed

- Personal folders such as Downloads can be scanned when a project manifest exists directly in the user's home directory. Actual project folders within the home directory remain protected.
- Folder safety errors now distinguish protected, hidden or inaccessible, and project directories to explain why a scan is blocked.

## [0.1.0] - 2026-12-17

### Added

- Initial Tauri v2, React and TypeScript development shell.
- Smart Organizer with scan preview, four grouping modes, custom rule presets, inclusion controls and CSV dry-run reports.
- Exclusive moves, conflict suffixes, local SQLite move history, recovery journal and undo.
- Scan-based provenance metadata, category detection and local FTS5 keyword search with index path updates on moves.
- Per-folder opt-in scheduled organization and progress controls.
- Rust regression tests covering rules, conflicts, locks, project folders and undo provenance.
- Nested destination folder review with selection of entire branches, and a regression test for ancestor category filtering.
- Windows and macOS CI workflow for the frontend build and native Rust regression tests.
- Automated Windows x64 NSIS installer packaging, install-and-launch smoke test and GitHub prerelease publication with a SHA-256 checksum.
- Universal macOS disk-image packaging for Intel and Apple Silicon, with an architecture and installation check and SHA-256 checksum.
- Project documentation, contribution guidelines, license and GitHub templates.

### Changed

- Formatted the frontend and desktop configuration for readability.
- Read macOS quarantine metadata through the native extended-attribute API.

### Fixed

- Preserved available Windows download URLs when a recognized application folder also provides a source hint.
- Restricted source hints to recognized application directory names and conventional screenshot filenames to reduce false source labels.

### Known limitations

- The native regression suite passed on Windows and macOS CI. Full end-to-end qualification, performance benchmarking, developer-verified code signing, Apple notarization, live background indexing, richer content extraction and natural-language query parsing remain pending.

[Unreleased]: https://github.com/mandaldhruv/WhereDidISave/compare/v0.1.1...main
[0.1.1]: https://github.com/mandaldhruv/WhereDidISave/releases/tag/v0.1.1
[0.1.0]: https://github.com/mandaldhruv/WhereDidISave/releases/tag/v0.1.0

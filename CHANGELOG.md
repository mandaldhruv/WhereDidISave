# Changelog

All notable changes to WhereDidISave will be documented here. The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project aims to follow [Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Initial Tauri v2, React and TypeScript development shell.
- Smart Organizer with scan preview, four grouping modes, custom rule presets, inclusion controls and CSV dry-run reports.
- Exclusive moves, conflict suffixes, local SQLite move history, recovery journal and undo.
- Scan-based provenance metadata, category detection and local FTS5 keyword search with index path updates on moves.
- Per-folder opt-in scheduled organization and progress controls.
- Rust regression tests covering rules, conflicts, locks, project folders and undo provenance.
- Nested destination folder review with selection of entire branches, and a regression test for ancestor category filtering.
- Windows and macOS CI workflow for the frontend build and native Rust regression tests.
- Project documentation, contribution guidelines, license and GitHub templates.

### Changed

- Formatted the frontend and desktop configuration for readability.
- Read macOS quarantine metadata through the native extended-attribute API.

### Fixed

- Preserved available Windows download URLs when a recognized application folder also provides a source hint.
- Restricted source hints to recognized application directory names and conventional screenshot filenames to reduce false source labels.

### Known limitations

- The initial native regression suite passed on Windows CI. macOS qualification, complete application end-to-end checks, performance benchmarking, release packaging, live background indexing, richer content extraction and natural-language query parsing remain pending.

[Unreleased]: https://github.com/mandaldhruv/WhereDidISave/commits/main

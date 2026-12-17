# Contributing

Thank you for helping improve WhereDidISave. The current priority is reliable local file organization and retrieval, especially protecting user data through preview, exclusive moves and history-based undo.

## Before you start

- Read the [README](README.md), [license](LICENSE) and [Code of Conduct](CODE_OF_CONDUCT.md).
- Check [open issues](https://github.com/mandaldhruv/WhereDidISave/issues) before starting significant work.
- Discuss large changes and security-sensitive filesystem behavior before implementation. Report vulnerabilities privately using [SECURITY.md](SECURITY.md).

## Local development

Install the prerequisites from the [README](README.md#build-from-source), then run the following from the repository root.

```sh
npm ci
npm run tauri dev
```

Before submitting a change:

```sh
npm run build
cargo test --manifest-path src-tauri/Cargo.toml
```

For native changes, run on the affected operating system. Use synthetic test files in temporary folders. Check preview, conflict behavior, protected paths, cancellation, restart and undo as applicable. Do not use personal folders for destructive test cases.

## Workflow

1. Fork the repository and create a focused branch from `main`.
2. Keep one feature, bug fix, refactor, or documentation update per commit. Use [Conventional Commits](https://www.conventionalcommits.org/), for example `fix: preserve provenance during undo`.
3. Run the checks relevant to each change. Mention any platform or test that could not be verified.
4. Update the changelog and relevant documentation when behavior changes.
5. Open a pull request describing the outcome, test coverage and any safety implications. Include screenshots for visible UI changes using synthetic data.

## Code conventions

- Prefer uncomplicated modules and clear names. Keep platform-specific filesystem operations isolated from UI logic.
- Preserve the preview-before-apply contract and the move journal. File destinations must stay within approved folders, and moves must avoid overwriting other files.
- Respect ignore lists, hidden files, project folders, incomplete downloads and file locks.
- Treat paths, captured URLs and stored metadata as private. Avoid sensitive data in logs, issues, screenshots and tests.
- Maintain accessible controls and useful error messages.

## Licensing

By submitting a contribution, you agree to make it available under the project's [PolyForm Noncommercial 1.0.0 license](LICENSE). Use the [security policy](SECURITY.md) for reports that should remain private.

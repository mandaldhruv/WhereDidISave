# Screenshot and GIF checklist

Capture the actual desktop application from a native build. Use synthetic filenames and example source metadata. Do not include personal file paths, usernames, URLs, documents, notifications or unrelated windows. Use a consistent 1220 × 800 window size where possible and avoid cropping controls or labels.

Store final assets in [`docs/assets/`](assets/README.md). The README reserves these exact case-sensitive filenames.

| Filename | Format | Capture instructions |
| --- | --- | --- |
| `banner.png` | PNG | Project name, short tagline and a representative organizer window or clean branded graphic. 1280 × 640 recommended. |
| `search-provenance.png` | PNG | Search for a known synthetic keyword. Show the indexed source chips, file names and paths. |
| `organizer-scan.png` | PNG | Organize screen with a sample folder, the mode options and **Scan folder** visible. |
| `organizer-review.png` | PNG | Expanded destination group, original and destination paths, selected counts, exclusions and Apply button. |
| `organizer-undo.gif` | GIF | A short apply-and-undo recording using a copy of a disposable folder. Include the progress view, completion summary and Undo button. |
| `organizer-history.png` | PNG | History showing completed runs and a reverted run with dates, counts and Undo. |
| `organizer-settings.png` | PNG | Settings showing defaults, ignore terms, minimum age and a sample auto-organize folder. |

## Preparation

- [ ] Build and launch the app on Windows or macOS using the [README](../README.md#build-from-source).
- [ ] Make a disposable sample folder containing synthetic PDF, text, image and archive files. Allow the minimum age to elapse.
- [ ] Scan, review, apply and undo one run with no sensitive data present.
- [ ] Capture screenshots and GIFs after verifying each visible behavior.
- [ ] Compress PNGs without reducing text legibility. Keep the GIF short and readable.
- [ ] Add the assets to Git, replace README placeholders with the actual image links, include descriptive alt text and check Markdown rendering.
- [ ] Commit screenshot updates separately, for example `docs: add organizer screenshots and demo`.

The existing `logo-placeholder.svg` is a repository header placeholder. Replace it with a final logo when available, and update the README reference if the filename changes.

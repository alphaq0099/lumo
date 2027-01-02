<div align="center">

<img src="assets/logo.png" width="88" alt="lumo logo" />

<h1>lumo</h1>

<p><strong>A fast, lightweight image viewer, manga &amp; comic reader, and photo editor.</strong></p>

<p>
  <a href="https://github.com/alphaq0099/lumo/releases/latest"><img alt="Latest release" src="https://img.shields.io/badge/release-v0.6.1-3b82f6?style=flat-square" /></a>
  <img alt="Platforms" src="https://img.shields.io/badge/platform-Windows%20%7C%20Linux-475569?style=flat-square" />
  <img alt="Rust and egui" src="https://img.shields.io/badge/built%20with-Rust%20%26%20egui-d97706?style=flat-square" />
  <a href="LICENSE"><img alt="MIT License" src="https://img.shields.io/badge/license-MIT-10b981?style=flat-square" /></a>
</p>

<p>
  <a href="#highlights">Highlights</a> ·
  <a href="#manga--comic-reader">Reader</a> ·
  <a href="#image-workspace">Image Workspace</a> ·
  <a href="#preferences">Preferences</a> ·
  <a href="#install">Install</a> ·
  <a href="#shortcuts">Shortcuts</a> ·
  <a href="#formats">Formats</a> ·
  <a href="#build">Build</a>
</p>

</div>

![lumo 0.6.1 Image Workspace in Graphite theme showing an alpine twilight landscape, Library, Filmstrip, and Adjustments with live RGB histogram](assets/desktop.png)

<p align="center"><sub>Image Workspace — Graphite theme with collapsible Library, Filmstrip, and Adjustments panels</sub></p>

---

## Highlights

| | Feature | What you get |
| :---: | --- | --- |
| 🖼️ | **Fast Image Viewer & Editor** | Zero-fuss browsing for selections or whole folders, EXIF auto-rotation, filmstrip with favorite stars, live RGB / luminance histogram, presets, light & color sliders, crop, rotate, flip, resize, and instant before/after **Compare**. |
| 📚 | **Manga & Comic Library** | Recursive parent-folder scanning, automatic volume grouping, smart filename parsing, `ComicInfo.xml` metadata, missing-chapter detection, favorites, status tracking (**Reading**, **Completed**, **On hold**, **Plan to read**, **Dropped**), and custom **Collections**. |
| 🔍 | **Advanced Search & Tagging** | Command-palette filter across **Type** (*Manga, Manhwa, Manhua, Oneshot, Comic*), **Content rating** (*Safe, Suggestive, Erotica, Pornographic*), chapter ranges, and tags with live suggestions and **include / exclude** pills. |
| 📖 | **Distraction-Free Reader** | Continuous, Single-page, and Double-page spreads with cover separation, RTL mode, per-series layout memory, auto-load next chapter, wheel scroll-speed control, **Zen mode** (`Z`), and **Follow app / Black / Paper / Sepia / Dark slate** reader themes. |
| 🔒 | **Local-First Privacy** | Your library, progress, and preferences stay on your disk. Hide individual series or entire parent folders from every shelf, count, and search result — hidden by default on every launch until toggled on in **Customize → Show hidden items**. |
| 🎨 | **6 Themes & Deep Customization** | **Graphite**, **Light**, **System**, **Midnight**, **Black**, and **Frosted Glass** with accent palette swatches, 11 searchable Preferences categories, 21 remappable shortcuts, and config Export / Import. |

---

## Manga & Comic Reader

Switch to **Reader** from the top-right pill toggle to enter a dedicated local library modeled after familiar web readers — built entirely offline on top of your own folders and archives.

![lumo Reader Library Homepage with Continue reading banner, Recently added, My collections, Updated series, and All comics grid](assets/reader-home.png)

<p align="center"><sub>Reader Library Homepage — Continue reading, Recently added, My collections, Updated series, and customizable All comics view</sub></p>

### Series Detail & Chapters

Open any series for a cover-derived blurred hero backdrop, author/genre/synopsis metadata, **Type** & **Content rating** badges, editable tags, **Collections** dropdown, series-wide page-weighted progress, and two-page chapter thumbnail cards with per-chapter status and progress bars.

![Series detail page showing Skyward Lanterns with blurred lantern backdrop, badges, progress bar, and two-page chapter cards](assets/reader-series.png)

<p align="center"><sub>Series detail page — blurred cover hero, metadata &amp; tag editor, reading progress, status &amp; collections, and chapter filters</sub></p>

- **Automatic progress & status** — finishing the last page marks a chapter **Completed** and advances the hero to the next unfinished chapter; reading every chapter automatically marks the series **Completed**, and discovering new chapters moves it back to **Reading**.
- **Folder & volume discovery** — add a parent directory once and lumo recursively discovers nested series folders, groups numbered volume folders, detects missing chapter gaps, and picks up newly downloaded archives on refresh or automatic rescan.
- **Keep Image & Reader separate** — chapters opened in Reader never clutter your Image sidebar, history, or histogram. Use **Send to Image** in a chapter's `…` menu whenever you want to inspect or edit pages in the Image workspace.

### Distraction-Free Reading

![Active manga reader showing Skyward Lanterns Chapter 1 with left-aligned Chapters sidebar and right Reader settings panel](assets/reader-chapter.png)

<p align="center"><sub>Manga Reader — left-aligned Chapters sidebar, Fit both layout, Manga navigation toggles with Zen mode, and theme swatches</sub></p>

- **Three reading modes** — **Continuous**, **Single page**, and **Double page** (with separate cover option and right-to-left navigation).
- **Fit & flow controls** — dedicated **Fit width**, **Fit height**, and **Fit both** buttons, column width & page gap sliders, **Auto-load chapter**, **Resume last page** (exact page and scroll offset), **Smooth scrolling**, and live **Scroll speed** scaling.
- **Quick navigation** — press `Z` for **Zen mode**, and `Esc` to step back to the series page (then out of Reader).

### Advanced Search & Collections

Click the filter icon inside the library search bar to combine live title/tag keyword search with **include / exclude** filters for **Type**, **Rating**, **Chapter count presets** (*Short, Medium, Long*), and **Tags**. Organize titles into custom **Collections** with a quick hero dropdown and a split-pane **Curate collection** modal.

![Command-palette Advanced search modal with Type, Rating, Chapters range presets, and Tags filters over the Reader Library](assets/advanced-search.png)

<p align="center"><sub>Advanced search — live keyword suggestions plus include/exclude filtering across Type, Rating, Chapters, and Tags</sub></p>

---

## Image Workspace

Open one image, select several files at once, or open an entire folder. Lumo keeps navigation scoped to your selection and supports drag-and-drop mixing of images, comic archives, and PDFs.

- **Browse cleanly** — toggle **Library**, **Filmstrip**, and **Adjustments** independently from the top-right toolbar icons. Star favorites directly inside filename rows.
- **Adjust & transform** — preview edits in real time against an RGB or luminance histogram. Apply built-in presets, adjust **Light** (*Brightness, Contrast, Highlights, Shadows*) and **Color** (*Temperature, Tint, Vibrance, Saturation*), crop with rule-of-thirds or golden-ratio guides, rotate, flip, resize, undo/redo, and toggle **Compare**.
- **Safe saving** — use **Save As** (`Ctrl+Shift+S`) to export cleanly or pull pages from archives/PDFs. Overwriting with `Ctrl+S` prompts for confirmation and keeps a one-time backup by default.

---

## Preferences

Press `Ctrl+,` or choose **Edit → Preferences** to search across all **11 categories**. Changes apply live, with per-setting and per-category reset controls plus **Export / Import** for moving your setup (including shortcuts) to another machine.

![Preferences Appearance tab in Light mode showing 6-swatch accent palette, color scheme, backgrounds, and interface controls](assets/preferences.png)

<p align="center"><sub>Preferences → Appearance in Light mode — accent palette swatches, per-mode backgrounds, and animation timing</sub></p>

| Category | What you can tune |
| --- | --- |
| **General** | Reopen previous session, window geometry, start in fullscreen, session history limit |
| **Appearance** | **Graphite**, **Light**, **System**, **Midnight**, **Black**, or **Frosted Glass** theme, accent swatches, dark/light backgrounds, UI scale, transition speeds |
| **Viewer** | Default zoom, remember zoom, upscaling, smooth scaling, zoom indicator, fullscreen chrome delay & transition masking, slideshow interval |
| **Editor** | Resize aspect-ratio lock, crop guide (*None, Thirds, Golden ratio*), luminance histogram |
| **Reader** | Default mode, RTL, separate cover, auto-advance chapters, fit mode, page width, max width, gap, progress bar edge, reader theme, scroll speed, smooth scrolling, preloading |
| **Navigation** | Mouse-wheel behavior, zoom sensitivity, cursor zoom, double-click fullscreen, edge arrows, selection wrapping, file sort order |
| **Files & saving** | Default export format, JPEG quality, `–copy` suffix, overwrite confirmation, one-time backup |
| **Performance** | Low memory mode, image cache limit, cached thumbnails, cached reader pages, adjacent prefetch |
| **Shortcuts** | Remap **21 actions** with automatic conflict detection |
| **Integration** | Supported formats summary and configuration file location |
| **Updates** | Automatic launch update checks and in-app self-updater |

<details>
<summary>Configuration file locations</summary>

- **Windows** — `%APPDATA%\lumo\lumo.conf` (and `lumo.library`)
- **Linux** — `$HOME/.config/lumo/lumo.conf` (and `lumo.library`)

</details>

---

## Install

[Download the latest release (`v0.6.1`)](https://github.com/alphaq0099/lumo/releases/latest) or [build from source](#build).

| Platform | Package | Use it for |
| --- | --- | --- |
| **Windows x64** | `lumo-setup-x64.exe` | Per-user installer with Start Menu & Explorer integration (no admin required) |
| **Windows x64** | `lumo-x64.msi` | MSI installer for managed deployment |
| **Windows x64** | `lumo-windows-x64.zip` | Portable build — extract anywhere writable and run `lumo.exe` |
| **Linux x64** | `lumo-linux-x64.zip` | Portable binary + bundled `install.sh` desktop installer |

### Linux setup

```bash
unzip lumo-linux-x64.zip -d lumo-linux && cd lumo-linux
./install.sh                 # per-user install into ~/.local (no sudo)
./install.sh --with-pdfium   # also fetch libpdfium.so for PDF support
```

Use `./install.sh --system` to install under `/usr/local`, or `./install.sh --uninstall` to remove the binary, menu entry, and icon (settings in `~/.config/lumo` are preserved). You can also run `./lumo` straight from the extracted folder.

<details>
<summary>What's new in v0.6.1</summary>

- Fixed `Format error decoding Jpeg: Illegal start bytes:5249` when WebP (or PNG/other) images are saved with a mismatched `.jpg`/`.jpeg` file extension. Lumo now trusts magic-byte format detection first and only falls back to the extension when the header is unrecognized.

</details>

<details>
<summary>What's new in v0.6.0</summary>

- Complete **Manga & Comic Library** overhaul with recursive parent-folder scanning, automatic volume grouping, cover-based series hero, two-page chapter thumbnails, `ComicInfo.xml` metadata, smart filename parsing, and missing-chapter detection.
- **Homepage** with Continue reading, Recently added, My collections, Updated series, customizable All comics grid/list views, cover-size slider, and persistent section toggles.
- **Tags, Type & Content rating badges**, editable tag dialog, custom **Collections** with quick dropdown and split-pane **Curate collection** modal.
- **Command-palette Advanced search** with live title/tag keyword suggestions and include/exclude filters for Type, Rating, chapter counts, and Tags.
- **Session-only Hidden items & parent-folder privacy** via **Customize → Show hidden items**.
- **Reader & UI polish**: **Frosted Glass** theme, accent palette swatches, rounded card panels across both workspaces, unified pill toggles, dedicated scrollbar gutters, left-aligned chapter rows, Image/Reader session isolation with **Send to Image**, automatic series status completion/reopening, wheel **Scroll speed** scaling, single **Zen mode (Z)** toggle, and Windows 10 fullscreen handling fixes.

</details>

---

## Shortcuts

Default bindings — customize all 21 actions in **Edit → Preferences → Shortcuts**.

| Action | Keys |
| --- | --- |
| Preferences | `Ctrl+,` |
| Open files | `Ctrl+O` |
| Previous / next page | `←` / `→` or `Backspace` / `Space` |
| Previous / next file | `Ctrl+↑` / `Ctrl+↓` |
| Previous / next file (Viewer) or page (Reader) | `PgUp` / `PgDn` |
| Fit to screen / actual size | `0` / `1` |
| Zoom / pan | Mouse wheel / drag |
| Fullscreen / slideshow | `F11` or `F` / `S` |
| Zen mode (Reader) | `Z` |
| Back to series / exit Reader | `Esc` |
| Toggle Adjustments | `Ctrl+A` |
| Crop | `Ctrl+Shift+X` → drag → `Enter` (or `Esc` to cancel) |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` or `Ctrl+Shift+Z` |
| Save / save a copy | `Ctrl+S` / `Ctrl+Shift+S` |

---

## Formats

| Group | Formats |
| --- | --- |
| **Built in** | PNG / APNG, JPEG / JFIF, GIF, WebP, BMP / DIB, TIFF, TGA, ICO / CUR, PNM / PPM / PGM / PBM, QOI, DDS, EXR, HDR, farbfeld |
| **Optional features** | JPEG XL (`jxl`), AVIF, SVG (`svg`), PDF (`pdf`, via PDFium) |
| **Comics & albums** | CBZ, ZIP, EPUB (embedded images), CBR, RAR *(no external `unrar.exe` needed)* |
| **Not included** | HEIC / HEIF |

EXIF orientation is applied automatically. Animated GIF/WebP display their first frame.

### PDF & EPUB notes

PDF rendering uses the `pdfium` shared library (enabled by default via the `pdf` feature). Lumo checks `$LUMO_PDFIUM`, `pdfium.dll` / `libpdfium.so` next to the executable (or inside `lib/`), and then the system library path:

- **Linux:** `./install.sh --with-pdfium` or `scripts/get-pdfium.sh`
- **Windows:** `scripts/get-pdfium.ps1`

EPUB files open as image albums in natural order (text-only EPUBs show an empty album).

<details>
<summary>Desktop integration &amp; CLI</summary>

### CLI

```bash
lumo img1.png img2.jpg comic.cbz scan.pdf   # opens one window for the whole selection
```

### Windows Explorer

The installer and MSI register right-click **"Open with lumo"** with multi-select support (`MultiSelectModel="Player"`), plus *Open with* / Default Apps entries. For the portable zip, update the path in `windows/lumo-open.reg` and double-click it once.

### Linux file managers

`scripts/install-linux.sh` (bundled as `install.sh`) installs `lumo`, `linux/lumo.desktop` (`%U` preserves multi-selection), and `linux/lumo.png`.

</details>

---

## Build

Requires Rust and Cargo (native Windows builds also need Visual Studio Build Tools):

```bash
cargo test --release --locked
cargo build --release --locked
```

The built binary is written to `target/release/`.

<details>
<summary>Cross-compile &amp; package Windows installers</summary>

Cross-compile from Linux with [cargo-xwin](https://github.com/rust-cross/cargo-xwin) or MinGW:

```bash
cargo xwin build --release --target x86_64-pc-windows-msvc
# or
cargo build --release --target x86_64-pc-windows-gnu --locked
```

With `dist/lumo.exe` in place, build the per-user NSIS installer and MSI (requires `makensis` and `wixl`):

```bash
scripts/build-windows-installers.sh
```

Both install into `%LOCALAPPDATA%\Programs\lumo` so the in-app updater works without elevation.

</details>

---

## License

[MIT](LICENSE) © 2026 [alphaq0099](https://github.com/alphaq0099) · Icons by [Lucide](assets/lucide-LICENSE)

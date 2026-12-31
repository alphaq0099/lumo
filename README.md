<p align="center"><img src="assets/logo.png" width="84" alt=""></p>
<h1 align="center">lumo</h1>
<p align="center"><strong>0.5.0</strong> · Windows and Linux · Rust and egui</p>
<p align="center">Browse photos, make quick edits and read comics in one desktop app.</p>
<p align="center"><a href="#install">Install</a> · <a href="#preferences">Preferences</a> · <a href="#shortcuts">Shortcuts</a> · <a href="#formats">Formats</a> · <a href="#build">Build</a></p>

![Lumo 0.5.0 in Graphite with the Library and Adjustments panels open](assets/desktop.png)

## Getting started

**Browse a selection.** Open one image or select several files at once. Lumo keeps navigation within your selection. Drop more files into the window to add them, or choose **Open folder** to see a whole directory. Use **View → Panels** to show the Library, filmstrip or Adjustments.

**Edit a photo.** Start with a preset or adjust light and color while watching the RGB or luminance histogram. Use **Image** to crop, rotate, flip or resize. Choose **Compare** to check your work against the original.

**Read a comic.** Open a CBZ or CBR archive, or choose **Reader** for a selection of images. Scroll continuously, view single pages or read two-page spreads. For manga, enable right-to-left navigation and keep the cover on its own page. Lumo remembers the last page of an archive by default. Bookmarks last for the current session.

> [!TIP]
> Use **Save As** to keep the original intact or export an archive or PDF page. For writable images, `Ctrl+S` asks before overwriting and keeps a one-time backup by default.

## Install

[Download the latest published release](https://github.com/alphaq0099/lumo/releases/latest) or [build this branch](#build) for the 0.5.0 interface shown above.

| Windows x64 | Use it for |
| --- | --- |
| `lumo-setup-x64.exe` | Per-user setup with Start Menu and Explorer integration |
| `lumo-x64.msi` | MSI installation or managed deployment |
| `lumo-windows-x64.zip` | Portable use. Extract into a writable folder and run `lumo.exe`. |

**Linux:** download `lumo-linux-x64.zip`, extract it, then run the bundled
installer:

```bash
unzip lumo-linux-x64.zip -d lumo-linux && cd lumo-linux
./install.sh                 # per-user install into ~/.local (no sudo)
./install.sh --with-pdfium   # also download libpdfium.so for PDF support
```

The installer puts `lumo` in `~/.local/bin`, adds the menu entry and icon,
and refreshes the desktop database. Use `./install.sh --system` to install
under `/usr/local` with sudo, and `./install.sh --uninstall` to remove it
(settings in `~/.config/lumo` are kept). A copy of the script stays at
`~/.local/share/lumo/install.sh`, so uninstall still works after the extracted
folder is deleted. You can also run `lumo` straight from the extracted folder
without installing it.

## Preferences

Press `Ctrl+,` or choose **Edit → Preferences**. Search by setting name across all 11 categories. Changes take effect as you work. Use the reset arrow to undo a single customization or **Reset category** to restore a section.

![Appearance preferences in Light mode with separate background colors for light and dark themes](assets/preferences.png)

| To change | Open |
| --- | --- |
| Startup, session history and window position | General |
| Graphite, Light, System, Midnight or Black themes, accents and interface scale | Appearance |
| Zoom, interpolation, fullscreen behavior and slideshows | Viewer |
| Crop guides, resize proportions and histogram mode | Editor |
| Page layout, direction, gap, width and reading progress | Reader |
| Mouse wheel behavior, zoom sensitivity and file order | Navigation |
| Export format, JPEG quality, backups and overwrite prompts | Files & saving |
| Eco, Balanced or Performance profiles and cache limits | Performance |
| Key bindings for 21 actions, with conflict detection | Shortcuts |
| Supported formats and the settings file location | Integration |
| Automatic update checks and release notes | Updates |

Set **Theme transition** to **0 ms** for instant changes. The default is 200 ms. **Export** saves a copy of your preferences, including shortcuts, for **Import** on another computer.

<details>
<summary>Configuration file locations</summary>

- Windows — `%APPDATA%\lumo\lumo.conf`
- Linux — `$HOME/.config/lumo/lumo.conf`

</details>

## Shortcuts

These are the default bindings. Open **Help → Keyboard shortcuts** to customize them.

| Action | Keys |
| --- | --- |
| Preferences | `Ctrl+,` |
| Add files | `Ctrl+O` |
| Previous / next page | `←` / `→` or `Backspace` / `Space` |
| Previous / next file | `Ctrl+↑` / `Ctrl+↓` |
| Previous / next file in Viewer or page in Reader | `PgUp` / `PgDn` |
| Fit / actual size | `0` / `1` |
| Exit Reader | `Esc` |
| Zoom / pan | Mouse wheel / drag |
| Fullscreen / slideshow | `F11` or `F` / `S` |
| Toggle Adjustments | `Ctrl+A` |
| Crop | `Ctrl+Shift+X`, drag a box, then `Enter` to apply or `Esc` to cancel |
| Undo / redo | `Ctrl+Z` / `Ctrl+Y` or `Ctrl+Shift+Z` |
| Save / save a copy | `Ctrl+S` / `Ctrl+Shift+S` |

## Formats

| Group | Formats |
| --- | --- |
| Built in | PNG/APNG, JPEG/JFIF, GIF, WebP, BMP/DIB, TIFF, TGA, ICO/CUR, PNM/PPM/PGM/PBM, QOI, DDS, EXR, HDR, farbfeld |
| Optional features | JPEG XL (`jxl`), AVIF, SVG (`svg`), PDF (`pdf`, via pdfium) |
| Albums | CBZ, ZIP, EPUB (images inside), CBR, RAR |
| Not included | HEIC/HEIF |

EXIF orientation is applied automatically. Animated GIF/WebP show their first
frame (animation playback is on the roadmap).

## PDF (and EPUB) notes

PDF rendering uses the `pdfium` dynamic library (optional `pdf` feature, on by
default). Lumo looks for it at:

1. the path in `$LUMO_PDFIUM`,
2. `pdfium.dll` / `libpdfium.so` next to the executable (or in a `lib/` folder
   next to it),
3. the system library path.

Fetch a prebuilt copy:

- Linux: `./install.sh --with-pdfium` (installs next to `lumo`), or
  `scripts/get-pdfium.sh` from a source checkout (downloads to
  `./lib/libpdfium.so`)
- Windows: `scripts/get-pdfium.ps1` (downloads `pdfium.dll`)

EPUBs are treated like CBZ: lumo lists the image files inside the container in
natural order (cover, pages…). Text-only EPUBs show an empty album.

## Desktop integration

<details>
<summary>Windows Explorer and Linux file managers</summary>

### Windows Explorer integration

The installer and MSI register right-click **"Open with lumo"** that receives
your whole multi-selection (`MultiSelectModel="Player"`), plus *Open with* /
Default Apps entries (Windows still asks you to confirm a default viewer).

For the **portable** zip, edit `windows/lumo-open.reg` to point to your executable, then double-click the registry file. Drag-and-drop onto the window also works anywhere, and
works with mixed selections (images + albums + PDFs).

### Linux desktop integration

`scripts/install-linux.sh` (bundled as `install.sh` in `lumo-linux-x64.zip`)
installs the binary, `linux/lumo.desktop` (`%U` passes every selected file)
and `linux/lumo.png` icon. For a manual per-user copy:

```
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/512x512/apps
install -m755 lumo ~/.local/bin/lumo
cp lumo.desktop ~/.local/share/applications/
cp lumo.png ~/.local/share/icons/hicolor/512x512/apps/lumo.png
update-desktop-database ~/.local/share/applications
```

</details>

## CLI

```
lumo img1.png img2.jpg comic.cbz scan.pdf     # one window, two files + two albums
```

## Build

With Rust and Cargo installed, run these commands from the repository root. Native Windows builds also require Visual Studio Build Tools.

```bash
cargo test --release --locked
cargo build --release --locked
```

The executable is in `target/release/`.

<details>
<summary>Cross-compile and package Windows builds</summary>

Cross-compile from Linux with [cargo-xwin](https://github.com/rust-cross/cargo-xwin):

```
cargo xwin build --release --target x86_64-pc-windows-msvc
```

Or, from Linux with the `x86_64-pc-windows-gnu` target:

```
cargo build --release --target x86_64-pc-windows-gnu
```

### Building the Windows installers

With `dist/lumo.exe` in place, the NSIS setup and the MSI are built by:

```
scripts/build-windows-installers.sh
```

It needs `makensis` (NSIS 3 with the `amd64-unicode` target) and `wixl`
(msitools), and writes `dist/lumo-setup-x64.exe` and `dist/lumo-x64.msi`.
Sources: `windows/installer.nsi` and `windows/lumo.wxs`. Both install
per-user into `%LOCALAPPDATA%\Programs\lumo` so the in-app updater keeps
working without elevation.

</details>

## License

[MIT](LICENSE) © 2026 alphaq0099. Icons by [Lucide](assets/lucide-LICENSE).

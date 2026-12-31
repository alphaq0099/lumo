<p align="center"><img src="assets/logo.png" width="84" alt=""></p>
<h1 align="center">lumo</h1>
<p align="center">An image viewer, photo editor and continuous comic reader for Windows and Linux.</p>
<p align="center"><a href="#install">Install</a> · <a href="#shortcuts">Shortcuts</a> · <a href="#formats">Formats</a> · <a href="#settings">Settings</a> · <a href="#build">Build</a></p>

![lumo 0.4.0 with the Library on the left and Adjustments on the right](assets/desktop.png)

## Getting started

Open a single photo or select several files together. Navigation stays within that selection. Drop more files into the window to add them, or choose **Open folder** to browse a whole directory.

| Task | Where to start |
| --- | --- |
| Browse photos | Open **Library** for folders, favorites and history. Use the filmstrip to jump between images. |
| Edit a photo | Open **Adjustments** for the RGB histogram, presets, light and color controls. Crop, rotate, sharpen or resize, then use **Compare** to check the original. |
| Read a comic | Open a comic archive or switch to **Reader** for a continuous vertical scroll. Adjust the page width and gap, jump through **Pages**, or press `Esc` to return to the viewer. |

**Keep the original.** Choose **Save a copy** to export your edits separately. For writable images, `Ctrl+S` overwrites the file and keeps a one-time backup. Export individual archive or PDF pages as copies.

## Install

[Download the latest published release](https://github.com/alphaq0099/lumo/releases/latest) or [build this branch](#build) for the 0.4.0 interface shown above.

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

## Shortcuts

| Action | Keys |
| --- | --- |
| Add files | `Ctrl+O` |
| Previous / next page | `←` / `→` or `Backspace` / `Space` |
| Previous / next file | `Ctrl+↑` / `Ctrl+↓` |
| Previous / next file in Viewer or page in Reader | `PgUp` / `PgDn` |
| Fit / actual size | `0` / `1` |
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

## Settings

Preferences live in `%APPDATA%\lumo\lumo.conf` on Windows and `~/.config/lumo/lumo.conf` on Linux.

**File → Files & startup** — reopen the last files when launched without
arguments (**off by default**) · JPEG save quality (1–100) · sort order for
opened files (selection order, name A→Z / Z→A natural so `img2` sorts before
`img10`, newest or oldest first).

**View → Appearance** — light theme · view background color (the area around
the image) · smooth (antialiased) vs pixelated scaling (pixelated keeps manga
text crisp at high zoom) · a big, soft zoom-percentage fades in at the bottom
of the image whenever you zoom, then disappears (its size is adjustable,
30–150 %).

**View → Window & fullscreen** — remember window size and position · start
in fullscreen · how long the bars stay up after the mouse moves · clean
switch (hides the window for the resize moment, masks the Windows ghosting)
· double-click toggles fullscreen · hide the mouse cursor after N idle
seconds.

**View → Slideshow timing** — advance every N seconds (0.5–120) · loop back
to the start · start/stop with `S` or the View menu, `Esc` stops.

**Tools → Reading** — mouse wheel turns pages (one notch = one page,
`Ctrl`+wheel still zooms) · zoom % per wheel notch · remember zoom between
pages · fit mode (whole image / fit width / fit height — width/height suit
tall comic pages) · autoscroll speed.

**Tools → Memory & cache** — low-memory mode · RAM cache size (32–2048 MB).

**About** lets you check for updates, disable automatic checks at launch, or install a Windows update and restart.

## Desktop integration

<details>
<summary>Windows Explorer and Linux file managers</summary>

### Windows Explorer integration

The installer and MSI register right-click **"Open with lumo"** that receives
your whole multi-selection (`MultiSelectModel="Player"`), plus *Open with* /
Default Apps entries (Windows still asks you to confirm a default viewer).

For the **portable** zip, double-click `windows/lumo-open.reg` and fix the exe
path inside it first. Drag-and-drop onto the window also works anywhere, and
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

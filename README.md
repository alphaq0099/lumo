<img src="assets/logo.png" width="112" alt="lumo logo">

# lumo

A fast, lightweight image viewer for **Windows and Linux** with a single-window,
selection-bounded navigation model, comic-album support and standard editing.

Built with Rust + egui. One dependency-free binary (~7 MB release, gl renderer),
starts instantly, ~130 MB RSS including the GL/X11 stack.

Licensed under the [MIT License](LICENSE).

```
cargo build --release
```

## Install

**Windows (recommended):** download `lumo-setup-x64.exe` from the
[latest release](https://github.com/alphaq0099/lumo/releases/latest) and run
it. It installs per-user into `%LOCALAPPDATA%\Programs\lumo` (no admin rights
needed), adds a Start Menu shortcut (Desktop shortcut optional), registers
lumo in *Open with* / Default Apps and adds right-click **Open with lumo**
that takes a whole multi-selection, and creates an uninstaller in
*Settings → Apps*.

- `lumo-x64.msi` — the same per-user install as an MSI package (for
  `msiexec /i lumo-x64.msi` or managed deployment).
- `lumo-windows-x64.zip` — portable build; extract anywhere writable and run
  `lumo.exe`.
- **Winget** — manifests are in `winget/alphaq0099/lumo/<version>/` and were
  submitted to the winget community repository
  ([microsoft/winget-pkgs#519066](https://github.com/microsoft/winget-pkgs/pull/519066)).
  Once accepted: `winget install alphaq0099.lumo`; before that you can install
  from the local manifest: `winget install --manifest winget\alphaq0099\lumo\0.3.9`.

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

**Updates:** the in-app updater replaces `lumo.exe` in place, so it works for
installer, MSI and portable copies alike (the per-user install folder is
always writable by you).

## Why "selection-bounded"?

Open five images from your file manager (multi-select → open, or drag the
selection onto the lumo window, or pass them on the command line) and you get
**one window** holding exactly those five files. `→`/`Space` steps through
*your selection* — nothing else in the folder is ever loaded. Opening a CBZ/CBR/
EPUB/PDF expands it into its pages and navigation walks the album; `PgUp`/`PgDn`
jump to the previous/next *file* in your selection.

## Formats

| Group | Formats |
| --- | --- |
| Built in | PNG/APNG, JPEG/JFIF, GIF, WebP, BMP/DIB, TIFF, TGA, ICO/CUR, PNM/PPM/PGM/PBM, QOI, DDS, EXR, HDR, farbfeld |
| Optional features | JPEG XL (`jxl`), AVIF, SVG (`svg`), PDF (`pdf`, via pdfium) |
| Albums | CBZ, ZIP, EPUB (images inside), CBR, RAR |
| Not included | HEIC/HEIF — needs a system `libheif`; see below |

EXIF orientation is applied automatically. Animated GIF/WebP show their first
frame (animation playback is on the roadmap).

## Keys

| Key | Action |
| --- | --- |
| `→` / `Space` | next page |
| `←` / `Backspace` | previous page |
| `PgUp` / `PgDn` | previous / next file in the selection |
| `Ctrl`+`→` / Ctrl+`←` | previous / next file |
| `Home` / `End` | first / last page of current file |
| Mouse wheel | zoom (anchored at cursor), drag to pan — *or* turn pages if you enable it in **Tools → Reading** (then `Ctrl`+wheel zooms) |
| `0` / `1` | fit to window / 100% |
| `+` / `-` (`=` / `-`) | zoom in / out |
| `Ctrl`+`O` | open files (appended to the current selection) |
| `Ctrl`+`R` / `Ctrl`+`L` | rotate right / left |
| `Ctrl`+`H` / `Ctrl`+`V` | flip horizontal / vertical |
| `Ctrl`+`X` | crop mode (drag a box, `Enter` to apply, `Esc` to cancel) |
| `B/W` button / `Ctrl`+`A` *panel* | grayscale, brightness/contrast/saturation panel, resize, sharpen |
| `Ctrl`+`Z` | undo (per page edit stack) |
| `Ctrl`+`S` | save — overwrites the original, keeps a one-time `.original.` backup |
| `Ctrl`+`Shift`+`S` | save as (PNG/JPEG/WebP/TIFF/BMP/TGA/QOI/…, JPEG quality is in **File → Files & startup**) |
| `Ctrl`+`C` | copy image to clipboard |
| `S` | slideshow — every page advances on a timer (interval and loop in **View → Slideshow timing**); `S` or `Esc` stops |
| hold `↓` / `↑` | autoscroll: the page scrolls steadily (speed in **Tools → Reading**; great with fit-width) |
| `F11` / `F` | fullscreen — image only: the bars hide and reappear for a moment when the mouse moves; `Esc` exits |

The toolbar mirrors the common actions: prev/next, a view-mode button that
shows the current zoom (`fit`, `1:1`, or a percentage — click to switch
between fit and 100%), rotate left/right, flip horizontal/vertical, crop,
undo, open and save. When the zoomed image is larger than the window,
overlay scrollbars appear at the right and bottom edges and can be dragged
to pan.

Pages extracted from archives/PDFs cannot be overwritten in place; `Ctrl+S`
refuses and points at `Save As`.

## Memory footprint

To keep RAM low, lumo releases the decoded pixel buffer as soon as a page is
uploaded to the GPU, and re-decodes it on demand when you edit, save, copy or
zoom in to full detail. While an image is shown small (fit mode in a normal
window) the GPU texture itself is a downscaled preview — the next power of two
covering the on-screen size — so a 4096×4096 photo costs ~1 MB of texture
instead of 67 MB. Zoom to 1:1 (or edit) and the full-resolution texture is
uploaded; zoom back out and the preview replaces it again. Multi-page
prefetching is bounded by the RAM-cache setting; **low-memory mode** drops
even the textures of pages you leave. After that work settles, the window is
truly idle — focused or not, it paints no frames and runs no background
decodes until you interact.

Release builds are shipped uncompressed (not UPX-packed): UPX saves disk space
but its stub expands the whole executable into private memory at launch, which
costs tens of MB of RAM on Windows.

## Settings (top-bar menus)

The top bar has a title row (logo, **lumo**, and the current file name, capped
at 40 characters with `...`), then the menu row **File · View · Edit ·
Adjustments · Tools · About**, and the slim icon strip below. Everything is
saved to the config file (`%APPDATA%\lumo\lumo.conf` on Windows,
`~/.config/lumo/lumo.conf` on Linux) and restored on the next launch.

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

**About** — version and license, "check for updates at launch" (on by
default), check for updates and install/restart controls. lumo quietly
asks GitHub whether a newer release exists; when one does, a **⬆ Install
update** button appears right in the status bar (no menu needed) — one click
downloads it with a progress bar, then **⟳ Restart to update** relaunches the
new version with your files still open. Nothing is downloaded until you
click. The same controls are in **About**, with an "Open the releases page"
shortcut if you prefer. The install replaces `lumo.exe` in place (the running exe is renamed to
`lumo.exe.old`, the new one written in its place — no admin rights, works
for installer, MSI and portable copies); the `.old` backup is cleaned up on
the next launch.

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

## HEIC/HEIF (roadmap)

Compile-time feature `heic` is reserved; HEIF containers are detected and fail
with a clear message. Full support arrives via optional `libheif` linkage — the
decode cache and preview pipeline are already in place.

## Windows Explorer integration

The installer and MSI register right-click **"Open with lumo"** that receives
your whole multi-selection (`MultiSelectModel="Player"`), plus *Open with* /
Default Apps entries (Windows still asks you to confirm a default viewer).

For the **portable** zip, double-click `windows/lumo-open.reg` and fix the exe
path inside it first. Drag-and-drop onto the window also works anywhere, and
works with mixed selections (images + albums + PDFs).

## Linux desktop integration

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

## CLI

```
lumo img1.png img2.jpg comic.cbz scan.pdf     # one window, two files + two albums
```

## Layout

```
src/
  main.rs     CLI, eframe bootstrap (glow renderer)
  app.rs      the viewer: nav, zoom/pan, crop, panels, texture cache
  doc.rs      Document/PageSource model + expansion, format table
  archive.rs  CBZ/ZIP/EPUB listing, RAR read, natural sort
  decode.rs   background decode worker, EXIF orientation, svg/jxl/avif sniffing
  edit.rs     edit ops + apply (rotate/flip/crop/resize/brightness/contrast/sat/sharpen)
  save.rs     save-as & overwrite-with-backup
  pdf.rs      pdfium bindings (optional)
```

## Build for Windows (cross or native)

On a Windows machine with Rust + VS Build Tools:

```
cargo build --release
```

Produces `target\release\lumo.exe`. Or cross-compile from Linux with
[cargo-xwin](https://github.com/rust-cross/cargo-xwin):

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

## Status / roadmap

Working: everything above. Roadmap: image animations (APNG/GIF/WebP),
re-redo (redo stack), drag-out-to-move-file, single-instance forwarding,
extended editor (red-eye, text/watermark, batch convert), HEIC via libheif.

## License

MIT — see [LICENSE](LICENSE). Copyright (c) 2026 alphaq0099.

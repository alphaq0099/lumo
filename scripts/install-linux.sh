#!/usr/bin/env bash
# Install or uninstall lumo on Linux from the extracted release zip or repo.
#
#   ./install.sh                    per-user install (no sudo)
#   ./install.sh --with-pdfium      also fetch libpdfium.so for PDF support
#   ./install.sh --system           install under /usr/local (uses sudo)
#   ./install.sh --uninstall        remove binary, desktop entry and icon
#
# The per-user install puts lumo in ~/.local/bin (or $XDG_BIN_HOME), the
# menu entry in ~/.local/share/applications and the icon in
# ~/.local/share/icons/hicolor/512x512/apps.  Settings in ~/.config/lumo are
# left alone on uninstall.
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
PDFIUM_REV="${LUMO_PDFIUM_REV:-chromium/8230}"

MODE="install"
SYSTEM=0
WITH_PDFIUM=0
NO_DESKTOP=0
SUDO=""

usage() {
    cat <<'EOF'
Install or uninstall lumo on Linux from the extracted release zip or repo.

Usage:
  ./install.sh                    per-user install (no sudo)
  ./install.sh --with-pdfium      also fetch libpdfium.so for PDF support
  ./install.sh --system           install under /usr/local (uses sudo)
  ./install.sh --uninstall        remove binary, desktop entry and icon

The per-user install puts lumo in ~/.local/bin (or $XDG_BIN_HOME), the
menu entry in ~/.local/share/applications and the icon in
~/.local/share/icons/hicolor/512x512/apps. Settings in ~/.config/lumo are
left alone on uninstall.

Options:
  --with-pdfium   also download libpdfium.so (PDF support) next to lumo
  --system        install system-wide under /usr/local (requires sudo)
  --no-desktop    skip the application menu entry and icon
  --uninstall     remove lumo, its menu entry and its icon
  -h, --help      show this help
EOF
}

while [ $# -gt 0 ]; do
    case "$1" in
        --with-pdfium) WITH_PDFIUM=1 ;;
        --system) SYSTEM=1 ;;
        --no-desktop) NO_DESKTOP=1 ;;
        --uninstall) MODE="uninstall" ;;
        -h|--help) usage; exit 0 ;;
        *) echo "Unknown option: $1" >&2; echo >&2; usage >&2; exit 2 ;;
    esac
    shift
done

# Locate the payload: next to this script (release zip), or in the repo tree.
if [ -x "$SCRIPT_DIR/lumo" ]; then
    SRC_LUMO="$SCRIPT_DIR/lumo"
    SRC_DESKTOP="$SCRIPT_DIR/lumo.desktop"
    SRC_ICON="$SCRIPT_DIR/lumo.png"
elif [ -x "$SCRIPT_DIR/../target/release/lumo" ]; then
    SRC_LUMO="$SCRIPT_DIR/../target/release/lumo"
    SRC_DESKTOP="$SCRIPT_DIR/../linux/lumo.desktop"
    SRC_ICON="$SCRIPT_DIR/../linux/lumo.png"
else
    SRC_LUMO="$SCRIPT_DIR/lumo"
    SRC_DESKTOP="$SCRIPT_DIR/lumo.desktop"
    SRC_ICON="$SCRIPT_DIR/lumo.png"
fi

if [ "$SYSTEM" -eq 1 ]; then
    PREFIX="/usr/local"
    DATA_DIR="$PREFIX/share"
    if [ "$(id -u)" -ne 0 ]; then
        if command -v sudo >/dev/null 2>&1; then
            SUDO="sudo"
        else
            echo "error: --system needs root (or sudo)" >&2
            exit 1
        fi
    fi
else
    PREFIX="$HOME/.local"
    DATA_DIR="${XDG_DATA_HOME:-$HOME/.local/share}"
fi

BIN_DIR="${XDG_BIN_HOME:-$PREFIX/bin}"
if [ "$SYSTEM" -eq 1 ]; then
    BIN_DIR="$PREFIX/bin"
fi
APP_DIR="$DATA_DIR/applications"
ICON_DIR="$DATA_DIR/icons/hicolor/512x512/apps"
DESKTOP_DST="$APP_DIR/lumo.desktop"
ICON_DST="$ICON_DIR/lumo.png"
BIN_DST="$BIN_DIR/lumo"
PDFIUM_DIR="$BIN_DIR/lib"
PDFIUM_DST="$PDFIUM_DIR/libpdfium.so"
SHARE_DIR="$DATA_DIR/lumo"
SELF_DST="$SHARE_DIR/install.sh"

run() {
    if [ -n "$SUDO" ]; then
        "$SUDO" "$@"
    else
        "$@"
    fi
}

refresh_desktop() {
    if command -v update-desktop-database >/dev/null 2>&1; then
        if [ -d "$APP_DIR" ]; then
            run update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
        fi
    fi
}

install_pdfium() {
    case "$(uname -m)" in
        x86_64) pdf_arch="linux-x64" ;;
        aarch64|arm64) pdf_arch="linux-arm64" ;;
        *) echo "error: unsupported architecture for pdfium: $(uname -m)" >&2; exit 1 ;;
    esac
    url="https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_REV}/pdfium-${pdf_arch}.tgz"
    tmp="$(mktemp -d)"
    trap 'rm -rf "$tmp"' EXIT
    echo "Downloading pdfium ($pdf_arch)…"
    if command -v curl >/dev/null 2>&1; then
        curl -fsSL "$url" -o "$tmp/pdfium.tgz"
    elif command -v wget >/dev/null 2>&1; then
        wget -qO "$tmp/pdfium.tgz" "$url"
    else
        echo "error: curl or wget is needed to download pdfium" >&2
        exit 1
    fi
    tar -xzf "$tmp/pdfium.tgz" -C "$tmp" lib/libpdfium.so
    if [ ! -f "$tmp/lib/libpdfium.so" ]; then
        echo "error: libpdfium.so was not found in the pdfium archive" >&2
        exit 1
    fi
    run mkdir -p "$PDFIUM_DIR"
    run install -m644 "$tmp/lib/libpdfium.so" "$PDFIUM_DST"
    echo "Installed PDF support: $PDFIUM_DST"
}

if [ "$MODE" = "uninstall" ]; then
    echo "Uninstalling lumo ($PREFIX)…"
    run rm -f "$BIN_DST" "$DESKTOP_DST" "$ICON_DST" "$PDFIUM_DST" "$SELF_DST"
    run rmdir "$PDFIUM_DIR" 2>/dev/null || true
    run rmdir "$SHARE_DIR" 2>/dev/null || true
    refresh_desktop
    echo "Done. Your settings in ~/.config/lumo were kept."
    exit 0
fi

for f in "$SRC_LUMO" "$SRC_DESKTOP" "$SRC_ICON"; do
    if [ ! -f "$f" ]; then
        echo "error: missing $f (run this script from the extracted lumo zip)" >&2
        exit 1
    fi
done

echo "Installing lumo ($PREFIX)…"
run mkdir -p "$BIN_DIR"
# Write a sibling temp file, then rename over the target: works even if a
# running lumo occupies the current executable (Linux ETXTBSY).
run install -m755 "$SRC_LUMO" "$BIN_DIR/.lumo.new"
run mv -f "$BIN_DIR/.lumo.new" "$BIN_DST"

# Keep a copy of this script so uninstall still works after the extracted
# zip folder is deleted.
run mkdir -p "$SHARE_DIR"
run install -m755 "${BASH_SOURCE[0]}" "$SELF_DST"

if [ "$NO_DESKTOP" -eq 0 ]; then
    run mkdir -p "$APP_DIR" "$ICON_DIR"
    run install -m644 "$SRC_ICON" "$ICON_DST"
    run install -m644 "$SRC_DESKTOP" "$DESKTOP_DST"
    refresh_desktop
fi

if [ "$WITH_PDFIUM" -eq 1 ]; then
    install_pdfium
fi

echo
echo "Installed: $BIN_DST"
if [ "$NO_DESKTOP" -eq 0 ]; then
    echo "Menu entry: $DESKTOP_DST"
fi
echo

if [ "$SYSTEM" -eq 0 ]; then
    case ":${PATH}:" in
        *":$BIN_DIR:"*) ;;
        *)
            echo "Note: $BIN_DIR is not in your PATH."
            echo "Add this to ~/.profile (or ~/.bashrc) and open a new terminal:"
            echo "  export PATH=\"$BIN_DIR:\$PATH\""
            echo
            ;;
    esac
fi

echo "Run 'lumo' or launch it from your application menu."
if [ "$SYSTEM" -eq 1 ]; then
    echo "Uninstall later with: \"$SELF_DST\" --uninstall --system"
else
    echo "Uninstall later with: \"$SELF_DST\" --uninstall"
fi

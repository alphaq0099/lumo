#!/usr/bin/env sh
# Download a prebuilt pdfium for lumo (Linux x86_64 or aarch64).
# Puts libpdfium.so into ./lib so lumo finds it next to the project root.
set -eu

PDFIUM_REV="${LUMO_PDFIUM_REV:-chromium/8230}"  # see https://github.com/bblanchon/pdfium-binaries
ARCH="$(uname -m)"
case "$ARCH" in
  x86_64) A="linux-x64" ;;
  aarch64) A="linux-arm64" ;;
  *) echo "Unsupported arch: $ARCH" >&2; exit 1 ;;
esac

URL="https://github.com/bblanchon/pdfium-binaries/releases/download/${PDFIUM_REV}/pdfium-${A}.tgz"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT

echo "Fetching $URL"
mkdir -p lib
curl -fsSL "$URL" -o "$TMP/pdfium.tgz"
tar -xzf "$TMP/pdfium.tgz" -C "$TMP" lib/libpdfium.so
install -m644 "$TMP/lib/libpdfium.so" ./lib/libpdfium.so
echo "Done: $(ls -lh ./lib/libpdfium.so)"

#!/usr/bin/env bash
# Build the Windows installers (NSIS setup exe + MSI) from an existing
# dist/lumo.exe. Requires: makensis, nsExec NSIS plugin, wixl (msitools).
set -euo pipefail
cd "$(dirname "$0")/.."

VERSION=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
FILEVERSION="${VERSION}.0"

if [ ! -f dist/lumo.exe ]; then
  echo "dist/lumo.exe not found — build/copy the Windows release binary first." >&2
  exit 1
fi

echo "Building NSIS installer for lumo ${VERSION}…"
makensis -V2 -DVERSION="${VERSION}" -DFILEVERSION="${FILEVERSION}" -DEXE_PATH="$PWD/dist/lumo.exe" -DOUT_PATH="$PWD/dist/lumo-setup-x64.exe" -DICON_PATH="$PWD/assets/logo.ico" windows/installer.nsi

echo "Building MSI for lumo ${VERSION}…"
wixl --arch x64 -D Version="${VERSION}" -o dist/lumo-x64.msi windows/lumo.wxs
# wixl leaves its extracted icon stream folder behind; keep the tree clean.
rm -rf Icon

ls -lh dist/lumo-setup-x64.exe dist/lumo-x64.msi

# Downloads a prebuilt pdfium for lumo (Windows x64) next to the exe.
$REV = if ($env:LUMO_PDFIUM_REV) { $env:LUMO_PDFIUM_REV } else { "chromium/8230" }
$ARCH = "win-x64"
$URL = "https://github.com/bblanchon/pdfium-binaries/releases/download/$REV/pdfium-$ARCH.tgz"

Write-Host "Fetching $URL"
$out = Join-Path $env:TEMP "pdfium.tgz"
Invoke-WebRequest -Uri $URL -OutFile $out

$extract = Join-Path $env:TEMP "pdfium-extract"
if (Test-Path $extract) { Remove-Item -Recurse -Force $extract }
New-Item -ItemType Directory -Force $extract | Out-Null
# tgz: use tar shipped with Win10+
tar -xzf $out -C $extract
if ($LASTEXITCODE -ne 0) {
    throw "Failed to extract $out"
}

$dest = Split-Path -Parent $PSScriptRoot   # project root
Copy-Item "$extract\bin\pdfium.dll" "$dest\pdfium.dll" -Force
Remove-Item -Recurse -Force $extract
Write-Host "Done: $dest\pdfium.dll"

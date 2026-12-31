# Compila el .exe portable de Windows y lo deja en la carpeta principal, con el nombre de la release.
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$version = (Get-Content "$root\app\src-tauri\tauri.conf.json" -Raw -Encoding UTF8 | ConvertFrom-Json).version
# Google Drive marca carpetas como solo lectura y Trunk no puede reemplazarlas (`app/dist` es generada).
if (Test-Path "$root\app\dist") {
  Get-ChildItem "$root\app\dist" -Directory -Recurse -Force |
    ForEach-Object { $_.Attributes = $_.Attributes -band -bnot [IO.FileAttributes]::ReadOnly }
}
Push-Location "$root\app\src-tauri"
try {
  cargo tauri build --no-bundle
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally { Pop-Location }
$portable = "$root\Notable_${version}_x64-portable.exe"
Copy-Item "$root\target\release\notable-app.exe" $portable -Force
"Listo: $portable"

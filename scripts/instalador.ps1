# Crea el instalador en target\instalador\release\bundle\nsis. No instala nada.
# La primera vez descarga NSIS, el creador de instaladores que usa Tauri, dentro de target.
$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$cargo = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$env:PATH += ";$cargo\bin"
# Sin rutas de este PC dentro del programa, y sin pedir el Visual C++ de Microsoft a quien lo instale.
$env:CARGO_ENCODED_RUSTFLAGS = @("--remap-path-prefix=$raiz=fastify", "--remap-path-prefix=$cargo=cargo", '-Ctarget-feature=+crt-static') -join [char]0x1f
# Lo mismo para el codigo en C, que apunta sus rutas largas o cortas.
$corta = (New-Object -ComObject Scripting.FileSystemObject).GetFolder($cargo).ShortPath
$env:CFLAGS = "/d1trimfile:$cargo\ /d1trimfile:$corta\"
$env:CARGO_TARGET_DIR = Join-Path $raiz 'target\instalador'

# PowerShell 5 toma por error cualquier aviso de un programa: solo vale su codigo de salida.
function Invoke-Paso([scriptblock]$paso) { $ErrorActionPreference = 'Continue'; & $paso; if ($LASTEXITCODE -ne 0) { throw "Ha fallado: $paso" } }
Push-Location $raiz
try {
  & (Join-Path $PSScriptRoot 'preparar.ps1')
  & (Join-Path $PSScriptRoot 'oido.ps1')
  if (-not (Test-Path 'ui\node_modules\@tauri-apps\cli')) { Invoke-Paso { npm.cmd --prefix ui ci --no-fund --no-audit } }
  Invoke-Paso { npm.cmd --prefix ui run build --silent }
  Invoke-Paso { & 'ui\node_modules\.bin\tauri.cmd' build --config src-tauri\instalador.json --features instalada --bundles nsis }
  Get-ChildItem "$env:CARGO_TARGET_DIR\release\bundle\nsis\*.exe" | ForEach-Object { "$($_.FullName)  $([math]::Round($_.Length / 1MB)) MB" }
} finally { Pop-Location }

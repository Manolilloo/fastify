# Compila el oido de las letras y lo deja en herramientas\oido. Solo vuelve a hacerlo si algo ha cambiado.
# whisper.cpp se trae de su repositorio oficial por su commit: git comprueba que es exactamente ese.
# Hace falta Visual Studio 2022 Build Tools, que ya pide Rust, con su CMake.
$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$commit = '96ec4d9823e9d0211944172da35f9f29134af990' # v1.9.6
$fuente = Join-Path $raiz 'herramientas\whisper.cpp'
$destino = Join-Path $raiz 'herramientas\oido'
$obra = Join-Path $raiz 'target\oido'

# PowerShell 5 toma por error cualquier aviso de un programa: solo vale su codigo de salida.
function Invoke-Paso([scriptblock]$paso) { $ErrorActionPreference = 'Continue'; & $paso; if ($LASTEXITCODE -ne 0) { throw "Ha fallado: $paso" } }

$huella = $commit + ((Get-FileHash "$raiz\oido\oido.cpp", "$raiz\oido\CMakeLists.txt").Hash -join '')
$marca = Join-Path $destino '.huella'
if ((Test-Path $marca) -and ((Get-Content $marca -Raw).Trim() -eq $huella)) { 'oido: ya esta'; return }

if (-not (Test-Path "$fuente\.git")) {
  New-Item -ItemType Directory -Force $fuente | Out-Null
  Invoke-Paso { git -C $fuente init -q }
  Invoke-Paso { git -C $fuente remote add origin https://github.com/ggml-org/whisper.cpp.git }
}
if ((git -C $fuente rev-parse -q --verify HEAD) -ne $commit) {
  Invoke-Paso { git -C $fuente fetch -q --depth 1 origin $commit }
  Invoke-Paso { git -C $fuente checkout -q --force $commit }
}

$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -products * -latest -property installationPath
if (-not $vs) { throw 'Falta Visual Studio 2022 Build Tools' }
$cmake = Join-Path $vs 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
if (-not (Test-Path $cmake)) { throw 'A Visual Studio Build Tools le falta CMake' }
Invoke-Paso { & $cmake -S "$raiz\oido" -B $obra -A x64 "-DWHISPER=$($fuente -replace '\\','/')" | Out-Null }
Invoke-Paso { & $cmake --build $obra --config Release --target fastify-oido --parallel 8 | Out-Null }
New-Item -ItemType Directory -Force $destino | Out-Null
Copy-Item "$obra\Release\fastify-oido.exe" $destino -Force
Set-Content $marca $huella -Encoding ascii
"oido: listo, $([math]::Round((Get-Item "$destino\fastify-oido.exe").Length / 1MB, 1)) MB"

# Compila el oido fino ("Maxima precision") y lo deja con sus dos dll de Microsoft en target\voz\sale. No hace falta para usar la app:
# ella baja las piezas ya hechas de la version maxima-precision-1 de GitHub. Las suyas llevan la huella en voz\piezas.json.
# Los dos paquetes se traen de NuGet, el almacen de Microsoft, y se comprueba su huella.
# Hace falta Visual Studio 2022 Build Tools, que ya pide Rust, con su CMake.
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$obra = Join-Path $raiz 'target\voz'
$paquetes = @(
  @('ort', 'microsoft.ml.onnxruntime.directml', '1.24.4', '57e9f11b73437bef7a309496135d4c1f96b1a8e9ddba60013fa27bfc1d788681'),
  @('dml', 'microsoft.ai.directml', '1.15.4', '4e7cb7ddce8cf837a7a75dc029209b520ca0101470fcdf275c1f49736a3615b9'))

# PowerShell 5 toma por error cualquier aviso de un programa: solo vale su codigo de salida.
function Invoke-Paso([scriptblock]$paso) { $ErrorActionPreference = 'Continue'; & $paso; if ($LASTEXITCODE -ne 0) { throw "Ha fallado: $paso" } }

New-Item -ItemType Directory -Force "$obra\nuget", "$obra\sale" | Out-Null
foreach ($p in $paquetes) {
  $zip = "$obra\nuget\$($p[0]).zip"
  if (-not (Test-Path $zip)) { Invoke-WebRequest "https://api.nuget.org/v3-flatcontainer/$($p[1])/$($p[2])/$($p[1]).$($p[2]).nupkg" -OutFile $zip -UseBasicParsing }
  if ((Get-FileHash $zip).Hash -ne $p[3]) { Remove-Item $zip; throw "$($p[1]) no es el que se esperaba" }
  if (-not (Test-Path "$obra\nuget\$($p[0])")) { Expand-Archive $zip "$obra\nuget\$($p[0])" }
}

$vs = & "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe" -products * -latest -property installationPath
if (-not $vs) { throw 'Falta Visual Studio 2022 Build Tools' }
$cmake = Join-Path $vs 'Common7\IDE\CommonExtensions\Microsoft\CMake\CMake\bin\cmake.exe'
if (-not (Test-Path $cmake)) { throw 'A Visual Studio Build Tools le falta CMake' }
Invoke-Paso { & $cmake -S "$raiz\voz" -B "$obra\obra" -A x64 "-DNUGET=$("$obra\nuget" -replace '\\','/')" | Out-Null }
Invoke-Paso { & $cmake --build "$obra\obra" --config Release --target fastify-voz --parallel 8 | Out-Null }
Copy-Item "$obra\obra\Release\fastify-voz.exe", "$obra\nuget\ort\runtimes\win-x64\native\onnxruntime.dll", "$obra\nuget\dml\bin\x64-win\DirectML.dll" "$obra\sale" -Force
Get-ChildItem "$obra\sale" | ForEach-Object { "$($_.Name)  $($_.Length)" }

# Prepara los archivos de una version en target\publicar: el instalador, su ficha firmada y las huellas.
# No publica nada. Al publicarla en GitHub van todos juntos con la etiqueta v<version>.
# Antes: subir la version en Cargo.toml y contar los cambios en ui\src\novedades.json.
$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$version = [regex]::Match([IO.File]::ReadAllText("$raiz\Cargo.toml"), '(?m)^version = "([^"]+)"').Groups[1].Value
$novedades = [IO.File]::ReadAllText("$raiz\ui\src\novedades.json") | ConvertFrom-Json
if (@($novedades)[0].version -ne $version) { throw "ui\src\novedades.json no cuenta la $version" }
if (-not [IO.File]::ReadAllText("$raiz\src-tauri\firma.pub").Trim()) { throw 'Falta la clave de firma. Se crea con: scripts\firma.ps1 -Crear' }
& (Join-Path $PSScriptRoot 'instalador.ps1')
$hecho = "$raiz\target\instalador\release\bundle\nsis\Fastify_${version}_x64-setup.exe"
if (-not (Test-Path $hecho)) { throw "No esta $hecho" }
$salida = "$raiz\target\publicar"
New-Item -ItemType Directory -Force $salida | Out-Null
Copy-Item $hecho "$salida\Fastify-Setup.exe" -Force
$archivo = Get-Item "$salida\Fastify-Setup.exe"
$ficha = [ordered]@{ version = $version; size = $archivo.Length; sha256 = (Get-FileHash $archivo.FullName).Hash.ToLower() } | ConvertTo-Json
[IO.File]::WriteAllText("$salida\fastify.json", $ficha)
& (Join-Path $PSScriptRoot 'firma.ps1') -Archivo "$salida\fastify.json"
'Fastify-Setup.exe', 'fastify.json', 'fastify.json.sig' | ForEach-Object { "$((Get-FileHash "$salida\$_").Hash.ToLower())  $_" } | Set-Content "$salida\SHA256SUMS.txt" -Encoding ascii
"Fastify $version"; Get-Content "$salida\SHA256SUMS.txt"

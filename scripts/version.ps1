# Prepara los archivos de una version en target\publicar: el instalador de Windows, el APK de Android, sus fichas firmadas y las huellas.
# Van siempre los dos: las apps miran la ultima publicada, y si falta el suyo no se actualizan.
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

# Android. Las variables de las copias de prueba, fuera: esta es la que se reparte.
Remove-Item Env:FASTIFY_MIRA, Env:FASTIFY_PRUEBA_ORIGEN, Env:FASTIFY_PRUEBA_CLAVE -ErrorAction SilentlyContinue
$apk = "$raiz\movil\gen\android\app\build\outputs\apk\arm64\release\app-arm64-release.apk"
if (Test-Path $apk) { Remove-Item $apk }
& "$env:ProgramFiles\Git\bin\bash.exe" "$raiz\movil\compila.sh" arm64 final
if (-not (Test-Path $apk)) { throw "No esta $apk (sin la llave de firma sale con otro nombre)" }
Copy-Item $apk "$salida\Fastify-Android.apk" -Force

foreach ($p in @(@('fastify.json', $archivo), @('fastify-android.json', (Get-Item "$salida\Fastify-Android.apk")))) {
  $ficha = [ordered]@{ version = $version; size = $p[1].Length; sha256 = (Get-FileHash $p[1].FullName).Hash.ToLower() } | ConvertTo-Json
  [IO.File]::WriteAllText("$salida\$($p[0])", $ficha)
  & (Join-Path $PSScriptRoot 'firma.ps1') -Archivo "$salida\$($p[0])"
}
'Fastify-Setup.exe', 'Fastify-Android.apk', 'fastify.json', 'fastify.json.sig', 'fastify-android.json', 'fastify-android.json.sig' | ForEach-Object { "$((Get-FileHash "$salida\$_").Hash.ToLower())  $_" } | Set-Content "$salida\SHA256SUMS.txt" -Encoding ascii
"Fastify $version"; Get-Content "$salida\SHA256SUMS.txt"
# Lo que deja compilar ocupa decenas de gigas: con los archivos ya hechos, fuera.
& (Join-Path $PSScriptRoot 'limpiar.ps1')

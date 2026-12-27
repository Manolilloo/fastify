# Descarga yt-dlp y libmpv dentro del proyecto y comprueba su huella SHA-256.
# yt-dlp: GitHub oficial. libmpv: compilacion LGPL de zhongfly, enlazada desde mpv.io/installation.
param([string]$Destino = (Join-Path $PSScriptRoot '..\herramientas'))
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12

$piezas = @(
  @{ nombre = 'yt-dlp'; archivo = 'yt-dlp_win.zip'
     url = 'https://github.com/yt-dlp/yt-dlp/releases/download/2026.12.12/yt-dlp_win.zip'
     sha = '838224680e56894d2873fad6441c29a6f52641d96f7ecfd03dd3c799be53a9d7' },
  @{ nombre = 'libmpv'; archivo = 'mpv-dev-lgpl.7z'
     url = 'https://github.com/zhongfly/mpv-winbuild/releases/download/2026-12-26-b7b815eabe/mpv-dev-lgpl-x86_64-20261226-git-b7b815eabe.7z'
     sha = '9919897592937602b174658177b70ed88b73a6a713ea44fcf805cb611222b18c' }
)

New-Item -ItemType Directory -Force $Destino | Out-Null
$Destino = (Resolve-Path $Destino).Path
foreach ($p in $piezas) {
  $carpeta = Join-Path $Destino $p.nombre
  $marca = Join-Path $carpeta '.huella'
  if ((Test-Path $marca) -and ((Get-Content $marca -Raw).Trim() -eq $p.sha)) { "$($p.nombre): ya esta"; continue }
  $tmp = Join-Path $Destino $p.archivo
  Invoke-WebRequest $p.url -OutFile $tmp -UseBasicParsing
  $real = (Get-FileHash $tmp -Algorithm SHA256).Hash.ToLower()
  if ($real -ne $p.sha) { Remove-Item $tmp; throw "$($p.nombre): la huella no coincide ($real)" }
  if (Test-Path $carpeta) { Remove-Item $carpeta -Recurse -Force }
  New-Item -ItemType Directory -Force $carpeta | Out-Null
  & "$env:SystemRoot\System32\tar.exe" -xf $tmp -C $carpeta
  if ($LASTEXITCODE -ne 0) { throw "$($p.nombre): no se ha podido descomprimir" }
  Remove-Item $tmp
  Set-Content $marca $p.sha -Encoding ascii
  "$($p.nombre): listo, huella correcta"
}

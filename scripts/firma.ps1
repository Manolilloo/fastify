# Firma de las versiones: sin ella, las apps instaladas no aceptan ninguna actualizacion.
# La clave privada vive fuera del proyecto y nunca se sube: %USERPROFILE%\.fastify\firma.key
# Guarda una copia en otro sitio: si se pierde, no se pueden publicar mas actualizaciones.
#   firma.ps1 -Crear          crea la clave si no existe y deja su parte publica en src-tauri\firma.pub
#   firma.ps1 -Archivo RUTA   deja la firma en RUTA.sig
param([switch]$Crear, [string]$Archivo)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Core
$ruta = "$env:USERPROFILE\.fastify\firma.key"
$formato = [Security.Cryptography.CngKeyBlobFormat]
if ($Crear -and -not (Test-Path $ruta)) {
  New-Item -ItemType Directory -Force (Split-Path $ruta) | Out-Null
  $p = New-Object Security.Cryptography.CngKeyCreationParameters
  $p.ExportPolicy = 'AllowPlaintextExport'
  # NullString: sin nombre, la clave solo existe en el archivo. Con $null, Windows la guardaria tambien en su almacen.
  $nueva = [Security.Cryptography.CngKey]::Create([Security.Cryptography.CngAlgorithm]::ECDsaP256, [NullString]::Value, $p)
  [IO.File]::WriteAllText($ruta, [Convert]::ToBase64String($nueva.Export($formato::EccPrivateBlob)))
  & icacls.exe $ruta /inheritance:r /grant:r "*$([Security.Principal.WindowsIdentity]::GetCurrent().User.Value):F" | Out-Null
}
if (-not (Test-Path $ruta)) { throw "Falta la clave de firma. Se crea con: scripts\firma.ps1 -Crear" }
$clave = [Security.Cryptography.CngKey]::Import([Convert]::FromBase64String([IO.File]::ReadAllText($ruta)), $formato::EccPrivateBlob)
if ($Crear) {
  $publica = ($clave.Export($formato::EccPublicBlob)[8..71] | ForEach-Object { '{0:x2}' -f $_ }) -join ''
  [IO.File]::WriteAllText((Join-Path $PSScriptRoot '..\src-tauri\firma.pub'), $publica)
  "Clave lista en $ruta. Guarda una copia."
}
if ($Archivo) {
  $dsa = New-Object Security.Cryptography.ECDsaCng $clave
  $dsa.HashAlgorithm = [Security.Cryptography.CngAlgorithm]::Sha256
  [IO.File]::WriteAllBytes("$Archivo.sig", $dsa.SignData([IO.File]::ReadAllBytes($Archivo)))
}

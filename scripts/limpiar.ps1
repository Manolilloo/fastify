# Borra lo que dejan las compilaciones y las pruebas: se rehace solo la proxima vez. version.ps1 lo llama al acabar.
# No toca target\publicar (lo que se publica), target\oido (el motor de la letra), datos ni herramientas.
# -Mirar: solo dice lo que ocupa.
param([switch]$Mirar)
$ErrorActionPreference = 'Stop'
$raiz = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$quedan = 'publicar', 'oido'
$fuera = @(Get-ChildItem "$raiz\target" -Force -ErrorAction SilentlyContinue | Where-Object { $quedan -notcontains $_.Name })
$fuera += @('movil\gen\android\app\build', 'movil\gen\android\build', 'movil\gen\android\.gradle', 'ui\dist-movil') | ForEach-Object { Get-Item "$raiz\$_" -Force -ErrorAction SilentlyContinue }
$antes = (Get-PSDrive $raiz.Substring(0, 1)).Free
foreach ($f in $fuera) {
  if (-not $f.FullName.StartsWith("$raiz\")) { throw "Fuera del proyecto: $($f.FullName)" }
  if ($Mirar) { $f.FullName; continue }
  # cmd borra miles de archivos mucho antes que Remove-Item. Lo que este en uso se queda.
  if ($f.PSIsContainer) { cmd /c rd /s /q "$($f.FullName)" } else { Remove-Item $f.FullName -Force -ErrorAction SilentlyContinue }
}
if (-not $Mirar) { 'Liberados {0:N1} GB' -f (((Get-PSDrive $raiz.Substring(0, 1)).Free - $antes) / 1GB) }

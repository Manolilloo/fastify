# Lo que Windows ve de la app en «sonando ahora», y manda pausa, siguiente y reproducir como lo harian las teclas.
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager, Windows.Media.Control, ContentType = WindowsRuntime]
$as = ([System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object { $_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -eq 'IAsyncOperation`1' })[0]
function Await($op, $type) { $t = $as.MakeGenericMethod($type).Invoke($null, @($op)); $null = $t.Wait(5000); $t.Result }
$m = Await ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager]::RequestAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionManager])
$s = $m.GetSessions() | Where-Object SourceAppUserModelId -like '*reproductor*' | Select-Object -First 1
if (-not $s) { 'Windows no ve la app'; exit 1 }
function Show($what) {
  Start-Sleep -Milliseconds 700
  $p = Await ($s.TryGetMediaPropertiesAsync()) ([Windows.Media.Control.GlobalSystemMediaTransportControlsSessionMediaProperties])
  '{0}: {1} - {2} | {3} | portada: {4}' -f $what, $p.Title, $p.Artist, $s.GetPlaybackInfo().PlaybackStatus, [bool]$p.Thumbnail
}
Show 'al empezar'
$null = Await ($s.TryPauseAsync()) ([bool]); Show 'pausa'
$null = Await ($s.TryPlayAsync()) ([bool]); Show 'reproducir'
$null = Await ($s.TrySkipPreviousAsync()) ([bool]); $null = Await ($s.TrySkipPreviousAsync()) ([bool]); Show 'anterior'

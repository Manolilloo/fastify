# Memoria privada y CPU de la app sumando sus procesos de WebView2. Uso: medir.ps1 [segundos] [-Id proceso]
# Sin -Id cuenta todas las copias abiertas.
param([int]$Segundos = 20, [int]$Id = 0)
function Get-Family {
  $all = Get-CimInstance Win32_Process -Property ProcessId, ParentProcessId, Name
  $ids = @($all | Where-Object { if ($Id) { $_.ProcessId -eq $Id } else { $_.Name -eq 'reproductor.exe' } } | ForEach-Object ProcessId)
  do { $n = $ids.Count; $ids += @($all | Where-Object { $_.ParentProcessId -in $ids -and $_.ProcessId -notin $ids } | ForEach-Object ProcessId) } while ($ids.Count -gt $n)
  $ids
}
function Get-Cpu($ids) { ($ids | ForEach-Object { (Get-Process -Id $_ -ErrorAction SilentlyContinue).TotalProcessorTime.TotalSeconds } | Measure-Object -Sum).Sum }
$ids = Get-Family
$a = Get-Cpu $ids; $t = Get-Date
Start-Sleep $Segundos
$cpu = ((Get-Cpu $ids) - $a) / ((Get-Date) - $t).TotalSeconds * 100
$mem = Get-CimInstance Win32_PerfFormattedData_PerfProc_Process | Where-Object { $_.IDProcess -in $ids }
$mem | Sort-Object WorkingSetPrivate -Descending | ForEach-Object { '{0,-28} {1,6:N1} MB' -f $_.Name, ($_.WorkingSetPrivate / 1MB) }
'Total: {0:N0} MB en {1} procesos, {2:N2} % de un nucleo' -f (($mem | Measure-Object WorkingSetPrivate -Sum).Sum / 1MB), $ids.Count, $cpu

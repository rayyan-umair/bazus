<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 21
  A scheduled job keeps failing
  Schedules a program that ends with "file not found".

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 21 -OnATestMachine:$OnATestMachine

$name = 'Bazus Lab Job'
$log = 'Microsoft-Windows-TaskScheduler/Operational'
# Windows ships with this log switched off.
$wasOn = (Get-WinEvent -ListLog $log).IsEnabled
try {
    wevtutil set-log $log /enabled:true
    # The same number Windows shows as 2147942402: file not found.
    $action = New-ScheduledTaskAction -Execute 'cmd.exe' -Argument '/c exit -2147024894'
    Register-ScheduledTask -TaskName $name -Action $action -Force | Out-Null
    1..3 | ForEach-Object {
        Start-ScheduledTask -TaskName $name
        Start-Sleep -Seconds 15
    }
    Wait-ForBazus 'to read the event log' -Minutes 1
    Show-Verdict
}
finally {
    Unregister-ScheduledTask -TaskName $name -Confirm:$false -ErrorAction SilentlyContinue
    if (-not $wasOn) { wevtutil set-log $log /enabled:false }
}

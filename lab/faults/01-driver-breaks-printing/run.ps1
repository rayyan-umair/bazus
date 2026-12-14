<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 01
  A change breaks a service
  Uses a small service of its own, so your printer is safe.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 1 -OnATestMachine:$OnATestMachine

$name = 'Bazus Lab Widget'
try {
    # The "change": an app whose name is related to the service appears.
    Set-LabApp -Name $name -Version '2.0'
    Wait-ForBazus 'to notice the new app' -Minutes 3

    New-LabService -Name $name
    1..4 | ForEach-Object {
        Start-Service $name
        Start-Sleep -Seconds 3
        Stop-LabServiceViolently -Name $name
        Start-Sleep -Seconds 20
    }
    Wait-ForBazus 'to read the event log' -Minutes 1
    Show-Verdict
}
finally {
    Remove-LabService -Name $name
    Remove-LabApp -Name $name
}

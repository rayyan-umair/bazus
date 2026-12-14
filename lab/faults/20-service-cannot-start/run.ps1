<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 20
  A service points at a missing file
  Registers a service, then changes its path to nowhere.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 20 -OnATestMachine:$OnATestMachine

$name = 'Bazus Lab Broken Service'
try {
    New-LabService -Name $name
    Wait-ForBazus 'to learn about the service' -Minutes 3
    sc.exe config $name binPath= 'C:\Nowhere\gone.exe' | Out-Null
    Wait-ForBazus 'to notice the new path' -Minutes 3
    1..3 | ForEach-Object {
        Start-Service $name -ErrorAction SilentlyContinue
        Start-Sleep -Seconds 10
    }
    Wait-ForBazus 'to read the event log' -Minutes 1
    Show-Verdict
}
finally { Remove-LabService -Name $name }

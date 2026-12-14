<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 02
  A service crashes over and over
  Same small service, but it has been around for days.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 2 -OnATestMachine:$OnATestMachine

$name = 'Bazus Lab Stumbler'
# A brand-new service is itself a change, and Bazus would rightly suspect it.
# So this test takes two visits: one to create it, one after it is old news.
$born = Join-Path $env:ProgramData 'bazus-lab-stumbler.txt'
if (-not (Get-Service $name -ErrorAction SilentlyContinue)) {
    New-LabService -Name $name
    Get-Date -Format o | Set-Content $born
    Write-Host 'The service is ready. Run this script again in four days.'
    return
}
if (((Get-Date) - [datetime](Get-Content $born)).TotalDays -lt 3.5) { throw 'Too early. Come back when it is four days old.' }
try {
    1..5 | ForEach-Object {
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
    Remove-Item $born -ErrorAction SilentlyContinue
}

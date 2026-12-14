<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 13
  A process never closes what it opens
  Opens 400 event handles a minute for 75 minutes.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 13 -OnATestMachine:$OnATestMachine

Start-LabPowerShell @'
$kept = [Collections.Generic.List[object]]::new()
1..75 | ForEach-Object {
    1..400 | ForEach-Object { $kept.Add([Threading.EventWaitHandle]::new($false, 'ManualReset')) }
    Start-Sleep -Seconds 60
}
'@ -Wait
Wait-ForBazus 'to finish the story' -Minutes 1
Show-Verdict

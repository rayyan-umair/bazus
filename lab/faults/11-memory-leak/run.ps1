<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 11
  An app leaks memory
  Takes 40 MB a minute for 75 minutes. Needs 4 GB to spare.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 11 -OnATestMachine:$OnATestMachine

Start-LabPowerShell @'
$kept = [Collections.Generic.List[byte[]]]::new()
1..75 | ForEach-Object {
    $block = New-Object byte[] 40MB
    # Touch every page. Memory that is only reserved does not count.
    for ($i = 0; $i -lt $block.Length; $i += 4096) { $block[$i] = 1 }
    $kept.Add($block)
    Start-Sleep -Seconds 60
}
'@ -Wait
Wait-ForBazus 'to finish the story' -Minutes 1
Show-Verdict

<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 10
  One process takes the whole processor
  Counts to infinity on every core for seven minutes.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 10 -OnATestMachine:$OnATestMachine

$program = @'
$until = (Get-Date).AddMinutes(7)
$work = { param($until) while ((Get-Date) -lt $until) { [Math]::Sqrt(2) | Out-Null } }
$pool = [RunspaceFactory]::CreateRunspacePool(1, [Environment]::ProcessorCount)
$pool.Open()
$all = 1..[Environment]::ProcessorCount | ForEach-Object {
    $shell = [PowerShell]::Create().AddScript($work).AddArgument($until)
    $shell.RunspacePool = $pool
    @{ Shell = $shell; Handle = $shell.BeginInvoke() }
}
$all | ForEach-Object { $_.Shell.EndInvoke($_.Handle) }
'@
# One separate process, so that there is exactly one culprit to find.
Start-LabPowerShell $program -Wait
Wait-ForBazus 'to finish the story' -Minutes 1
Show-Verdict

<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 17
  A disk starts to die
  Writes the log entries a dying disk causes. Nothing is harmed.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 17 -OnATestMachine:$OnATestMachine

if ($PSVersionTable.PSEdition -ne 'Desktop') { throw 'Write-EventLog needs Windows PowerShell 5.1.' }
1..3 | ForEach-Object {
    Write-EventLog -LogName System -Source disk -EventId 7 -EntryType Error -Message 'Bazus lab: this is a test.'
    Start-Sleep -Seconds 5
}
Wait-ForBazus 'to read the event log' -Minutes 1
Show-Verdict
Write-Host 'These entries stay in the System log. Bazus will warn about them until they are 14 days old.'

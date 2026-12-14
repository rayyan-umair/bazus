<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 24
  A wrong DNS server
  Points DNS at an address reserved for documentation.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 24 -OnATestMachine:$OnATestMachine

$adapter = Get-NetAdapter -Physical | Where-Object Status -eq 'Up' | Select-Object -First 1
if (-not $adapter) { throw 'No active network adapter found.' }
try {
    Set-DnsClientServerAddress -InterfaceIndex $adapter.ifIndex -ServerAddresses '192.0.2.1'
    Clear-DnsClientCache
    Wait-ForBazus 'to notice the new setting' -Minutes 3
    foreach ($site in 'mail.example.com', 'www.example.org', 'www.example.net', 'cdn.example.com', 'a.example.com', 'b.example.org') {
        Resolve-DnsName $site -ErrorAction SilentlyContinue | Out-Null
        Start-Sleep -Seconds 15
    }
    Wait-ForBazus 'to read the event log' -Minutes 1
    Show-Verdict
}
finally {
    # Back to automatic. If this PC used a fixed address, set it again by hand.
    Set-DnsClientServerAddress -InterfaceIndex $adapter.ifIndex -ResetServerAddresses
    Clear-DnsClientCache
}

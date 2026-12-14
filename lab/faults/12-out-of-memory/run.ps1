<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 12
  The PC runs out of memory
  Fills memory to 95% for six minutes. Close everything first.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 12 -OnATestMachine:$OnATestMachine

Start-LabPowerShell @'
$kept = [Collections.Generic.List[byte[]]]::new()
$until = (Get-Date).AddMinutes(7)
while ((Get-Date) -lt $until) {
    $os = Get-CimInstance Win32_OperatingSystem
    if (1 - $os.FreePhysicalMemory / $os.TotalVisibleMemorySize -lt 0.95) {
        $block = New-Object byte[] 128MB
        for ($i = 0; $i -lt $block.Length; $i += 4096) { $block[$i] = 1 }
        $kept.Add($block)
    }
    else {
        # Keep using it, or Windows moves it to the disk and memory looks free.
        foreach ($block in $kept) { for ($i = 0; $i -lt $block.Length; $i += 65536) { $block[$i]++ } }
        Start-Sleep -Milliseconds 500
    }
}
'@ -Wait
Wait-ForBazus 'to finish the story' -Minutes 1
Show-Verdict

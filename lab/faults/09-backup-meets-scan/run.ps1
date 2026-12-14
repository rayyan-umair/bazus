<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 09
  Two jobs fight over one disk
  Writes and flushes files in two processes for four minutes.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 9 -OnATestMachine:$OnATestMachine

$job = {
    param($file)
    $block = New-Object byte[] 16MB
    $until = (Get-Date).AddMinutes(4)
    while ((Get-Date) -lt $until) {
        # WriteThrough skips the cache, so the disk really has to work.
        $stream = [IO.FileStream]::new($file, 'Create', 'Write', 'None', 1MB, 'WriteThrough')
        1..32 | ForEach-Object { $stream.Write($block, 0, $block.Length) }
        $stream.Dispose()
    }
}
$files = 1..2 | ForEach-Object { Join-Path $env:TEMP "bazus-lab-$_.bin" }
try {
    $running = $files | ForEach-Object { Start-Job -ScriptBlock $job -ArgumentList $_ }
    $running | Wait-Job | Out-Null
    Wait-ForBazus 'to finish the story' -Minutes 1
    Show-Verdict
}
finally {
    Get-Job | Remove-Job -Force
    $files | Remove-Item -ErrorAction SilentlyContinue
}

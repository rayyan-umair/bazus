<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 16
  A drive fills up
  Creates one huge file, leaves 4% free, then removes it.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 16 -OnATestMachine:$OnATestMachine

$file = Join-Path $env:SystemDrive 'bazus-lab-filler.bin'
try {
    $drive = Get-PSDrive $env:SystemDrive.TrimEnd(':')
    $size = [long]($drive.Free - 0.04 * ($drive.Free + $drive.Used))
    if ($size -le 0) { throw 'This drive is already that full.' }
    fsutil file createnew $file $size | Out-Null
    # Free space is read once an hour. Restarting the recorder reads it now.
    Wait-ForBazus 'to measure the drive. Restart Bazus now to skip the wait' -Minutes 61
    Show-Verdict
}
finally { Remove-Item $file -ErrorAction SilentlyContinue }

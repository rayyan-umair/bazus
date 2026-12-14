<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / fault 03
  An app update makes the app crash
  Compiles a tiny program whose only talent is crashing.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════
#>
param([switch]$OnATestMachine)
. "$PSScriptRoot/../../lab.ps1"
Enter-Lab -Fault 3 -OnATestMachine:$OnATestMachine

$name = 'Bazus Lab Crasher'
try {
    Set-LabApp -Name $name -Version '1.0'
    Wait-ForBazus 'to learn version 1.0' -Minutes 3
    Set-LabApp -Name $name -Version '2.0'
    Wait-ForBazus 'to notice version 2.0' -Minutes 3

    $program = New-LabProgram -Name 'BazusLabCrasher' -Code @'
using System;
using System.Runtime.InteropServices;
static class P {
    static void Main() { Marshal.WriteInt32(IntPtr.Zero, 1); }   // write to address zero
}
'@
    1..4 | ForEach-Object {
        Start-Process $program -Wait -WindowStyle Hidden
        Start-Sleep -Seconds 20
    }
    Wait-ForBazus 'to read the event log' -Minutes 1
    Show-Verdict
}
finally { Remove-LabApp -Name $name }

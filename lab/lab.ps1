<#
 ═══════════════════════════════════════════════════════════════════════
  bazus · lab / common
  The safety rails and tools shared by every fault script.

  Rayyan
 ═══════════════════════════════════════════════════════════════════════

  These scripts break things on purpose. They undo it in a finally block, but
  a finally block cannot outrun a power cut. Use a virtual machine, take a
  snapshot first, and never run them on a PC somebody needs.
#>
#Requires -RunAsAdministrator
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Enter-Lab {
    param([int]$Fault, [switch]$OnATestMachine)
    if (-not $OnATestMachine) {
        throw 'This script breaks things on purpose. On a test machine, run it again with -OnATestMachine.'
    }
    $maker = (Get-CimInstance Win32_ComputerSystem).Model
    if ($maker -notmatch 'Virtual|VMware|KVM|QEMU|Parallels') {
        Write-Warning "This looks like a real PC ($maker), not a virtual machine."
        if ((Read-Host 'Type "break it" to go on') -ne 'break it') { throw 'Stopped. Nothing was changed.' }
    }
    if (-not (Get-Process bazus, bazus-desktop -ErrorAction SilentlyContinue)) {
        throw 'Bazus is not running, so nobody would be watching. Start it first.'
    }
    $script:LabFault = $Fault
    Write-Host "Fault $Fault starts now." -ForegroundColor Yellow
}

function Wait-ForBazus {
    param([string]$For, [int]$Minutes)
    Write-Host "Waiting up to $Minutes minutes for Bazus $For..."
    Start-Sleep -Seconds ($Minutes * 60)
}

function Show-Verdict {
    # The same judge that marks the replays marks the real thing.
    & bazus lab check $script:LabFault --faults "$PSScriptRoot/faults"
}

# ── Programs ───────────────────────────────────────────────────────────

function New-LabProgram {
    param([string]$Name, [string]$Code)
    $path = Join-Path $env:TEMP "$Name.exe"
    Remove-Item $path -ErrorAction SilentlyContinue
    Add-Type -TypeDefinition $Code -OutputAssembly $path -OutputType WindowsApplication `
        -ReferencedAssemblies System.ServiceProcess
    $path
}

function Start-LabPowerShell {
    param([string]$Code, [switch]$Wait)
    $bytes = [Text.Encoding]::Unicode.GetBytes($Code)
    $arguments = '-NoProfile', '-EncodedCommand', [Convert]::ToBase64String($bytes)
    Start-Process powershell.exe -ArgumentList $arguments -WindowStyle Hidden -Wait:$Wait
}

# ── Services ───────────────────────────────────────────────────────────

function New-LabService {
    param([string]$Name)
    $program = New-LabProgram -Name ($Name -replace '\W', '') -Code @'
using System.ServiceProcess;
class S : ServiceBase {
    protected override void OnStart(string[] args) { }
    static void Main() { ServiceBase.Run(new S()); }
}
'@
    New-Service -Name $Name -BinaryPathName $program -StartupType Manual | Out-Null
}

function Stop-LabServiceViolently {
    param([string]$Name)
    $id = (Get-CimInstance Win32_Service -Filter "Name='$Name'").ProcessId
    # To Windows, a service whose process vanishes has crashed.
    if ($id) { Stop-Process -Id $id -Force }
}

function Remove-LabService {
    param([string]$Name)
    if (Get-Service $Name -ErrorAction SilentlyContinue) {
        Stop-Service $Name -Force -ErrorAction SilentlyContinue
        sc.exe delete $Name | Out-Null
    }
}

# ── Installed apps ─────────────────────────────────────────────────────

$script:Uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall'

function Set-LabApp {
    param([string]$Name, [string]$Version)
    $key = New-Item -Path $script:Uninstall -Name $Name -Force
    Set-ItemProperty $key.PSPath DisplayName $Name
    Set-ItemProperty $key.PSPath DisplayVersion $Version
}

function Remove-LabApp {
    param([string]$Name)
    Remove-Item (Join-Path $script:Uninstall $Name) -Recurse -ErrorAction SilentlyContinue
}

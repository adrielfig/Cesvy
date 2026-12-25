<#
.SYNOPSIS
  Measures the processor and memory use of Ferpas while it waits in the tray.
.DESCRIPTION
  Counts processor cycles, which is far more precise than the usual CPU time (that one only moves
  in steps of about 16 ms). Uses a history of its own. Close Ferpas first. Takes about 30 seconds.
.EXAMPLE
  .\scripts\benchmark.ps1
#>
#Requires -Version 7
param(
    [string]$Exe = "$PSScriptRoot\..\target\release\ferpas.exe",
    [int]$Seconds = 10
)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class Native {
    [DllImport("kernel32.dll")] static extern bool QueryProcessCycleTime(IntPtr process, out ulong cycles);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowW(string cls, string title);
    [DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr window, uint msg, IntPtr w, IntPtr l);
    public static ulong Cycles(IntPtr process) { ulong c; QueryProcessCycleTime(process, out c); return c; }
}
'@

if (Get-Process ferpas -ErrorAction SilentlyContinue) { throw 'Close Ferpas first.' }
$work = New-Item -ItemType Directory -Path (Join-Path $env:TEMP "ferpas-bench-$PID")
$hz = 1e6 * (Get-ItemProperty 'HKLM:\HARDWARE\DESCRIPTION\System\CentralProcessor\0').'~MHz'
Set-Content "$work\ferpas.ini" "mode=full`nopen_shortcut=`nsequence_shortcut="

function Measure-State([string]$State) {
    $before = [Native]::Cycles($app.Handle); $clock = [Diagnostics.Stopwatch]::StartNew()
    Start-Sleep $Seconds
    $used = ([Native]::Cycles($app.Handle) - $before) / $hz / $clock.Elapsed.TotalSeconds * 100
    $app.Refresh()
    [pscustomobject]@{
        State            = $State
        'CPU, one core'  = '{0:N3}%' -f $used
        'Private memory' = '{0:N1} MB' -f ($app.PrivateMemorySize64 / 1MB)
        'Working set'    = '{0:N1} MB' -f ($app.WorkingSet64 / 1MB)
    }
}

$app = $null
try {
    $app = Start-Process $Exe -ArgumentList '--config', "`"$work\ferpas.ini`"" -PassThru
    Start-Sleep 2
    $rows = @(Measure-State 'Waiting, before it is opened')

    $window = [Native]::FindWindowW('FerpasWindow', 'Ferpas')
    [void][Native]::PostMessageW($window, 0x8002, 0, 0) # open
    Start-Sleep 2
    [void][Native]::PostMessageW($window, 0x100, 0x1b, 0) # Esc
    Start-Sleep 8
    $rows += Measure-State 'Waiting, after it was opened and closed'
}
finally {
    $window = [Native]::FindWindowW('FerpasWindow', 'Ferpas')
    if ($app -and $window -ne 0) { [void][Native]::PostMessageW($window, 0x10, 0, 0); [void]$app.WaitForExit(3000) }
    if ($app -and -not $app.HasExited) { Stop-Process -Id $app.Id }
    Remove-Item $work -Recurse
}
"$((Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()), $((Get-CimInstance Win32_OperatingSystem).Caption)"
$rows | Format-Table -AutoSize | Out-String

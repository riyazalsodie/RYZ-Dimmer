<#
.SYNOPSIS
    Measures live Windows resource usage (RAM, Private Bytes, Processes, Threads, Handles, CPU%)
    for RYZ Dimmer — including any Edge WebView2 child processes for Tauri builds.

.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts\measure-resources.ps1 -ExePath target\x86_64-pc-windows-msvc\release\ryz-dimmer.exe -DurationSeconds 15
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$ExePath,

    [int]$DurationSeconds = 15,
    [int]$WarmupSeconds = 3
)

$ErrorActionPreference = "Stop"
$resolved = (Resolve-Path $ExePath).Path
$proc = Start-Process -FilePath $resolved -PassThru

try {
    Write-Host "Started PID $($proc.Id): $resolved"
    Start-Sleep -Seconds $WarmupSeconds

    function Get-AppProcessIds {
        param([int]$RootPid)
        $all = Get-CimInstance Win32_Process | Select-Object ProcessId, ParentProcessId, Name, CommandLine
        $ids = [System.Collections.Generic.HashSet[int]]::new()
        [void]$ids.Add($RootPid)

        # Walk descendant processes (catches msedgewebview2.exe spawned by Tauri).
        $changed = $true
        while ($changed) {
            $changed = $false
            foreach ($p in $all) {
                if (-not $ids.Contains([int]$p.ProcessId)) {
                    if ($ids.Contains([int]$p.ParentProcessId)) {
                        [void]$ids.Add([int]$p.ProcessId)
                        $changed = $true
                    } elseif ($p.Name -match 'msedgewebview2' -and $p.CommandLine -match 'com\.ryz\.dimmer|RYZ Dimmer') {
                        [void]$ids.Add([int]$p.ProcessId)
                        $changed = $true
                    }
                }
            }
        }
        return @($ids)
    }

    $samples = @()
    $prevCpu = 0.0
    $prevTime = Get-Date

    for ($i = 0; $i -lt $DurationSeconds; $i++) {
        $ids = Get-AppProcessIds -RootPid $proc.Id
        $procs = Get-Process -Id $ids -ErrorAction SilentlyContinue
        if (-not $procs) { break }

        $now = Get-Date
        $dt = ($now - $prevTime).TotalSeconds
        $wsMb = ($procs | Measure-Object WorkingSet64 -Sum).Sum / 1MB
        $privMb = ($procs | Measure-Object PrivateMemorySize64 -Sum).Sum / 1MB
        $threads = ($procs | Measure-Object -Property @{ Expression = { $_.Threads.Count } } -Sum).Sum
        $handles = ($procs | Measure-Object HandleCount -Sum).Sum
        $cpuTotal = ($procs | Measure-Object CPU -Sum).Sum
        $cpuPct = if ($i -gt 0 -and $dt -gt 0) {
            (($cpuTotal - $prevCpu) / $dt / [Environment]::ProcessorCount) * 100.0
        } else {
            0.0
        }

        $prevCpu = $cpuTotal
        $prevTime = $now

        $samples += [PSCustomObject]@{
            Sample       = $i + 1
            Processes    = $procs.Count
            WorkingSetMB = [math]::Round($wsMb, 2)
            PrivateMB    = [math]::Round($privMb, 2)
            Threads      = $threads
            Handles      = $handles
            CpuPct       = [math]::Round([math]::Max(0.0, $cpuPct), 2)
        }
        Start-Sleep -Seconds 1
    }

    if ($samples.Count -eq 0) {
        Write-Warning "No samples collected."
        exit 1
    }

    $samples | Format-Table -AutoSize
    $cpuSamples = $samples | Select-Object -Skip 1
    Write-Host ""
    Write-Host "=== Summary ($($samples.Count)s) ==="
    [PSCustomObject]@{
        MaxProcesses    = ($samples | Measure-Object Processes -Maximum).Maximum
        AvgWorkingSetMB = [math]::Round(($samples | Measure-Object WorkingSetMB -Average).Average, 2)
        PeakWorkingSetMB = [math]::Round(($samples | Measure-Object WorkingSetMB -Maximum).Maximum, 2)
        AvgPrivateMB    = [math]::Round(($samples | Measure-Object PrivateMB -Average).Average, 2)
        PeakPrivateMB   = [math]::Round(($samples | Measure-Object PrivateMB -Maximum).Maximum, 2)
        AvgThreads      = [math]::Round(($samples | Measure-Object Threads -Average).Average, 1)
        AvgHandles      = [math]::Round(($samples | Measure-Object Handles -Average).Average, 1)
        AvgCpuPct       = if ($cpuSamples) { [math]::Round(($cpuSamples | Measure-Object CpuPct -Average).Average, 2) } else { 0.0 }
    } | Format-List
}
finally {
    if ($proc -and -not $proc.HasExited) {
        $ids = Get-AppProcessIds -RootPid $proc.Id
        Stop-Process -Id $ids -Force -ErrorAction SilentlyContinue
    }
}

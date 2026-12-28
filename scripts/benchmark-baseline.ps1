<#
.SYNOPSIS
    Captures local RAM, CPU, and disk footprint baselines comparing
    Spotify Desktop against spinner + Spotify Soloist.
.PARAMETER SampleSeconds
    Number of seconds to sample CPU and peak memory (default: 30).
.PARAMETER Label
    Optional phase label (e.g. "idle" or "playing").
#>
param(
    [int]$SampleSeconds = 30,
    [string]$Label = "sample"
)

$ErrorActionPreference = 'Stop'

function Get-GroupStats {
    param([string[]]$ProcessNames)
    $procs = Get-Process -Name $ProcessNames -ErrorAction SilentlyContinue
    if (-not $procs) {
        return $null
    }
    $wsBytes = ($procs | Measure-Object -Property WorkingSet64 -Sum).Sum
    $privBytes = ($procs | Measure-Object -Property PrivateMemorySize64 -Sum).Sum
    $cpuSec = ($procs | Measure-Object -Property CPU -Sum).Sum
    return [pscustomobject]@{
        Count      = @($procs).Count
        WorkingMB  = [Math]::Round($wsBytes / 1MB, 1)
        PrivateMB  = [Math]::Round($privBytes / 1MB, 1)
        CpuSeconds = [double]$cpuSec
    }
}

function Sample-Group {
    param([string]$Title, [string[]]$ProcessNames, [int]$Seconds)
    $start = Get-GroupStats -ProcessNames $ProcessNames
    if (-not $start) {
        return [pscustomobject]@{
            App        = $Title
            Running    = $false
            Procs      = 0
            AvgPrivMB  = "n/a"
            PeakPrivMB = "n/a"
            AvgWsMB    = "n/a"
            AvgCpuPct  = "n/a"
        }
    }
    $privSamples = @($start.PrivateMB)
    $wsSamples = @($start.WorkingMB)
    $elapsed = [Math]::Max(1, $Seconds)
    for ($i = 0; $i -lt $elapsed; $i++) {
        Start-Sleep -Seconds 1
        $snap = Get-GroupStats -ProcessNames $ProcessNames
        if ($snap) {
            $privSamples += $snap.PrivateMB
            $wsSamples += $snap.WorkingMB
        }
    }
    $end = Get-GroupStats -ProcessNames $ProcessNames
    $cpuDelta = if ($end) { [Math]::Max(0.0, $end.CpuSeconds - $start.CpuSeconds) } else { 0.0 }
    $logicalCores = [Math]::Max(1, [Environment]::ProcessorCount)
    $avgCpuPct = [Math]::Round(($cpuDelta / ($elapsed * $logicalCores)) * 100.0, 2)
    return [pscustomobject]@{
        App        = $Title
        Running    = $true
        Procs      = $start.Count
        AvgPrivMB  = [Math]::Round(($privSamples | Measure-Object -Average).Average, 1)
        PeakPrivMB = [Math]::Round(($privSamples | Measure-Object -Maximum).Maximum, 1)
        AvgWsMB    = [Math]::Round(($wsSamples | Measure-Object -Average).Average, 1)
        AvgCpuPct  = $avgCpuPct
    }
}

$spotify = Sample-Group -Title "Spotify Desktop" -ProcessNames @("Spotify") -Seconds $SampleSeconds
$spinner = Sample-Group -Title "spinner + soloist" -ProcessNames @("spinner", "soloist") -Seconds $SampleSeconds

$os = [Environment]::OSVersion.VersionString
$cores = [Environment]::ProcessorCount
$now = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss")

Write-Output "## spinner Baseline Benchmark ($Label, ${SampleSeconds}s)"
Write-Output ""
Write-Output "- **Captured:** $now"
Write-Output "- **Host:** $os | $cores logical CPU cores"
Write-Output ""
Write-Output "| App | Procs | Avg Private (MB) | Peak Private (MB) | Avg Working Set (MB) | Avg CPU (%) |"
Write-Output "| :--- | ---: | ---: | ---: | ---: | ---: |"
foreach ($row in @($spotify, $spinner)) {
    Write-Output "| $($row.App) | $($row.Procs) | $($row.AvgPrivMB) | $($row.PeakPrivMB) | $($row.AvgWsMB) | $($row.AvgCpuPct) |"
}

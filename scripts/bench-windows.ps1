[CmdletBinding()]
param(
    [string]$BinDir = ".",
    [ValidateRange(1, 1000)][int]$Runs = 5,
    [ValidateRange(1, 300)][int]$IdleSeconds = 2,
    [switch]$Live,
    [switch]$Markdown,
    [switch]$Json
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

if ($Markdown -and $Json) {
    throw "Choose only one of -Markdown or -Json."
}

function ConvertTo-MiB {
    param([double]$Bytes)
    return [math]::Round($Bytes / 1MB, 2)
}

function Get-DirectoryBytes {
    param([string]$Path)
    if (-not (Test-Path -LiteralPath $Path)) {
        return $null
    }
    $sum = (Get-ChildItem -LiteralPath $Path -Recurse -Force -File -ErrorAction SilentlyContinue | Measure-Object -Property Length -Sum).Sum
    if ($null -eq $sum) {
        return [int64]0
    }
    return [int64]$sum
}

function Get-LatencyStats {
    param([double[]]$Samples)
    $sorted = @($Samples | Sort-Object)
    $count = $sorted.Count
    if ($count -eq 0) {
        return $null
    }
    $median = if (($count % 2) -eq 1) {
        $sorted[[int][math]::Floor($count / 2)]
    } else {
        ($sorted[($count / 2) - 1] + $sorted[$count / 2]) / 2.0
    }
    return [ordered]@{
        min_ms = [math]::Round($sorted[0], 3)
        median_ms = [math]::Round($median, 3)
        max_ms = [math]::Round($sorted[$count - 1], 3)
    }
}

function Invoke-NativeCommand {
    param(
        [string]$FilePath,
        [string[]]$Arguments = @()
    )
    $prevErrorAction = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $output = & $FilePath @Arguments 2>$null
        return @{
            Output = $output
            ExitCode = $LASTEXITCODE
        }
    } finally {
        $ErrorActionPreference = $prevErrorAction
    }
}

function Stop-BenchmarkProcess {
    param($Process)
    if ($null -eq $Process) {
        return
    }
    try {
        if (-not $Process.HasExited) {
            $closed = $false
            try {
                $closed = $Process.CloseMainWindow()
            } catch {
            }
            if ($closed) {
                [void]$Process.WaitForExit(1500)
            }
            if (-not $Process.HasExited) {
                Stop-Process -Id $Process.Id -Force -ErrorAction SilentlyContinue
                [void]$Process.WaitForExit(3000)
            }
        }
    } catch {
    } finally {
        $Process.Dispose()
    }
}

function Measure-IdleProcess {
    param(
        [string]$FilePath,
        [string[]]$Arguments,
        [int]$WaitSeconds
    )
    $proc = $null
    try {
        $startParams = @{
            FilePath = $FilePath
            PassThru = $true
            WindowStyle = "Hidden"
        }
        if ($Arguments.Count -gt 0) {
            $startParams["ArgumentList"] = $Arguments
        }
        $proc = Start-Process @startParams
        Start-Sleep -Seconds $WaitSeconds
        $proc.Refresh()
        if ($proc.HasExited) {
            throw "Process exited prematurely (exit code $($proc.ExitCode)): $FilePath"
        }
        return [ordered]@{
            working_set_bytes = [int64]$proc.WorkingSet64
            working_set_mib = ConvertTo-MiB $proc.WorkingSet64
            private_memory_bytes = [int64]$proc.PrivateMemorySize64
            private_memory_mib = ConvertTo-MiB $proc.PrivateMemorySize64
            threads = $proc.Threads.Count
        }
    } finally {
        Stop-BenchmarkProcess $proc
    }
}

$resolvedBinDir = (Resolve-Path -LiteralPath $BinDir).Path
$binApp = Join-Path $resolvedBinDir "libreghub.exe"
$binCli = Join-Path $resolvedBinDir "libreghub-cli.exe"
$binProbe = Join-Path $resolvedBinDir "libreghub-probe.exe"

foreach ($required in @($binApp, $binCli, $binProbe)) {
    if (-not (Test-Path -LiteralPath $required -PathType Leaf)) {
        throw "Required binary not found: $required"
    }
}

$mode = if ($Live) { "live" } else { "mock" }
$heavyRuns = [math]::Min($Runs, 5)
$versionResult = Invoke-NativeCommand -FilePath $binCli -Arguments @("--version")
if ($versionResult.ExitCode -ne 0) {
    throw "Failed to read version from $binCli (exit code $($versionResult.ExitCode))."
}
$cliVersion = ($versionResult.Output | Out-String).Trim()

$binarySizes = [ordered]@{}
foreach ($entry in @(
    @{ Key = "libreghub"; Path = $binApp },
    @{ Key = "libreghub-cli"; Path = $binCli },
    @{ Key = "libreghub-probe"; Path = $binProbe }
)) {
    $item = Get-Item -LiteralPath $entry.Path
    $binarySizes[$entry.Key] = [ordered]@{
        file = $item.Name
        bytes = [int64]$item.Length
        mib = ConvertTo-MiB $item.Length
    }
}

$ghubProgramDir = Join-Path ${env:ProgramFiles} "LGHUB"
$ghubLocalDataDir = Join-Path $env:LOCALAPPDATA "LGHUB"
$ghubExe = Join-Path $ghubProgramDir "lghub.exe"
$ghubInstalled = Test-Path -LiteralPath $ghubExe -PathType Leaf
$ghubVersion = if ($ghubInstalled) {
    (Get-Item -LiteralPath $ghubExe).VersionInfo.FileVersion
} else {
    $null
}
$ghubProgramBytes = Get-DirectoryBytes $ghubProgramDir
$ghubLocalBytes = Get-DirectoryBytes $ghubLocalDataDir
$ghubProcs = @(Get-Process -ErrorAction SilentlyContinue | Where-Object {
    $_.ProcessName -like "lghub*" -or $_.ProcessName -like "logi_lamparray*"
})
$ghubWsBytes = [int64]0
$ghubPrivBytes = [int64]0
foreach ($p in $ghubProcs) {
    $ghubWsBytes += [int64]$p.WorkingSet64
    $ghubPrivBytes += [int64]$p.PrivateMemorySize64
}
$ghubStatus = if ($ghubProcs.Count -gt 0) {
    "running"
} elseif ($ghubInstalled) {
    "installed (not running)"
} else {
    "not installed / not running"
}

$logitechGhub = [ordered]@{
    status = $ghubStatus
    installed = $ghubInstalled
    version = $ghubVersion
    program_files_bytes = $ghubProgramBytes
    program_files_mib = if ($null -ne $ghubProgramBytes) { ConvertTo-MiB $ghubProgramBytes } else { $null }
    local_appdata_bytes = $ghubLocalBytes
    local_appdata_mib = if ($null -ne $ghubLocalBytes) { ConvertTo-MiB $ghubLocalBytes } else { $null }
    running_processes = $ghubProcs.Count
    working_set_bytes = $ghubWsBytes
    working_set_mib = ConvertTo-MiB $ghubWsBytes
    private_memory_bytes = $ghubPrivBytes
    private_memory_mib = ConvertTo-MiB $ghubPrivBytes
}

$daemonArgs = if ($Live) { @("--daemon", "--poll-ms", "250") } else { @("--daemon", "--mock", "--poll-ms", "250") }
$guiArgs = if ($Live) { @() } else { @("--mock") }
$daemonIdle = Measure-IdleProcess -FilePath $binApp -Arguments $daemonArgs -WaitSeconds $IdleSeconds
$guiIdle = Measure-IdleProcess -FilePath $binApp -Arguments $guiArgs -WaitSeconds $IdleSeconds

$cliArgs = if ($Live) { @("list", "--json") } else { @("--mock", "list", "--json") }
$cliSamples = New-Object System.Collections.Generic.List[double]
$cliErrors = 0
$cliDeviceCount = $null
for ($i = 0; $i -lt $Runs; $i++) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $res = Invoke-NativeCommand -FilePath $binCli -Arguments $cliArgs
    $sw.Stop()
    if ($res.ExitCode -ne 0) {
        $cliErrors++
        continue
    }
    try {
        $parsed = ($res.Output | Out-String) | ConvertFrom-Json
        if (-not $parsed.ok) {
            $cliErrors++
            continue
        }
        $cliDeviceCount = @($parsed.devices).Count
    } catch {
        $cliErrors++
        continue
    }
    $cliSamples.Add($sw.Elapsed.TotalMilliseconds)
}
if ($cliSamples.Count -eq 0) {
    throw "All libreghub-cli.exe benchmark runs failed."
}
$cliStats = Get-LatencyStats $cliSamples.ToArray()

$probeSamples = New-Object System.Collections.Generic.List[double]
$probeErrors = 0
$probeMeta = [ordered]@{}
for ($i = 0; $i -lt $heavyRuns; $i++) {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $res = Invoke-NativeCommand -FilePath $binProbe -Arguments @("--self-test", "--json")
    $sw.Stop()
    if ($res.ExitCode -ne 0) {
        $probeErrors++
        continue
    }
    try {
        $parsed = ($res.Output | Out-String) | ConvertFrom-Json
        if (-not $parsed.all_passed) {
            $probeErrors++
            continue
        }
        $probeMeta = [ordered]@{
            passed_count = [int]$parsed.passed_count
            total_scenarios = [int]$parsed.total_scenarios
            total_frames_exchanged = [int]$parsed.total_frames_exchanged
            total_checks_passed = [int]$parsed.total_checks_passed
        }
    } catch {
        $probeErrors++
        continue
    }
    $probeSamples.Add($sw.Elapsed.TotalMilliseconds)
}
if ($probeSamples.Count -eq 0) {
    throw "All libreghub-probe.exe --self-test benchmark runs failed."
}
$probeStats = Get-LatencyStats $probeSamples.ToArray()

$tempRoot = Join-Path ([System.IO.Path]::GetTempPath()) ("libreghub-bench-" + [System.Guid]::NewGuid().ToString("N"))
$renderSamples = New-Object System.Collections.Generic.List[double]
$renderErrors = 0
$renderViews = $null
$renderBytes = $null
try {
    New-Item -ItemType Directory -Path $tempRoot | Out-Null
    for ($i = 0; $i -lt $heavyRuns; $i++) {
        $outDir = Join-Path $tempRoot "preview-$i"
        New-Item -ItemType Directory -Path $outDir | Out-Null
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $res = Start-Process -FilePath $binApp -ArgumentList @("--render-preview", "`"$outDir`"") -Wait -PassThru -WindowStyle Hidden
        $sw.Stop()
        $exitCode = if ($null -ne $res -and $null -ne $res.ExitCode) { $res.ExitCode } else { -1 }
        if ($null -ne $res) {
            $res.Dispose()
        }
        $pngs = @(Get-ChildItem -LiteralPath $outDir -Filter "*.png" -File -ErrorAction SilentlyContinue)
        $emptyCount = @($pngs | Where-Object { $_.Length -eq 0 }).Count
        if ($exitCode -ne 0 -or $pngs.Count -eq 0 -or $emptyCount -gt 0) {
            $renderErrors++
        } else {
            $renderViews = $pngs.Count
            $renderBytes = [int64](($pngs | Measure-Object -Property Length -Sum).Sum)
            $renderSamples.Add($sw.Elapsed.TotalMilliseconds)
        }
        Remove-Item -LiteralPath $outDir -Recurse -Force -ErrorAction SilentlyContinue
    }
} finally {
    if (Test-Path -LiteralPath $tempRoot) {
        Remove-Item -LiteralPath $tempRoot -Recurse -Force -ErrorAction SilentlyContinue
    }
}
if ($renderSamples.Count -eq 0) {
    throw "All libreghub.exe --render-preview benchmark runs failed."
}
$renderStats = Get-LatencyStats $renderSamples.ToArray()

$osInfo = Get-CimInstance Win32_OperatingSystem -ErrorAction SilentlyContinue
$cpuInfo = Get-CimInstance Win32_Processor -ErrorAction SilentlyContinue | Select-Object -First 1

$totalLibreDiskBytes = [int64](
    $binarySizes["libreghub"].bytes + $binarySizes["libreghub-cli"].bytes + $binarySizes["libreghub-probe"].bytes
)
$totalLibreDiskMiB = ConvertTo-MiB $totalLibreDiskBytes
$ghubRefInstallMiB = 648.14
$installRatioVsLive = if ($null -ne $ghubProgramBytes -and $totalLibreDiskBytes -gt 0) {
    [math]::Round($ghubProgramBytes / [double]$totalLibreDiskBytes, 1)
} else {
    $null
}
$installRatioVsRef = if ($totalLibreDiskBytes -gt 0) {
    [math]::Round(($ghubRefInstallMiB * 1MB) / [double]$totalLibreDiskBytes, 1)
} else {
    $null
}
$renderPerFrameMedianMs = if ($null -ne $renderViews -and $renderViews -gt 0) {
    [math]::Round($renderStats.median_ms / [double]$renderViews, 3)
} else {
    $null
}

$result = [ordered]@{
    timestamp_utc = (Get-Date).ToUniversalTime().ToString("yyyy-MM-ddTHH:mm:ssZ")
    version = $cliVersion
    mode = $mode
    idle_seconds = $IdleSeconds
    host = [ordered]@{
        os = if ($null -ne $osInfo) { $osInfo.Caption } else { "Windows" }
        os_version = [Environment]::OSVersion.Version.ToString()
        arch = [Environment]::GetEnvironmentVariable("PROCESSOR_ARCHITECTURE")
        cpu = if ($null -ne $cpuInfo -and $cpuInfo.Name) { $cpuInfo.Name.Trim() } else { "unknown" }
        cores = [Environment]::ProcessorCount
    }
    binary_sizes = $binarySizes
    total_binary_bytes = $totalLibreDiskBytes
    total_binary_mib = $totalLibreDiskMiB
    install_ratio_vs_live = $installRatioVsLive
    reference_ghub_2026_8_mib = $ghubRefInstallMiB
    install_ratio_vs_ref_2026_8 = $installRatioVsRef
    libreghub_daemon_idle = $daemonIdle
    libreghub_gui_idle = $guiIdle
    cli_list = [ordered]@{
        runs = $Runs
        errors = $cliErrors
        device_count = $cliDeviceCount
        min_ms = $cliStats.min_ms
        median_ms = $cliStats.median_ms
        max_ms = $cliStats.max_ms
    }
    probe_self_test = [ordered]@{
        runs = $heavyRuns
        errors = $probeErrors
        passed_count = $probeMeta.passed_count
        total_scenarios = $probeMeta.total_scenarios
        total_frames_exchanged = $probeMeta.total_frames_exchanged
        total_checks_passed = $probeMeta.total_checks_passed
        min_ms = $probeStats.min_ms
        median_ms = $probeStats.median_ms
        max_ms = $probeStats.max_ms
    }
    render_preview = [ordered]@{
        runs = $heavyRuns
        errors = $renderErrors
        views = $renderViews
        total_output_mib = ConvertTo-MiB $renderBytes
        per_frame_median_ms = $renderPerFrameMedianMs
        min_ms = $renderStats.min_ms
        median_ms = $renderStats.median_ms
        max_ms = $renderStats.max_ms
    }
    logitech_ghub = $logitechGhub
}

if ($Json) {
    $result | ConvertTo-Json -Depth 6
    exit 0
}

$ratioSuffix = if ($null -ne $installRatioVsLive) {
    ", ${installRatioVsLive}x smaller"
} elseif ($null -ne $installRatioVsRef) {
    ", ${installRatioVsRef}x vs $ghubRefInstallMiB MiB ref"
} else {
    ""
}
$perFrameLabel = if ($null -ne $renderPerFrameMedianMs) { "$renderPerFrameMedianMs ms/frame, " } else { "" }
$daemonThreadsLabel = if ($daemonIdle.threads -eq 1) { "1 thread" } else { "$($daemonIdle.threads) threads" }
$guiThreadsLabel = if ($guiIdle.threads -eq 1) { "1 thread" } else { "$($guiIdle.threads) threads" }
$ghubVerLabel = if ($ghubInstalled -and $ghubVersion) { $ghubVersion } elseif ($ghubInstalled) { "installed" } else { "not installed" }
$ghubProgramLabel = if ($null -ne $logitechGhub.program_files_mib) { "$($logitechGhub.program_files_mib) MiB" } else { "n/a" }
$ghubLocalLabel = if ($null -ne $logitechGhub.local_appdata_mib) { "$($logitechGhub.local_appdata_mib) MiB" } else { "n/a" }
$ghubMemLabel = if ($logitechGhub.running_processes -gt 0) {
    "$($logitechGhub.working_set_mib) MiB WS / $($logitechGhub.private_memory_mib) MiB Private ($($logitechGhub.running_processes) procs)"
} else {
    $logitechGhub.status
}

if ($Markdown) {
    Write-Output "### Windows side-by-side benchmark (``$cliVersion``, $mode mode)"
    Write-Output ""
    Write-Output "Host: ``$($result.host.os)`` ($($result.host.os_version)), ``$($result.host.cpu)`` ($($result.host.cores) logical cores)."
    Write-Output ""
    Write-Output "| Metric | LibreGHub | Logitech G HUB |"
    Write-Output "| --- | --- | --- |"
    Write-Output "| Version | ``$cliVersion`` | ``$ghubVerLabel`` |"
    Write-Output "| Install size (binaries / Program Files) | $totalLibreDiskMiB MiB (app $($binarySizes['libreghub'].mib), cli $($binarySizes['libreghub-cli'].mib), probe $($binarySizes['libreghub-probe'].mib)$ratioSuffix) | $ghubProgramLabel |"
    Write-Output "| User data directory (``%LOCALAPPDATA%\LGHUB``) | n/a | $ghubLocalLabel |"
    Write-Output "| Idle daemon memory ($IdleSeconds s) | $($daemonIdle.working_set_mib) MiB WS / $($daemonIdle.private_memory_mib) MiB Private ($daemonThreadsLabel) | $ghubMemLabel |"
    Write-Output "| Idle GUI memory ($IdleSeconds s) | $($guiIdle.working_set_mib) MiB WS / $($guiIdle.private_memory_mib) MiB Private ($guiThreadsLabel) | $ghubMemLabel |"
    Write-Output "| CLI ``list --json`` latency | $($cliStats.median_ms) ms median (min $($cliStats.min_ms), max $($cliStats.max_ms), n=$Runs, errors=$cliErrors) | n/a |"
    Write-Output "| ``probe --self-test`` latency | $($probeStats.median_ms) ms median (min $($probeStats.min_ms), max $($probeStats.max_ms), n=$heavyRuns, errors=$probeErrors, $($probeMeta.passed_count)/$($probeMeta.total_scenarios) scenarios) | n/a |"
    Write-Output "| ``--render-preview`` latency | $($renderStats.median_ms) ms median (${perFrameLabel}min $($renderStats.min_ms), max $($renderStats.max_ms), n=$heavyRuns, errors=$renderErrors, $renderViews PNGs) | n/a |"
    exit 0
}

Write-Output "LibreGHub Windows benchmark ($cliVersion, $mode mode)"
Write-Output "Host: $($result.host.os) ($($result.host.os_version)) | $($result.host.cpu) ($($result.host.cores) logical cores)"
Write-Output ""
Write-Output "Binary sizes:"
Write-Output "  libreghub.exe       $($binarySizes['libreghub'].mib) MiB ($($binarySizes['libreghub'].bytes) bytes)"
Write-Output "  libreghub-cli.exe   $($binarySizes['libreghub-cli'].mib) MiB ($($binarySizes['libreghub-cli'].bytes) bytes)"
Write-Output "  libreghub-probe.exe $($binarySizes['libreghub-probe'].mib) MiB ($($binarySizes['libreghub-probe'].bytes) bytes)"
Write-Output "  total               $totalLibreDiskMiB MiB ($totalLibreDiskBytes bytes$ratioSuffix)"
Write-Output ""
Write-Output "Memory (sampled after $IdleSeconds s):"
Write-Output "  LibreGHub --daemon  $($daemonIdle.working_set_mib) MiB WS / $($daemonIdle.private_memory_mib) MiB Private ($daemonThreadsLabel)"
Write-Output "  LibreGHub GUI       $($guiIdle.working_set_mib) MiB WS / $($guiIdle.private_memory_mib) MiB Private ($guiThreadsLabel)"
Write-Output "  Logitech G HUB      $ghubMemLabel (version: $ghubVerLabel, Program Files: $ghubProgramLabel, LocalAppData: $ghubLocalLabel)"
Write-Output ""
Write-Output "Latencies:"
Write-Output "  CLI list --json     $($cliStats.median_ms) ms median (min $($cliStats.min_ms), max $($cliStats.max_ms), n=$Runs, errors=$cliErrors)"
Write-Output "  Probe self-test     $($probeStats.median_ms) ms median (min $($probeStats.min_ms), max $($probeStats.max_ms), n=$heavyRuns, errors=$probeErrors, $($probeMeta.passed_count)/$($probeMeta.total_scenarios) scenarios, $($probeMeta.total_frames_exchanged) frames)"
Write-Output "  Render preview      $($renderStats.median_ms) ms median (${perFrameLabel}min $($renderStats.min_ms), max $($renderStats.max_ms), n=$heavyRuns, errors=$renderErrors, $renderViews PNGs, $($result.render_preview.total_output_mib) MiB)"

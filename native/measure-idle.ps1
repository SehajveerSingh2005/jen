param(
    [ValidateRange(10, 600)]
    [int]$Seconds = 60,
    [ValidateSet('Orb', 'Still', 'TrayOnly')]
    [string]$Mode = 'Orb'
)

$ErrorActionPreference = 'Stop'
$binary = Join-Path $PSScriptRoot 'target/release/jen-native.exe'
if (-not (Test-Path -LiteralPath $binary)) {
    throw 'Build the release executable with cargo build --release --manifest-path native/Cargo.toml first.'
}

# Keep the settings window closed; measure only the shell and resting overlay.
$previewArgs = switch ($Mode) {
    'Orb' { @('--orb-preview', '--no-wake') }
    'Still' { @('--orb-preview', '--no-wake', '--still') }
    'TrayOnly' { @('--tray-only') }
}
$preview = Start-Process -FilePath $binary -ArgumentList $previewArgs -WindowStyle Hidden -PassThru
try {
    Start-Sleep -Seconds 5
    $preview.Refresh()
    if ($preview.HasExited) { throw "Jen preview exited with code $($preview.ExitCode)." }
    $cpuStart = $preview.TotalProcessorTime.TotalSeconds
    $timer = [Diagnostics.Stopwatch]::StartNew()
    $samples = for ($sample = 0; $sample -lt $Seconds; $sample++) {
        Start-Sleep -Seconds 1
        $preview.Refresh()
        if ($preview.HasExited) { throw 'Jen preview exited during measurement.' }
        [pscustomobject]@{
            WorkingSetMiB = $preview.WorkingSet64 / 1MB
            PrivateMiB = $preview.PrivateMemorySize64 / 1MB
        }
    }
    $timer.Stop()
    [pscustomobject]@{
        Scenario = "Rune release shell, settings closed, mode=$Mode; no AI or audio"
        Seconds = [Math]::Round($timer.Elapsed.TotalSeconds, 2)
        MeanWorkingSetMiB = [Math]::Round(($samples.WorkingSetMiB | Measure-Object -Average).Average, 2)
        MeanPrivateMiB = [Math]::Round(($samples.PrivateMiB | Measure-Object -Average).Average, 2)
        CPUOneCorePercent = [Math]::Round(100 * ($preview.TotalProcessorTime.TotalSeconds - $cpuStart) / $timer.Elapsed.TotalSeconds, 3)
        IncludesGPU = $false
    } | ConvertTo-Json
} finally {
    # Only terminate the preview created by this script.
    if (-not $preview.HasExited) { $preview.Kill(); $preview.WaitForExit() }
    $preview.Dispose()
}

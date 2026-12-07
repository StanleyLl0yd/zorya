param(
    [Parameter(Mandatory = $true)]
    [string]$Executable
)

$ErrorActionPreference = "Stop"
if (-not $env:RUNNER_TEMP) {
    throw "public document smoke requires a runner scratch directory"
}
$previousRoot = $env:ZORYA_PUBLIC_SMOKE_ROOT
$failed = @()
try {
    foreach ($case in @("example", "iana", "rfc")) {
        $env:ZORYA_PUBLIC_SMOKE_ROOT = Join-Path $env:RUNNER_TEMP ("zorya-public-" + [Guid]::NewGuid().ToString("N"))
        Write-Host "Public document case: $case"
        $process = Start-Process -FilePath $Executable -ArgumentList @("--native-public-document-smoke", $case) -PassThru -NoNewWindow
        try {
            if (-not $process.WaitForExit(90000)) {
                $process.Kill()
                if (-not $process.WaitForExit(5000)) {
                    throw "public document smoke process did not terminate"
                }
                Write-Host "TIMEOUT: $case"
                $failed += $case
            } elseif ($process.ExitCode -ne 0) {
                Write-Host "FAIL: $case (exit $($process.ExitCode))"
                $failed += $case
            } else {
                Write-Host "PASS: $case (commit and fresh native frame)"
            }
        } finally {
            $process.Dispose()
        }
    }
} finally {
    $env:ZORYA_PUBLIC_SMOKE_ROOT = $previousRoot
}
if ($failed.Count -ne 0) {
    throw "Public document observations not verified: $($failed -join ', ')"
}

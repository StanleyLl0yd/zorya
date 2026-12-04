param(
    [Parameter(Mandatory = $true)]
    [string]$Executable,

    [Parameter(Mandatory = $true)]
    [string]$ScratchRoot
)

$ErrorActionPreference = "Stop"
if (Test-Path -LiteralPath $ScratchRoot) {
    Remove-Item -LiteralPath $ScratchRoot -Recurse -Force
}
$previousLocalAppData = $env:LOCALAPPDATA
$env:LOCALAPPDATA = $ScratchRoot
try {
    $process = Start-Process -FilePath $Executable -ArgumentList "--native-address-navigation-smoke" -PassThru -NoNewWindow
    if (-not $process.WaitForExit(60000)) {
        $process.Kill()
        throw "native browser address navigation smoke timed out"
    }
    if ($process.ExitCode -ne 0) {
        throw "native browser address navigation smoke failed with exit code $($process.ExitCode)"
    }
} finally {
    $env:LOCALAPPDATA = $previousLocalAppData
}

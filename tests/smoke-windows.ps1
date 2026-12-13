param([string] $Executable = (Join-Path $PSScriptRoot '..\target\release\Devices.exe'))
$ErrorActionPreference = 'Stop'
$exe = (Resolve-Path -LiteralPath $Executable).Path
if (Get-Process -Name Devices -ErrorAction SilentlyContinue) {
    throw 'Quit any running Devices app before starting the demo smoke test.'
}
$demo = Start-Process -FilePath $exe -ArgumentList '--demo' -PassThru
try {
    if (-not $demo.WaitForInputIdle(15000)) { throw 'Window did not become ready.' }
    Start-Sleep -Seconds 2
    $demo.Refresh()
    if ($demo.HasExited -or ($demo.MainWindowTitle -ne 'Devices 0.7.0-beta.1') -or (-not $demo.Responding)) {
        throw 'Demo window did not open or respond.'
    }
    Write-Host 'PASS - interactive demo window opened.'
    $second = Start-Process -FilePath $exe -PassThru
    if (-not $second.WaitForExit(5000)) { throw 'Second instance stayed open.' }
    $demo.Refresh()
    if ($demo.HasExited -or (-not $demo.Responding)) { throw 'Original instance stopped.' }
    Write-Host 'PASS - single instance.'
} finally {
    if (-not $demo.HasExited) {
        Start-Process -FilePath $exe -ArgumentList '--quit' -Wait
        if (-not $demo.WaitForExit(10000)) { throw 'Demo did not exit.' }
        if ($demo.ExitCode -ne 0) { throw "Unexpected exit code $($demo.ExitCode)" }
        Write-Host 'PASS - graceful quit.'
    }
}

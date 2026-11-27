#requires -Version 7.0
param(
    [string]$OutputDirectory,
    [ValidateSet('debug', 'release')][string]$Profile = 'release'
)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
if (-not $OutputDirectory) { $OutputDirectory = Join-Path $repo "target/yio-dev/$Profile" }
$output = [IO.Directory]::CreateDirectory($OutputDirectory).FullName
$cargoArgs = @('build', '--locked', '-p', 'yio', '-p', 'yio-godot', '-p', 'yio_ffi_c', '--message-format=json-render-diagnostics')
if ($Profile -eq 'release') { $cargoArgs += '--release' }
Push-Location -LiteralPath $repo
try {
    $records = & cargo @cargoArgs
    if ($LASTEXITCODE -ne 0) { throw 'Could not build the Yio development package' }
    $artifacts = $records | ConvertFrom-Json | Where-Object reason -EQ 'compiler-artifact'
    $cli = ($artifacts | Where-Object { $_.target.name -eq 'yio' -and $_.executable }).executable
    $native = ($artifacts | Where-Object { $_.target.name -in 'yio_godot','yio_ffi_c' }).filenames |
        Where-Object { [IO.Path]::GetExtension($_) -in '.dll', '.so' }
    if (-not $cli -or @($native).Count -ne 2) { throw 'Missing CLI or Godot library in Cargo build output' }
    Copy-Item -LiteralPath (@($cli) + @($native) + @((Join-Path $repo 'crates/cli/templates/使用说明.md'),(Join-Path $repo 'docs/design/fence.md'),(Join-Path $repo 'tools/browser-report.py'),(Join-Path $repo 'LICENSE'))) -Destination $output -Force
} finally {
    Pop-Location
}
$output

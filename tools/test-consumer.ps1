#requires -Version 7.0
[CmdletBinding()]
param([string]$PackageDirectory, [string]$CaptureDirectory)
$ErrorActionPreference = 'Stop'
$repo = Split-Path $PSScriptRoot -Parent
$engine = if ($env:GODOT_BIN) { (Get-Command $env:GODOT_BIN).Source } else { (Get-Command godot).Source }
if ($PackageDirectory) { $PackageDirectory = (Resolve-Path -LiteralPath $PackageDirectory).Path }
if ($CaptureDirectory) { $CaptureDirectory = [IO.Directory]::CreateDirectory($CaptureDirectory).FullName }
$scratch = [IO.Directory]::CreateTempSubdirectory('yio-consumer-')
$game = Join-Path $scratch.FullName '独立游戏 test'

function Invoke-Checked([string]$Exe, [string[]]$Arguments, [string]$FailureText) {
    $log = (& $Exe @Arguments 2>&1 | Out-String).Trim()
    if ($FailureText) {
        if ($LASTEXITCODE -eq 0 -or -not $log.Contains($FailureText)) {
            throw "Expected failure mentioning '$FailureText' from $Exe $Arguments. Output: $log"
        }
    } elseif ($LASTEXITCODE -ne 0) { throw "$Exe $Arguments failed. Output: $log" }
    $log
}

function Read-Result([string]$Log) {
    $match = [regex]::Match($Log, '(?m)^YIO_RESULT (.+)$')
    if (-not $match.Success) { throw "Missing test result: $Log" }
    $match.Groups[1].Value | ConvertFrom-Json -AsHashtable
}

function Invoke-Game([string]$Page, [string]$Capture, [string]$FailureText) {
    $flags = @('--headless')
    if ($Capture) { $flags = @('--rendering-method', 'gl_compatibility', '--audio-driver', 'Dummy') }
    $flags += @('--resolution', '760x400', '--log-file', (Join-Path $scratch 'godot.log'), '--path', $game, '--quit-after', '240')
    if ($Page -eq 'main') { $flags += 'res://addons/yio/stage.tscn' }
    $flags += @('--', $Page)
    if ($Capture) { $flags += (Join-Path $CaptureDirectory "$Capture.png") }
    $log = Invoke-Checked $engine $flags $FailureText
    Write-Verbose $log
    if (-not $FailureText) { Read-Result $log }
}

function Assert-Equal($Actual, $Expected) {
    if ($null -eq $Actual -or $Actual -cne $Expected) { throw "Expected '$Expected', got '$Actual'" }
}

Push-Location -LiteralPath $scratch.FullName
try {
    if (-not $PackageDirectory) {
        $PackageDirectory = & (Join-Path $repo 'tools/package-dev.ps1') -Profile debug -OutputDirectory (Join-Path $scratch 'package')
    }
    $cliName = if ($IsWindows) { 'yio.exe' } else { 'yio' }
    $cli = Join-Path $PackageDirectory $cliName
    $null = [IO.Directory]::CreateDirectory($game)
    Copy-Item -LiteralPath (Join-Path $repo 'tests/environment/project/project.godot') -Destination $game
    Copy-Item -LiteralPath (Join-Path $repo 'tests/consumer/probe.gd') -Destination $game
    [IO.File]::AppendAllText((Join-Path $game 'project.godot'), [Environment]::NewLine + @'
[autoload]
YioConsumerProbe="*res://probe.gd"
'@)
    $null = Invoke-Checked $cli @('init', $game)
    $source = Join-Path $game 'ui/main.html'
    $package = Join-Path $game 'yio/main.json'
    $null = Invoke-Checked $cli @('check', $game)
    if (Test-Path -LiteralPath $package) { throw 'check wrote a page package' }
    $null = Invoke-Checked $cli @('build', $game)
    $first = Invoke-Game 'main'
    Assert-Equal $first.path 'res://yio/main.json'
    Assert-Equal $first.title 'Yio 首屏'
    Assert-Equal $first.swatch 'e5ad60'
    Assert-Equal $first.width 160
    Assert-Equal $first.height 44
    $revised = [IO.File]::ReadAllText($source).Replace('Yio 首屏', '营地已就绪').Replace('#e5ad60', '#6bc7a4')
    [IO.File]::WriteAllText($source, $revised)
    $null = Invoke-Checked $cli @('init', $game)
    $null = Invoke-Checked $cli @('build', $game)
    $capture = if ($CaptureDirectory) { 'first-screen' }
    $first = Invoke-Game 'main' $capture
    Assert-Equal $first.title '营地已就绪'
    Assert-Equal $first.swatch '6bc7a4'
    if ($capture) { Assert-Equal $first.pixel '6bc7a4' }
    $good = [IO.File]::ReadAllText($package)
    [IO.File]::WriteAllText($source, $revised.Replace('width: 160px', 'width: banana'))
    $null = Invoke-Checked $cli @('build', $game) 'main.html'
    Assert-Equal ([IO.File]::ReadAllText($package)) $good
    [IO.File]::Delete($package)
    Invoke-Game 'main' '' 'res://yio/main.json'
    [IO.File]::WriteAllText($package, '{"format":1,"elements":[],"rules":[]}')
    Invoke-Game 'main' '' 'page needs one root div'

    'YIO_CONSUMER_OK'
} finally {
    Pop-Location
    if ($scratch.Parent.FullName -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and $scratch.Name.StartsWith('yio-consumer-')) {
        Remove-Item -LiteralPath $scratch.FullName -Recurse -Force
    }
}

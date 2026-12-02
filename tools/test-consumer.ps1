#requires -Version 7.0
[CmdletBinding()]
param([string]$PackageDirectory, [string]$CaptureDirectory, [string]$Browser)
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
    $runner = $engine
    $flags = @('--headless')
    if ($Capture) {
        $runner = 'python'
        $flags = @((Join-Path $repo 'tests/consumer/godot_capture.py'), $engine, '--rendering-method', 'gl_compatibility', '--audio-driver', 'Dummy')
    }
    $flags += @('--resolution', '760x400', '--log-file', (Join-Path $scratch 'godot.log'), '--path', $game, '--quit-after', '240')
    if ($Page -eq 'main') { $flags += 'res://addons/yio/stage.tscn' }
    $flags += @('--', $Page)
    if ($Capture) { $flags += (Join-Path $CaptureDirectory "$Capture.png") }
    $log = Invoke-Checked $runner $flags $FailureText
    Write-Verbose $log
    if (-not $FailureText) { Read-Result $log }
}

function Assert-Equal($Actual, $Expected) {
    if ($null -eq $Actual -or $Actual -cne $Expected) { throw "Expected '$Expected', got '$Actual'" }
}

function Assert-Inventory($Result, [string]$SelectedColor, [string]$Journal = '野外手记') {
    $rows = @(
        @('compass', '黄铜罗盘', '在林线以下辨认方向。'),
        @('flint', '营地火种', '在潮湿的山谷里生起篝火。'),
        @('journal', $Journal, '记下沿路遇到的植物与地形。')
    )
    Assert-Equal $Result.states.Count 3
    for ($i = 0; $i -lt $rows.Count; $i++) {
        $id, $name, $description = $rows[$i]
        $state = $Result.states[$i]
        Assert-Equal $state.id $id
        Assert-Equal $state.button $name
        Assert-Equal $state.name $name
        Assert-Equal $state.description $description
        foreach ($key in 'compass','flint','journal') {
            $expected = if ($key -eq $id) { $SelectedColor } else { '304539' }
            Assert-Equal $state.colors[$key] $expected
        }
    }
}

Push-Location -LiteralPath $scratch.FullName
try {
    if (-not $PackageDirectory) {
        $PackageDirectory = & (Join-Path $repo 'tools/package-dev.ps1') -Profile debug -OutputDirectory (Join-Path $scratch 'package')
    }
    $cliName = if ($IsWindows) { 'yio.exe' } else { 'yio' }
    $cli = Join-Path $PackageDirectory $cliName
    & (Join-Path $repo 'tests/consumer/workspace.ps1') -Cli $cli -Scratch $scratch.FullName
    & (Join-Path $repo 'tests/consumer/resources.ps1') -Cli $cli -Scratch $scratch.FullName -Godot $engine -CaptureDirectory $CaptureDirectory
    Copy-Item -LiteralPath (Join-Path $repo 'examples/inventory') -Destination $game -Recurse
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
    Assert-Equal $first.page_size[0] 760
    Assert-Equal $first.page_size[1] 400
    $library = Join-Path $game 'yio_resources'
    $generation = (Get-Content -Raw -LiteralPath (Join-Path $library 'active.json') | ConvertFrom-Json).root
    $binary = Join-Path $library $generation 'ui/main.pkg.bin'
    $goodBytes = [IO.File]::ReadAllBytes($binary)
    [IO.File]::WriteAllBytes($binary, [byte[]](1, 2, 3))
    $null = Invoke-Game 'main' '' 'ui/main.pkg.bin'
    [IO.File]::WriteAllBytes($binary, $goodBytes)
    $revised = [IO.File]::ReadAllText($source).Replace('Yio 首屏', '营地已就绪').Replace('#e5ad60', '#6bc7a4')
    [IO.File]::WriteAllText($source, $revised)
    $null = Invoke-Checked $cli @('init', $game)
    $null = Invoke-Checked $cli @('build', $game)
    $capture = if ($CaptureDirectory) { 'first-screen' }
    $first = Invoke-Game 'main' $capture
    Assert-Equal $first.title '营地已就绪'
    Assert-Equal $first.swatch '6bc7a4'
    if ($capture) { Assert-Equal $first.pixel '6bc7a4' }
    $null = Invoke-Checked $cli @('build', $game, 'main')
    $leaseFlags = @('--headless','--path',$game,'--log-file',(Join-Path $scratch 'lease.log'),'--quit-after','240',
                   'res://addons/yio/stage.tscn','--','main','--lease-check',$cli)
    $lease = Read-Result (Invoke-Checked $engine $leaseFlags)
    Assert-Equal $lease.rebuild 0
    Assert-Equal $lease.retained_while_open $true
    Assert-Equal $lease.after_close 0
    Assert-Equal $lease.retired_after_close $true
    if ($IsWindows) {
        [IO.File]::WriteAllText($source, $revised.Replace('width: 160px', 'width: 91px'))
        $null = Invoke-Checked $cli @('build', $game, 'main')
        Assert-Equal (Invoke-Game 'main').width 91
        [IO.File]::WriteAllText($source, $revised)
        $withdrawnSource = Join-Path $game 'ui/withdrawn.html'
        $withdrawnEntry = Join-Path $game 'yio/withdrawn.json'
        [IO.File]::WriteAllText($withdrawnSource, $revised)
        $null = Invoke-Checked $cli @('build', $game, 'withdrawn')
        $withdrawn = [IO.File]::ReadAllText($withdrawnEntry)
        [IO.File]::Delete($withdrawnSource)
        # The file stays readable, so entry publication reaches the final atomic rename.
        $held = [IO.File]::Open((Join-Path $library 'active.json'), 'Open', 'Read', 'Read')
        try {
            $null = Invoke-Checked $cli @('build', $game) 'active.json'
            Assert-Equal $LASTEXITCODE 2
            Assert-Equal (Invoke-Game 'main').width 91
            Assert-Equal ([IO.File]::ReadAllText($withdrawnEntry)) $withdrawn
            $snapshot = ($withdrawn | ConvertFrom-Json).resource_generation
            Assert-Equal (Test-Path -LiteralPath (Join-Path $library "generations/$snapshot/page.pkg.bin")) $true
        } finally { $held.Dispose() }
    }
    $good = [IO.File]::ReadAllText($package)
    [IO.File]::WriteAllText($source, $revised.Replace('width: 160px', 'width: banana'))
    $null = Invoke-Checked $cli @('build', $game) 'main.html'
    Assert-Equal ([IO.File]::ReadAllText($package)) $good
    [IO.File]::Delete($package)
    Invoke-Game 'main' '' 'res://yio/main.json'
    [IO.File]::WriteAllText($package, '{"format":1,"elements":[],"rules":[]}')
    Invoke-Game 'main' '' 'page needs one root div'

    $inventory = Join-Path $game 'ui/inventory.html'
    $after = [IO.File]::ReadAllText($inventory)
    $before = $after.Replace('background-color: #e8bc78; color: #19271e', 'background-color: #496453; color: #f1efdc')
    foreach ($revision in 'before','after') {
        $content = if ($revision -eq 'before') { $before } else { $after }
        $selectedColor = if ($revision -eq 'before') { '496453' } else { 'e8bc78' }
        [IO.File]::WriteAllText($inventory, $content)
        $preview = Invoke-Checked $cli @('preview', $game, 'inventory')
        $null = Invoke-Checked $cli @('build', $game, 'inventory')
        $capture = if ($CaptureDirectory) { "inventory-godot-$revision" }
        $result = Invoke-Game 'inventory' $capture
        Assert-Inventory $result $selectedColor
        if ($CaptureDirectory) {
            Assert-Equal $result.pixel $selectedColor
            $browserArgs = @((Join-Path $repo 'tests/consumer/browser.py'), $preview, (Join-Path $CaptureDirectory "inventory-browser-$revision.png"))
            if ($Browser) { $browserArgs += @('--browser', $Browser) }
            Assert-Inventory (Read-Result (Invoke-Checked 'python' $browserArgs)) $selectedColor
        }
    }
    $gameScript = Join-Path $game 'inventory.gd'
    [IO.File]::WriteAllText($gameScript, [IO.File]::ReadAllText($gameScript).Replace('野外手记', '任务手记'))
    Assert-Inventory (Invoke-Game 'inventory') 'e8bc78' '任务手记'
    'YIO_CONSUMER_OK'
} finally {
    Pop-Location
    if ($scratch.Parent.FullName -eq [IO.Path]::TrimEndingDirectorySeparator([IO.Path]::GetTempPath()) -and $scratch.Name.StartsWith('yio-consumer-')) {
        Remove-Item -LiteralPath $scratch.FullName -Recurse -Force
    }
}

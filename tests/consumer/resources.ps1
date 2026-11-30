param([string]$Cli, [string]$Scratch, [string]$Godot, [string]$CaptureDirectory)
$ErrorActionPreference = 'Stop'
$repo = Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
if ($CaptureDirectory) { $CaptureDirectory = [IO.Directory]::CreateDirectory($CaptureDirectory).FullName }
$game = [IO.Directory]::CreateDirectory((Join-Path $Scratch 'asset-game')).FullName
$ui = Join-Path $game 'ui'
$icons = [IO.Directory]::CreateDirectory((Join-Path $ui 'icons')).FullName
$fonts = [IO.Directory]::CreateDirectory((Join-Path $ui 'fonts')).FullName
$fixtures = Join-Path $repo 'examples/showcase/ui/res/fonts'
$evidence = [ordered]@{ specimen = 'E02'; frames = [ordered]@{}; rejections = [ordered]@{} }
$renderer = @('--headless')
$runner = $Godot
if ($CaptureDirectory) {
    $runner = 'python'
    $renderer = @((Join-Path $PSScriptRoot 'godot_capture.py'), $Godot, '--rendering-method', 'gl_compatibility')
}
[IO.File]::WriteAllText((Join-Path $game 'project.godot'), @"
config_version=5
[application]
run/main_scene="res://probe.tscn"
[display]
window/size/viewport_width=320
window/size/viewport_height=100
[rendering]
renderer/rendering_method="gl_compatibility"
"@)
[IO.File]::WriteAllText((Join-Path $game 'probe.tscn'), @"
[gd_scene load_steps=2 format=3]
[ext_resource type="Script" path="res://asset_probe.gd" id="1"]
[node name="Resources" type="Node2D"]
script = ExtResource("1")
"@)
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'asset_probe.gd') -Destination $game
function Invoke-Assets([string[]]$Arguments,[int]$Expected = 0) {
    $result = & $Cli --json --root $game @Arguments 2>(Join-Path $Scratch 'assets-error.txt')
    if ($LASTEXITCODE -ne $Expected) { throw "yio $Arguments returned $LASTEXITCODE. $result" }
    $result | ConvertFrom-Json
}
function Test-Frame([string]$Revision,[string]$Color,[string]$ExpectedFont,[int]$Fallbacks) {
    $argsAfter = @()
    if ($CaptureDirectory) {
        $argsAfter = @('--',(Join-Path $CaptureDirectory "resources-$Revision.png"))
    }
    $output = (& $runner @renderer --path $game --quit-after 200 @argsAfter 2>&1 | Out-String)
    if ($LASTEXITCODE -or $output -notmatch '(?m)^YIO_ASSETS (.+)$') {throw "Godot assets: $output"}
    $sample = $Matches[1] | ConvertFrom-Json
    if ($sample.font -notmatch $ExpectedFont -or $sample.fallbacks -ne $Fallbacks) {throw "Unexpected font: $($sample|ConvertTo-Json -Depth 5)"}
    $evidence.frames[$Revision] = $sample
    $sample | Add-Member -Name active_sha256 -MemberType NoteProperty -Value (Get-FileHash -LiteralPath $active).Hash
    $sample | Add-Member -Name image_sha256 -MemberType NoteProperty -Value (Get-FileHash -LiteralPath (Join-Path $icons 'a.png')).Hash
    for ($i=0; $i -lt 3; $i++) {
        $s=$sample.samples[$i]
        if ($s.loads -ne $i+1 -or $s.evictions -ne $i -or $s.resident -ne 1) {throw "Texture lifetime: $($sample|ConvertTo-Json -Depth 5)"}
        $pixel=if($i -eq 1){'ddb05c'}else{$Color}
        if($CaptureDirectory -and $s.pixel -ne $pixel){throw "Frame $i pixel $($s.pixel), expected $pixel"}
    }
}
$null=Invoke-Assets @('init')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets/moss.png') -Destination (Join-Path $icons 'a.png')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets/amber.png') -Destination (Join-Path $icons 'b.png')
Copy-Item -LiteralPath (Join-Path $fixtures 'DejaVuSans.ttf') -Destination $fonts
Copy-Item -LiteralPath (Join-Path $fixtures 'wqy-microhei.ttc') -Destination $fonts
[IO.File]::WriteAllText((Join-Path $ui 'gallery.html'), '<div style="display:flex"><img src="icons/a.png"><img src="icons/b.png"></div>')
$null=Invoke-Assets @('atlas','set','icons','--dir','icons','--size','32','--padding','2','--standalone')
$null=Invoke-Assets @('font','set','UI','fonts/DejaVuSans.ttf','--default')
$null=Invoke-Assets @('font','set','CJK','fonts/wqy-microhei.ttc','--fallback')
$built=Invoke-Assets @('build')
$active=$built.path
$good=[IO.File]::ReadAllText($active)
[IO.File]::WriteAllText((Join-Path $game 'first-active.json'), $good)
if($built.catalog.pages.main -notcontains 'gallery' -or $built.catalog.fonts.Count -ne 2){ throw 'Incomplete runtime catalog' }
Test-Frame 'first' '38734d' 'DejaVu' 1
function Test-Rollback([string]$Code) {
    $bad=Invoke-Assets @('build') 1
    if ($Code -notin $bad.diagnostics.code -or [IO.File]::ReadAllText($active) -cne $good) {throw "Rollback $Code failed: $($bad|ConvertTo-Json -Depth 6)"}
    $evidence.rejections[$Code] = (Get-FileHash -LiteralPath $active -Algorithm SHA256).Hash
}
$null=Invoke-Assets @('atlas','set','icons','--dir','icons','--size','8','--padding','1')
Test-Rollback 'AtlasImageOverflow'
$null=Invoke-Assets @('atlas','set','icons','--dir','icons','--size','32','--padding','2','--standalone')
$null=Invoke-Assets @('atlas','set','overlap','--dir','icons')
Test-Rollback 'SpriteAtlasConflict'
$null=Invoke-Assets @('atlas','remove','overlap')
$null=Invoke-Assets @('font','set','UI','fonts/missing.ttf','--default')
Test-Rollback 'FontFileMissing'
$null=Invoke-Assets @('font','remove','UI')
$null=Invoke-Assets @('font','set','CJK','fonts/wqy-microhei.ttc','--default')
[IO.File]::WriteAllText((Join-Path $ui 'gallery.html'), '<div><img src="icons/missing.png"></div>')
Test-Rollback 'SpriteMissingFromAtlas'
[IO.File]::WriteAllText((Join-Path $ui 'gallery.html'), '<div style="display:flex"><img src="icons/a.png"></div>')
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'assets/sky.png') -Destination (Join-Path $icons 'a.png') -Force
$null=Invoke-Assets @('build')
Test-Frame 'revised' '66b6c9' 'WenQuanYi' 0
$reload = (& $runner @renderer --path $game --quit-after 200 -- --hot 2>&1 | Out-String)
if ($LASTEXITCODE -or $reload -notmatch '(?m)^YIO_HOT (.+)$') {throw "Hot reload: $reload"}
$pair = $Matches[1] | ConvertFrom-Json
if ($pair.Count -ne 2 -or ($CaptureDirectory -and ($pair[0].pixel -ne '38734d' -or $pair[1].pixel -ne '66b6c9')) -or
    $pair[0].font -notmatch 'DejaVu' -or $pair[1].font -notmatch 'WenQuanYi' -or
    ($pair | Where-Object { $_.before -ne 0 -or $_.after -ne 1 })) { throw "Hot reload: $reload" }
$evidence.hotReload = $pair
$preview=Invoke-Assets @('preview','gallery')
if (![IO.File]::ReadAllText($preview.path).Contains('@font-face')) {throw 'Preview omitted registered font'}
if ($CaptureDirectory) {
    $evidence.revision = (git -C $repo rev-parse HEAD)
    $evidence.godot = (& $Godot --version)
    $evidence.cli_sha256 = (Get-FileHash -LiteralPath $Cli).Hash
    $evidence | ConvertTo-Json -Depth 7 | Set-Content -LiteralPath (Join-Path $CaptureDirectory 'E02.json') -Encoding utf8
}

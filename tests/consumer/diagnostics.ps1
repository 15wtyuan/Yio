param([string]$Cli,[string]$Game,[string]$Godot,[string]$Evidence,[string]$Browser)
$ErrorActionPreference='Stop'
if (!$Evidence) { $Evidence=Join-Path $Game 'verification' }
$Evidence=[IO.Directory]::CreateDirectory($Evidence).FullName
$repo=Split-Path (Split-Path $PSScriptRoot -Parent) -Parent
function Probe([string]$Name,[string[]]$Arguments,[int]$Expected=0,[switch]$FirstScreen){
    $output=Join-Path $Evidence $Name
    $scene = if ($FirstScreen) { @('--page','main/main') } else { @('--page','main/diag','--scene','res://probe.tscn') }
    $flags = @('--size','320x180','--out',$output) + $scene + $Arguments
    if ('--render' -in $Arguments) {
        $log = & python (Join-Path $PSScriptRoot 'godot_capture.py') --verify $Cli $Game $Godot @flags 2>&1 | Out-String
    } else {
        $log = & $Cli --root $Game verify --godot $Godot @flags 2>&1 | Out-String
    }
    if ($LASTEXITCODE -ne $Expected) {throw "Probe $Name returned $LASTEXITCODE. $log"}
    Get-Content -LiteralPath (Join-Path $output 'godot.json') -Raw | ConvertFrom-Json
}
$preview=(& $Cli --json --root $Game preview diag | ConvertFrom-Json).path
function Browser-Report([string]$Page,[string]$Dir,[string[]]$Ids=@('screen','copy','marker')) {
    $arguments=@((Join-Path $repo 'tools/browser-report.py'),$Page,$Dir,'--size','320x180','--ids') + $Ids
    if ($Browser) {$arguments+=@('--browser',$Browser)}
    & python @arguments
    if ($LASTEXITCODE) {throw 'Browser capture failed'}
}
$reference=Join-Path $Evidence 'reference'
Browser-Report $preview $reference
$first=(& $Cli --json --root $Game preview main | ConvertFrom-Json).path
$firstReference=Join-Path $Evidence 'first-browser'
Browser-Report $first $firstReference @('page','title','swatch')
$compare=@('--browser-report',(Join-Path $firstReference 'browser.json'))
$null=Probe 'first-headless' $compare -FirstScreen
$null=Probe 'first-render' (@('--render') + $compare) -FirstScreen
$headless=Probe 'headless' @('--click','buy','--expect','coins=1','--browser-report',(Join-Path $reference 'browser.json'))
if ($headless.mode -ne 'headless' -or $headless.events[0].id -ne 'buy') {throw 'Input did not hit buy'}
$screen=Probe 'rendered' @('--render','--click','buy','--expect','coins=1','--browser-report',(Join-Path $reference 'browser.json'))
if($screen.mode -ne 'rendered' -or !(Test-Path (Join-Path $Evidence 'rendered/godot.png'))) {throw 'Missing final rendered frame'}
$changed=Join-Path (Split-Path $preview -Parent) 'changed.html'
[IO.File]::WriteAllText($changed,[IO.File]::ReadAllText($preview).Replace('map map map map','map'))
$changedRef=Join-Path $Evidence 'changed'
Browser-Report $changed $changedRef
$layout=Probe 'wrong-lines' @('--browser-report',(Join-Path $changedRef 'browser.json')) 1
if('text' -notin $layout.issues.layer -or 'layout' -in $layout.issues.layer){throw 'Fixed-height line break was not isolated'}
$env:YIO_TEST_DISCONNECT='1'
try { $miss=Probe 'missing-handler' @('--click','buy','--expect','coins=1') 1 } finally { Remove-Item Env:YIO_TEST_DISCONNECT }
if ($miss.issues[0].layer -ne 'business' -or $miss.events[0].id -ne 'buy') {throw 'Missing handler was not isolated'}
$active=Get-Content -Raw (Join-Path $Game 'yio_resources/active.json') | ConvertFrom-Json
$atlasFile=Join-Path $Game "yio_resources/$($active.root)/atlas/icons.png"
$bytes=[IO.File]::ReadAllBytes($atlasFile)
try {
    [IO.File]::WriteAllBytes($atlasFile,[byte[]](0,1))
    $broken=Probe 'bad-atlas' @() 1
} finally {[IO.File]::WriteAllBytes($atlasFile,$bytes)}
if('resource' -notin $broken.issues.layer){throw 'Broken PNG was not isolated'}
'YIO_DIAGNOSTICS_OK'

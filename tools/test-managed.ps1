#requires -Version 7.0
param([string]$PackageDirectory,[string]$WorkDirectory,[string]$Godot,[ValidateSet('api','adapt','diagnostics','components','paint','type','input','interaction','animation','controls','list','world')][string]$Scenario = 'api',[string]$CaptureDirectory,[string]$Browser)
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
if (!$Godot) { $Godot = & (Join-Path $PSScriptRoot 'install-godot.ps1') -DotNet }
$Godot=(Resolve-Path -LiteralPath $Godot).Path
if (!$PackageDirectory) { $PackageDirectory=& (Join-Path $PSScriptRoot 'package-dev.ps1') -Profile debug }
$cli=Join-Path (Resolve-Path -LiteralPath $PackageDirectory) $(if($IsWindows){'yio.exe'}else{'yio'})
$temporary = !$WorkDirectory
$game = if ($temporary) { [IO.Directory]::CreateTempSubdirectory('yio-managed-').FullName } else {[IO.Directory]::CreateDirectory($WorkDirectory).FullName}
try {
    function Run([string[]]$Arguments) {
        $stdout = & $cli --root $game @Arguments
        if ($LASTEXITCODE) { throw "yio $Arguments failed: $stdout" }
    }
    $case=Join-Path $repo 'tests/consumer/managed'
    $script=switch($Scenario){'adapt'{'AdaptProbe'} 'diagnostics'{'DiagnosticGame'} 'components'{'ComponentProbe'} 'paint'{'PaintProbe'} 'type'{'TypeProbe'} 'input'{'InputProbe'} 'interaction'{'InteractionProbe'} 'animation'{'AnimationProbe'} 'controls'{'ControlsProbe'} 'list'{'ListProbe'} 'world'{'WorldProbe'} default{'GameProbe'}}
    Copy-Item -LiteralPath (Join-Path $case "$script.cs") -Destination $game -Force
    $scene=[IO.File]::ReadAllText((Join-Path $case 'probe.tscn')).Replace('GameProbe.cs',"$script.cs")
    [IO.File]::WriteAllText((Join-Path $game 'probe.tscn'),$scene)
    [IO.File]::WriteAllText((Join-Path $game 'project.godot'), @"
config_version=5
[application]
config/name="YioGame"
run/main_scene="res://probe.tscn"
[display]
window/size/viewport_width=320
window/size/viewport_height=180
[rendering]
renderer/rendering_method="gl_compatibility"
"@)
    Run @('init','--dotnet')
    $ui=Join-Path $game 'ui'
    $main = if ($Scenario -eq 'diagnostics') { Join-Path $repo 'crates/cli/templates/main.html' } else { Join-Path $case 'main.html' }
    Copy-Item -LiteralPath $main -Destination $ui -Force
    if ($Scenario -eq 'adapt') {Copy-Item -LiteralPath (Join-Path $case 'layout.html') -Destination $ui -Force}
    if ($Scenario -eq 'diagnostics') {Copy-Item -LiteralPath (Join-Path $case 'diag.html') -Destination $ui -Force}
    if ($Scenario -eq 'world') { foreach($name in 'world','overlay'){ Copy-Item -LiteralPath (Join-Path $case "$name.html") -Destination $ui -Force } }
    if ($Scenario -eq 'list') { Copy-Item -LiteralPath (Join-Path $case 'list.html') -Destination $ui -Force }
    if ($Scenario -eq 'controls') { Copy-Item -LiteralPath (Join-Path $case 'controls.html') -Destination $ui -Force }
    if ($Scenario -eq 'animation') { Copy-Item -LiteralPath (Join-Path $case 'animation.html') -Destination $ui -Force }
    if ($Scenario -eq 'input') { Copy-Item -LiteralPath (Join-Path $case 'input.html') -Destination $ui -Force }
    if ($Scenario -eq 'interaction') { Copy-Item -LiteralPath (Join-Path $case 'interaction.html') -Destination $ui -Force }
    if ($Scenario -eq 'type') {
        Copy-Item -LiteralPath (Join-Path $case 'type.html') -Destination $ui -Force
    }
    if ($Scenario -in 'input','type') {
        Copy-Item -LiteralPath (Join-Path $repo 'examples/showcase/ui/res/fonts/LXGWWenKai.ttf') -Destination $ui -Force
        Run @('font','set','Han','LXGWWenKai.ttf','--fallback')
    }
    if ($Scenario -eq 'paint') { Copy-Item -LiteralPath (Join-Path $case 'paint.html') -Destination $ui -Force }
    if ($Scenario -eq 'components') {
        Copy-Item -LiteralPath (Join-Path $case 'components') -Destination $ui -Recurse -Force
        Copy-Item -LiteralPath (Join-Path $case 'cards.html') -Destination $ui -Force
    }
    $icons=[IO.Directory]::CreateDirectory((Join-Path $ui 'icons')).FullName
    Copy-Item -LiteralPath (Join-Path $repo 'tests/consumer/assets/moss.png') -Destination (Join-Path $icons 'a.png') -Force
    Copy-Item -LiteralPath (Join-Path $repo 'tests/consumer/assets/amber.png') -Destination (Join-Path $icons 'b.png') -Force
    Copy-Item -LiteralPath (Join-Path $repo 'examples/showcase/ui/res/fonts/DejaVuSans.ttf') -Destination $ui -Force
    if ($Scenario -eq 'paint') {
        foreach ($name in 'frame.png','compass.png') {
            Copy-Item -LiteralPath (Join-Path $repo "tests/consumer/assets/$name") -Destination $icons -Force
        }
    }
    Run @('atlas','set','icons','--dir','icons','--size','64')
    Run @('font','set','Interface','DejaVuSans.ttf','--default')
    Run @('design','320','180','letterbox')
    Run @('build')
    $feed=Join-Path (Split-Path $Godot -Parent) 'GodotSharp/Tools/nupkgs'
    if (Test-Path -LiteralPath $feed) {
        $escaped=[Security.SecurityElement]::Escape($feed)
        [IO.File]::WriteAllText((Join-Path $game 'NuGet.Config'), "<configuration><packageSources><clear/><add key='Godot' value='$escaped'/></packageSources></configuration>")
    }
    Push-Location -LiteralPath $game
    try {
        & dotnet build YioGame.csproj --nologo -v:q
        if ($LASTEXITCODE) {throw 'Godot C# consumer build failed'}
    } finally { Pop-Location }
    if ($Scenario -eq 'diagnostics') {
        & (Join-Path $repo 'tests/consumer/diagnostics.ps1') -Cli $cli -Game $game -Godot $Godot -Evidence $CaptureDirectory -Browser $Browser
        return
    }
    $captureRunner = Join-Path $repo 'tests/consumer/godot_capture.py'
    $runner = $Godot
    $render = @('--headless')
    # Some probes read pixels, resize a native window, or exercise an IME even without saving a screenshot.
    $needsDisplay = $Scenario -in 'adapt','paint','type','world','input' -or
        ($CaptureDirectory -and $Scenario -in 'components','list','controls','animation') -or
        ($Scenario -eq 'interaction' -and $env:YIO_TEST_SYSTEM_CLIPBOARD -eq '1')
    if ($needsDisplay) {
        $runner = 'python'
        $render = @($captureRunner, $Godot, '--rendering-method', 'gl_compatibility')
    }
    if ($Scenario -in 'adapt','paint','type') { $render += @('--max-fps','120') }
    else { $render += @('--fixed-fps','60') }
    $flags=@()
    $marker = if ($Scenario -eq 'api') { 'YIO_MANAGED_OK inventory=2 label=Items 2 oldClicks=0 updateStopped=True' }
              else { "YIO_$($Scenario.ToUpperInvariant())_OK" }
    if ($CaptureDirectory) { $flags=@('--',[IO.Directory]::CreateDirectory($CaptureDirectory).FullName) }
    $log=(& $runner @render --log-file (Join-Path $game 'godot-test.log') --path $game --quit-after 900 @flags 2>&1 | Out-String)
    if ($LASTEXITCODE -or !$log.Contains($marker)) { throw $log }
    if ($Scenario -in 'paint','type','animation','controls','interaction' -and $CaptureDirectory) {
        $preview=(& $cli --json --root $game preview $Scenario | ConvertFrom-Json).path
        $arguments=@((Join-Path $repo "tests/consumer/${Scenario}_reference.py"),$preview,$CaptureDirectory)
        if($Browser){$arguments+=@('--browser',$Browser)}
        & python @arguments
        if($LASTEXITCODE){throw "Browser reference differs for $Scenario"}
    }
    if ($Scenario -eq 'components' -and $CaptureDirectory) {
        $out=[IO.Directory]::CreateDirectory($CaptureDirectory).FullName
        $preview=(& $cli --json --root $game preview cards | ConvertFrom-Json).path
        $arguments=@((Join-Path $repo 'tests/consumer/component_browser.py'),$preview,(Join-Path $out 'cards-browser.png'))
        if($Browser){$arguments+=@('--browser',$Browser)}
        & python @arguments
        if($LASTEXITCODE){throw 'Browser component verification failed'}
        & python $captureRunner --verify $cli $game $Godot --page main/cards --render --size 320x180 --out $out
        if($LASTEXITCODE){throw 'Godot component render verification failed'}
    }
    $log.Split([Environment]::NewLine) | Where-Object { $_.StartsWith($marker) }
} finally {
    if ($temporary -and (Split-Path $game -Parent) -eq ([IO.Path]::GetTempPath().TrimEnd([IO.Path]::DirectorySeparatorChar)) -and (Split-Path $game -Leaf) -like 'yio-managed-*') {
        Remove-Item -LiteralPath $game -Force -Recurse
    }
}

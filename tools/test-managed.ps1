#requires -Version 7.0
param([string]$PackageDirectory,[string]$WorkDirectory,[string]$Godot)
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
    Copy-Item -LiteralPath (Join-Path $case 'GameProbe.cs'),(Join-Path $case 'probe.tscn') -Destination $game -Force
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
    Copy-Item -LiteralPath (Join-Path $case 'main.html') -Destination $ui -Force
    $icons=[IO.Directory]::CreateDirectory((Join-Path $ui 'icons')).FullName
    Copy-Item -LiteralPath (Join-Path $repo 'tests/consumer/assets/moss.png') -Destination (Join-Path $icons 'a.png') -Force
    Copy-Item -LiteralPath (Join-Path $repo 'tests/consumer/assets/amber.png') -Destination (Join-Path $icons 'b.png') -Force
    Copy-Item -LiteralPath (Join-Path $repo 'crates/runtime/tests/fixtures/DejaVuSans.ttf') -Destination $ui -Force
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
    $log=(& $Godot --headless --log-file (Join-Path $game 'godot-test.log') --path $game --fixed-fps 60 --quit-after 480 2>&1 | Out-String)
    if ($LASTEXITCODE -or $log -notmatch '(?m)^YIO_MANAGED_OK inventory=2 label=Items 2 oldClicks=0 updateStopped=True') { throw $log }
    $log.Split([Environment]::NewLine) | Where-Object {$_ -like 'YIO_MANAGED_OK*'}
} finally {
    if ($temporary -and (Split-Path $game -Parent) -eq ([IO.Path]::GetTempPath().TrimEnd([IO.Path]::DirectorySeparatorChar)) -and (Split-Path $game -Leaf) -like 'yio-managed-*') {
        Remove-Item -LiteralPath $game -Force -Recurse
    }
}

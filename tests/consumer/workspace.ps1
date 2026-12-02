param([string]$Cli, [string]$Scratch)
$ErrorActionPreference = 'Stop'
$game = [IO.Directory]::CreateDirectory((Join-Path $Scratch 'workspace-game')).FullName
$session = Join-Path $Scratch 'designer'
$ui = Join-Path $Scratch 'ui sources'
[IO.File]::WriteAllText((Join-Path $game 'project.godot'), "config_version=5")
$branding = Join-Path $game 'ART.md'
[IO.File]::WriteAllText($branding, '游戏自己的规范')
function Run-Yio([string[]]$Arguments, [int]$Expected = 0) {
    $stderr = Join-Path $Scratch 'workspace-stderr.txt'
    $out = & $Cli --json @Arguments 2>$stderr
    if ($LASTEXITCODE -ne $Expected) { throw "yio $Arguments returned $LASTEXITCODE. $out $([IO.File]::ReadAllText($stderr))" }
    $out | ConvertFrom-Json
}
$null = Run-Yio @('init', $game, '--session', $session, '--ui', $ui)
$meta = Run-Yio @('version', '--root', $game)
if (-not $meta.cli -or $meta.host -ne $meta.cli) { throw 'Version agreement failed' }
$null = Run-Yio @('new', 'shop', '--root', $session)
$nested = [IO.Directory]::CreateDirectory((Join-Path $session 'tasks')).FullName
foreach ($root in $game,$session,$ui,$nested) {
    Push-Location -LiteralPath $root
    try {
        $list = Run-Yio @('list')
        if ($list.packages.Count -ne 2) { throw "Package discovery failed at $root" }
        $details = Run-Yio @('show', 'shop')
        if (-not $details.pages.main) { throw 'Package page was omitted' }
        $null = Run-Yio @('check', 'shop/main')
    } finally { Pop-Location }
}
$fencePage = Join-Path $ui 'shop/progress.html'
$sheet = Join-Path $ui 'shop/skin.css'
[IO.File]::WriteAllText($fencePage, '<link rel="stylesheet" href="skin.css"><style>.meter { display:flex; } [data-slot=fill] {height:100%;background-color:#abcdef;}</style><div role="progressbar" class="meter" aria-valuenow="30" style="width:64px"><div data-slot="fill" style="height:100%;background-color:#abcdef"></div></div>')
[IO.File]::WriteAllText($sheet, "/* 游戏皮肤
   色板 */
.meter {
  width: banana;
}")
$bad = Run-Yio @('check', 'shop/progress', '--root', $session) 1
$d = @($bad.diagnostics | Where-Object code -eq 'FenceBadCssValue')[0]
if ($d.file -ne 'shop/skin.css' -or $d.line -ne 4 -or $d.column -ne 3 -or $d.severity -ne 'error' -or !$d.help) { throw "Incomplete CSS diagnostic: $($bad | ConvertTo-Json -Depth 5)" }
if (Test-Path -LiteralPath (Join-Path $game 'yio')) { throw 'Check wrote build output' }
[IO.File]::WriteAllText($sheet, '.meter {width:120px;}')
$null = Run-Yio @('check', 'shop/progress', '--root', $session)
$null = Run-Yio @('build', 'shop/progress', '--root', $session)
if (!(Test-Path -LiteralPath (Join-Path $game 'yio/shop/progress.pkg.bin'))) { throw 'Missing compiled control template' }
$preview = Run-Yio @('preview', 'shop/progress', '--root', $session)
if (![IO.File]::ReadAllText($preview.path).Contains('<base href=')) { throw 'Missing authoring stylesheet base' }
if (!(Test-Path -LiteralPath (Join-Path $session '.yio/fence.md'))) { throw 'Missing consumer fence reference' }
$design = Run-Yio @('design', '1280', '720', 'fit-width', '--root', $game)
if ($design.design.w -ne 1280 -or $design.match_mode -ne 'fit-width') { throw 'Design settings lost' }
$source = Join-Path $ui 'main.html'
$edit = [IO.File]::ReadAllText($source).Replace('Yio 首屏', '自定义标题')
[IO.File]::WriteAllText($source, $edit)
$null = Run-Yio @('init', $game)
$null = Run-Yio @('scaffold', '--root', $nested)
$saved = Join-Path $game 'addons/yio/team.cfg'
[IO.File]::WriteAllText($saved, 'game settings')
$metaPath = Join-Path $game 'addons/yio/package.json'
$document = [IO.File]::ReadAllText($metaPath) | ConvertFrom-Json
$document.version = '0.0.0-test'
[IO.File]::WriteAllText($metaPath, ($document | ConvertTo-Json))
$drift = Run-Yio @('list', '--root', $game) 2
if ($drift.error -notmatch 'upgrade') { throw 'Missing version guidance' }
$null = Run-Yio @('upgrade', '--root', $nested)
if ([IO.File]::ReadAllText($source) -cne $edit -or [IO.File]::ReadAllText($saved) -cne 'game settings' -or [IO.File]::ReadAllText($branding) -cne '游戏自己的规范') { throw 'An update replaced a game file' }
if (-not (Test-Path -LiteralPath (Join-Path $session '.yio/使用说明.md'))) { throw 'Missing session instructions' }
$page = Run-Yio @('build', 'shop/main', '--root', $session)
if (-not (Test-Path -LiteralPath $page.path)) { throw 'Missing package page' }
[IO.File]::WriteAllText($source, $edit.Replace('160px','banana'))
$bad = Run-Yio @('check','--root',$ui) 1
if ($bad.error -notmatch 'main.html') { throw 'Missing validation source' }
$manifestPath = Join-Path $ui 'yio.workspace.json'
$manifest = Get-Content -Raw -LiteralPath $manifestPath | ConvertFrom-Json -AsHashtable
$manifest.fonts = @(@{family='Missing'; file='absent.ttf'})
[IO.File]::WriteAllText($manifestPath, ($manifest | ConvertTo-Json -Depth 10))
[IO.File]::WriteAllBytes($source, [byte[]](255))
foreach ($verb in 'check','preview','build') {
    $broken = Run-Yio @($verb,'main','--root',$ui) 2
    if ($broken.error -notmatch 'main.html' -or 'FontFileMissing' -notin $broken.diagnostics.code) {
        throw "Page read failure lost the source or prior font diagnostic: $($broken | ConvertTo-Json -Depth 5)"
    }
}

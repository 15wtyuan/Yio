#requires -Version 7.0
param([Parameter(Mandatory)][string]$TemplateDirectory,[string]$Archive,[switch]$Android)
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$version=(Get-Content (Join-Path $repo '.godot-version') -Raw).Trim()
$name="Godot_v$version-stable_mono_export_templates.tpz"
if(!$Archive){$Archive=Join-Path $repo ".tools/$name"}
if(!(Test-Path -LiteralPath $Archive)){
    $null=[IO.Directory]::CreateDirectory((Split-Path $Archive -Parent))
    Invoke-WebRequest "https://github.com/godotengine/godot/releases/download/$version-stable/$name" -OutFile $Archive -MaximumRetryCount 2
}
$expected=(Get-Content (Join-Path $PSScriptRoot 'godot.sha256') | Where-Object { $_.EndsWith("  $name") }) -split '  '
if((Get-FileHash -LiteralPath $Archive).Hash -ne $expected[0]){throw "Invalid SHA-256 for $name"}
$zip=[IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Archive).Path)
try{
    $out=[IO.Directory]::CreateDirectory((Join-Path $TemplateDirectory "$version.stable.mono")).FullName
    $names=if($IsWindows){@('windows_debug_x86_64.exe','windows_release_x86_64.exe','windows_debug_x86_64_console.exe','windows_release_x86_64_console.exe')}else{@('linux_debug.x86_64','linux_release.x86_64')}
    if($Android){$names=@('android_source.zip')}
    foreach($file in @('version.txt')+$names){
        $target=Join-Path $out $file
        [IO.Compression.ZipFileExtensions]::ExtractToFile($zip.GetEntry("templates/$file"),$target,$true)
        if($IsLinux -and -not $Android -and $file -ne 'version.txt'){chmod +x $target}
    }
    $out
}finally{$zip.Dispose()}

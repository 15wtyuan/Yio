#requires -Version 7.0
param([string]$OutputDirectory,[string]$Python='python',[ValidateSet('debug','release')][string]$Profile='release',[string]$AndroidLibraries)
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
if(!$OutputDirectory){$OutputDirectory=Join-Path $repo 'target/releases'}
$out=[IO.Directory]::CreateDirectory($OutputDirectory).FullName
$packages=(& cargo metadata --manifest-path (Join-Path $repo 'Cargo.toml') --no-deps --format-version 1 | ConvertFrom-Json).packages
if($LASTEXITCODE){throw 'cargo metadata failed'}
$version=($packages | Where-Object name -eq 'yio').version
$platform=if($IsWindows){'windows'}elseif($IsLinux){'linux'}else{throw 'The M1 kit targets Windows and Linux x64.'}
$name="yio-$version-$platform-x64"
$scratch=[IO.Directory]::CreateTempSubdirectory('yio-kit-')
try {
    $kit=Join-Path $scratch.FullName $name
    $null=& (Join-Path $PSScriptRoot 'package-dev.ps1') -Profile $Profile -OutputDirectory $kit
    if ($AndroidLibraries) {
        foreach ($abi in 'arm64-v8a','x86_64') {
            $dest = [IO.Directory]::CreateDirectory((Join-Path $kit "android/$abi"))
            Copy-Item -LiteralPath (Join-Path $AndroidLibraries "$abi/libyio_godot.so") -Destination $dest.FullName
        }
    }
    $null=& (Join-Path $PSScriptRoot 'package-packer.ps1') -OutputDirectory $kit -Python $Python
    $revision = git -C $repo rev-parse HEAD
    if ($LASTEXITCODE) { throw 'Cannot identify the source revision' }
    $null=& $Python (Join-Path $PSScriptRoot 'verify-kit.py') $kit --seal $version --revision $revision --godot (Get-Content (Join-Path $repo '.godot-version') -Raw).Trim()
    if($LASTEXITCODE){throw 'Kit version or consumption contract failed'}
    if($IsWindows){
        $archive=Join-Path $out "$name.zip"
        Compress-Archive -LiteralPath $kit -DestinationPath $archive -Force
    }else{
        $archive=Join-Path $out "$name.tar.gz"
        & tar -czf $archive -C $scratch.FullName $name
        if($LASTEXITCODE){throw 'Archive failed'}
    }
    $hash=(Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$archive.sha256","$hash  $([IO.Path]::GetFileName($archive))`n")
    $archive
} finally {
    if($scratch.Exists -and $scratch.Parent.FullName -eq [IO.Path]::GetTempPath().TrimEnd([IO.Path]::DirectorySeparatorChar)){
        $scratch.Delete($true)
    }
}

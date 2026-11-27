#requires -Version 7.0
param([Parameter(Mandatory)][string]$OutputDirectory,[string]$Python='python')
$ErrorActionPreference='Stop'
$repo=Split-Path $PSScriptRoot -Parent
$out=[IO.Directory]::CreateDirectory($OutputDirectory).FullName
$work=[IO.Directory]::CreateDirectory((Join-Path $repo 'target/packer-build')).FullName
$metadata=& cargo metadata --manifest-path (Join-Path $repo 'Cargo.toml') --format-version 1 --no-deps | ConvertFrom-Json
if($LASTEXITCODE){throw 'Cargo metadata failed'}
$version=($metadata.packages | Where-Object name -eq 'yio').version
$stamp=Join-Path $work 'packer-version.txt'
[IO.File]::WriteAllText($stamp,$version)
$arguments=@('-m','PyInstaller','--noconfirm','--onefile','--windowed','--log-level','WARN',
    '--name','yio-packer','--distpath',$out,'--workpath',(Join-Path $work 'work'),'--specpath',$work,
    '--add-data',"${stamp}:.",(Join-Path $repo 'tools/packer/app.py'))
& $Python @arguments
if($LASTEXITCODE){throw 'Install tools/packer/requirements-build.txt into a Python with Tk support, then rerun package-packer.ps1.'}
Join-Path $out $(if($IsWindows){'yio-packer.exe'}else{'yio-packer'})

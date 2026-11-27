#requires -Version 7.0
param([switch]$DotNet)
$ErrorActionPreference = 'Stop'
$repoRoot = Split-Path $PSScriptRoot -Parent
$version = (Get-Content -LiteralPath (Join-Path $repoRoot '.godot-version') -Raw).Trim()
$stem = "Godot_v${version}-stable"

if ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture -ne 'X64') {
    throw 'Install the pinned Godot release for your architecture and set GODOT_BIN to its executable.'
}
if ($IsWindows) {
    $archive = "${stem}_win64.exe.zip"
    $executable = "${stem}_win64_console.exe"
} elseif ($IsLinux) {
    $archive = "${stem}_linux.x86_64.zip"
    $executable = "${stem}_linux.x86_64"
} else {
    throw 'Install the pinned Godot release for your OS and set GODOT_BIN to its executable.'
}

if ($DotNet) {
    $platform = if ($IsWindows) { 'win64' } else { 'linux_x86_64' }
    $archive = "${stem}_mono_${platform}.zip"
    $executable = if ($IsWindows) { "${stem}_mono_win64_console.exe" } else { "${stem}_mono_linux.x86_64" }
}

$cache = [IO.Directory]::CreateDirectory((Join-Path $repoRoot '.tools/godot')).FullName
$install = Join-Path $cache ([IO.Path]::GetFileNameWithoutExtension($archive))
$binary = Join-Path $install $executable
if (Test-Path -LiteralPath $binary -PathType Leaf) {
    return $binary
}

$checksums = Get-Content -LiteralPath (Join-Path $PSScriptRoot 'godot.sha256') -Raw
$match = [regex]::Match($checksums, "(?m)^([0-9a-f]{64})  $([regex]::Escape($archive))\r?$")
if (-not $match.Success) {
    throw "Missing SHA-256 for $archive in tools/godot.sha256"
}

$staging = [IO.Directory]::CreateDirectory((Join-Path $cache ([guid]::NewGuid().ToString('N'))))
try {
    $zip = Join-Path $staging.FullName $archive
    $url = "https://github.com/godotengine/godot/releases/download/$version-stable/$archive"
    Invoke-WebRequest -Uri $url -OutFile $zip -MaximumRetryCount 2
    if ((Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash -ne $match.Groups[1].Value) {
        throw "SHA-256 mismatch for $archive"
    }

    $unpacked = Join-Path $staging.FullName 'unpacked'
    Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
    if ($DotNet) { $unpacked = Join-Path $unpacked ([IO.Path]::GetFileNameWithoutExtension($archive)) }
    $candidate = Join-Path $unpacked $executable
    if (-not (Test-Path -LiteralPath $candidate -PathType Leaf)) {
        throw "Expected $executable in $archive"
    }
    if ($IsLinux) {
        chmod +x $candidate
        if ($LASTEXITCODE -ne 0) { throw "Unable to mark $candidate executable" }
    }
    try {
        [IO.Directory]::Move($unpacked, $install)
    } catch [IO.IOException] {
        if (-not (Test-Path -LiteralPath $binary -PathType Leaf)) { throw }
    }
} finally {
    if ($staging.Parent.FullName -eq $cache) {
        Remove-Item -LiteralPath $staging.FullName -Recurse -Force
    }
}
$binary

#Requires -Version 5.1
# Build only the player executable. Never package the target tree or a player install.
$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem

$root = Split-Path -Parent $PSScriptRoot
$target = Join-Path $root 'target'
$triple = 'x86_64-pc-windows-msvc'
$releases = Join-Path $target 'releases'
$stage = Join-Path $target ("survivors-" + [guid]::NewGuid())

Push-Location -LiteralPath $root
try {
    if ((Get-Content -LiteralPath 'Cargo.toml' -Raw) -notmatch '(?m)^version = "(\d+\.\d+\.\d+)"\s*$') {
        throw 'Invalid workspace version.'
    }
    $name = "Azeroth-Survivors-$($Matches[1])-Windows-x86_64.zip"
    cargo build --locked --release --no-default-features -p warcraft-survivors --target $triple --target-dir $target
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed ($LASTEXITCODE)" }

    $exe = Join-Path $target "$triple/release/warcraft-survivors.exe"
    # Check the PE signature, AMD64 machine, PE32+ format and Windows GUI subsystem.
    $reader = [IO.BinaryReader]::new([IO.File]::OpenRead($exe))
    try {
        if ($reader.ReadUInt16() -ne 0x5a4d) { throw 'Missing MZ header.' }
        $reader.BaseStream.Position = 0x3c
        $pe = $reader.ReadUInt32()
        $reader.BaseStream.Position = $pe
        if ($reader.ReadUInt32() -ne 0x4550 -or $reader.ReadUInt16() -ne 0x8664) {
            throw 'Expected a Windows x86_64 executable.'
        }
        $reader.BaseStream.Position = $pe + 24
        if ($reader.ReadUInt16() -ne 0x20b) { throw 'Expected PE32+.' }
        $reader.BaseStream.Position = $pe + 24 + 68
        if ($reader.ReadUInt16() -ne 2) { throw 'Expected the Windows GUI subsystem.' }
    } finally {
        $reader.Dispose()
    }

    $payload = Join-Path $stage 'payload'
    [void][IO.Directory]::CreateDirectory($payload)
    Copy-Item -LiteralPath $exe -Destination (Join-Path $payload 'Azeroth-Survivors.exe')
    $instructions = @'
艾泽拉斯肉鸽 · Windows x64
本包不含游戏素材。请先解压，再双击 Azeroth-Survivors.exe。
请自备魔兽世界 1.12.1（5875）客户端。将 Data 文件夹放在程序旁，或按引导选择本机目录。
存档默认保存在 %APPDATA%\Azeroth Survivors\benilla-config。
如需便携存档，请在首次启动前于程序旁新建可写的 benilla-config 文件夹。
若无法显示中文，可将环境变量 WOW_CJK_FONT 设为单面中文 .ttf 字体的完整路径。
'@
    [IO.File]::WriteAllText((Join-Path $payload '使用说明.txt'), $instructions, [Text.Encoding]::UTF8)
    $archive = Join-Path $stage $name
    [IO.Compression.ZipFile]::CreateFromDirectory(
        $payload, $archive, [IO.Compression.CompressionLevel]::Optimal, $false, [Text.Encoding]::UTF8)
    $zip = [IO.Compression.ZipFile]::OpenRead($archive)
    try {
        if ($zip.Entries.Count -ne 2 -or !$zip.GetEntry('Azeroth-Survivors.exe') -or !$zip.GetEntry('使用说明.txt')) {
            throw 'Unexpected Windows ZIP contents.'
        }
    } finally {
        $zip.Dispose()
    }
    $digest = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    [IO.File]::WriteAllText("$archive.sha256", "$digest  $name`n", [Text.Encoding]::ASCII)
    [void][IO.Directory]::CreateDirectory($releases)
    Move-Item -LiteralPath $archive, "$archive.sha256" -Destination $releases -Force
    Write-Host "Local release: target/releases/$name"
} finally {
    Pop-Location
    if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
}

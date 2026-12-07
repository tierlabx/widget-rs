<#
.SYNOPSIS
    将指定 JS 扩展目录打包为插件市场标准 .zip 分发包，并输出 SHA-256 与索引 JSON 片段
.EXAMPLE
    powershell -ExecutionPolicy Bypass -File scripts/pack_extension.ps1 -ExtensionDir extensions/clock
#>
param(
    [Parameter(Mandatory = $true)]
    [string]$ExtensionDir,
    [string]$OutputDir = "marketplace/packages",
    [string]$DownloadUrl = ""
)

$ErrorActionPreference = "Stop"
try { [Console]::OutputEncoding = [System.Text.Encoding]::UTF8 } catch {}

$repoRoot = Split-Path -Parent $PSScriptRoot
$extPath = if ([System.IO.Path]::IsPathRooted($ExtensionDir)) {
    $ExtensionDir
} else {
    Join-Path $repoRoot $ExtensionDir
}

if (-not (Test-Path $extPath -PathType Container)) {
    throw "扩展目录不存在: $extPath"
}

$manifestFile = @("manifest.json", "widget.json", "gpui-shell.json") |
    ForEach-Object { Join-Path $extPath $_ } |
    Where-Object { Test-Path $_ -PathType Leaf } |
    Select-Object -First 1

if (-not $manifestFile) {
    throw "扩展目录缺少 manifest.json / widget.json / gpui-shell.json: $extPath"
}

$manifest = Get-Content -Path $manifestFile -Raw -Encoding UTF8 | ConvertFrom-Json
if (-not $manifest.id -or -not $manifest.name) {
    throw "清单缺少必需字段 id 或 name: $manifestFile"
}

$entryName = if ($manifest.entry) { $manifest.entry } elseif ($manifest.main) { $manifest.main } else { "main.js" }
$entryPath = Join-Path $extPath $entryName
if (-not (Test-Path $entryPath -PathType Leaf)) {
    throw "扩展缺少脚本入口文件: $entryPath"
}

$outRoot = if ([System.IO.Path]::IsPathRooted($OutputDir)) {
    $OutputDir
} else {
    Join-Path $repoRoot $OutputDir
}
New-Item -ItemType Directory -Force -Path $outRoot | Out-Null

$zipPath = Join-Path $outRoot "$($manifest.id).zip"
if (Test-Path $zipPath) {
    Remove-Item -Path $zipPath -Force
}

Add-Type -AssemblyName System.IO.Compression
Add-Type -AssemblyName System.IO.Compression.FileSystem
$zip = [System.IO.Compression.ZipFile]::Open($zipPath, [System.IO.Compression.ZipArchiveMode]::Create)
try {
    $files = Get-ChildItem -Path $extPath -Recurse -File | Where-Object {
        $_.Name -ne "config.json" -and $_.Extension -ne ".part"
    }
    foreach ($file in $files) {
        $rel = $file.FullName.Substring($extPath.Length).TrimStart('\', '/').Replace('\', '/')
        [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
            $zip,
            $file.FullName,
            $rel,
            [System.IO.Compression.CompressionLevel]::Optimal
        ) | Out-Null
    }
} finally {
    $zip.Dispose()
}

$hash = (Get-FileHash -Path $zipPath -Algorithm SHA256).Hash.ToLowerInvariant()
$sizeBytes = (Get-Item -Path $zipPath).Length
$version = if ($manifest.version) { [string]$manifest.version } else { "1.0.0" }
$author = if ($manifest.author) { [string]$manifest.author } else { "社区开发者" }
$description = if ($manifest.description) { [string]$manifest.description } else { "" }
$icon = if ($manifest.icon) { [string]$manifest.icon } else { "WindowMaximize" }
$tags = if ($manifest.tags) { [string[]]@($manifest.tags) } else { $null }
$permissions = if ($manifest.permissions) { [string[]]@($manifest.permissions) } else { $null }
$normalizedOut = $OutputDir.Replace('\', '/').TrimEnd('/')
$defaultRemoteUrl = if ($normalizedOut -eq "marketplace/packages" -or $normalizedOut.EndsWith("/marketplace/packages")) {
    "https://raw.githubusercontent.com/tierlabx/widget-rs/main/marketplace/packages/$($manifest.id).zip"
} else {
    "https://github.com/tierlabx/widget-rs/releases/latest/download/ext_$($manifest.id).zip"
}
$finalUrl = if ($DownloadUrl) { $DownloadUrl } else { $defaultRemoteUrl }

$snippet = [ordered]@{
    id              = [string]$manifest.id
    name            = [string]$manifest.name
    version         = $version
    author          = $author
    description     = $description
    icon            = $icon
    min_app_version = "0.10.4"
    homepage        = if ($manifest.homepage) { [string]$manifest.homepage } else { "https://github.com/tierlabx/widget-rs" }
    download_url    = $finalUrl
    mirror_urls     = @("https://cdn.jsdelivr.net/gh/tierlabx/widget-rs@main/marketplace/packages/$($manifest.id).zip")
    sha256          = $hash
    size_bytes      = $sizeBytes
}
if ($tags) { $snippet["tags"] = $tags }
if ($permissions) { $snippet["permissions"] = $permissions }

Write-Host "打包完成: $zipPath" -ForegroundColor Green
Write-Host "文件大小: $sizeBytes bytes"
Write-Host "SHA-256 : $hash"
Write-Host ""
Write-Host "=== marketplace.json 条目片段 ===" -ForegroundColor Cyan
$snippet | ConvertTo-Json -Depth 4

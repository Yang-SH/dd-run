# 便携包（portable zip）构建——**单一来源**。
#
# 背景（2026-10-17 收口批）：zip 此前只存在于 release.yml 的 pwsh 内联步骤里，
# 本地 `bash tools/package.sh` 只产出 exe，导致「本地重打包」与「Release 附件」
# 成员集合不一致，每次都要手工补 zip。本脚本把该逻辑抽为单一来源，
# package.sh（Windows 分支）与 release.yml 都调它。
#
# 布局（解压即用，2026-12-25 起单文件）：
#   dd-run-<ver>.exe
#
# 文件搜索并入内置 in-process 后，随包 sidecar（`extensions.d/` 清单与 sidecar
# 可执行文件）已退役，便携包只含宿主单 exe；第三方扩展由用户自行放进
# 数据目录或 exe 同目录的 `extensions.d/`。
#
# ⚠️ 条目名一律**正斜杠**：`Compress-Archive` 写反斜杠会被解压工具当成文件名
# 字符，故显式用 .NET `ZipArchive::CreateEntryFromFile`。
#
# 用法：
#   pwsh -NoProfile -File tools/portable_zip.ps1            # 版本取自 Cargo.toml
#   pwsh -NoProfile -File tools/portable_zip.ps1 -Version 0.2.1
#   pwsh -NoProfile -File tools/portable_zip.ps1 -Quiet      # 只产包不回显条目
# 退出码：0 成功；1 缺宿主 exe 等前置不满足。
[CmdletBinding()]
param(
  [string]$Version,
  [switch]$Quiet
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$root = Split-Path -Parent $PSScriptRoot   # 仓库根
Push-Location $root
try {
  if (-not $Version) {
    $m = Select-String -Path "Cargo.toml" -Pattern '^version = "(.+)"'
    if (-not $m) { throw "无法从根 Cargo.toml（workspace 单一来源）解析版本" }
    $Version = $m.Matches[0].Groups[1].Value
  }

  $exe = "dist/dd-run-$Version.exe"
  $sidecarDir = "dist/extensions.d"
  $zip = "dist/dd-run-$Version-portable.zip"

  if (-not (Test-Path $exe -PathType Leaf)) {
    throw "缺必需成员：$exe（先跑 tools/package.sh）"
  }
  # extensions.d 已不随包分发：若 dist 里仍有残留目录（旧构建/手工放置），拒绝打包，
  # 避免把不明成员悄悄带进便携包。
  if (Test-Path $sidecarDir) {
    throw "dist 中残留 $sidecarDir（随包 sidecar 已退役），请清理后重跑 tools/package.sh"
  }

  if (Test-Path $zip) { Remove-Item $zip -Force }
  Add-Type -AssemblyName System.IO.Compression
  Add-Type -AssemblyName System.IO.Compression.FileSystem
  $archive = [System.IO.Compression.ZipFile]::Open($zip, [System.IO.Compression.ZipArchiveMode]::Create)
  try {
    [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
      $archive, $exe, "dd-run-$Version.exe",
      [System.IO.Compression.CompressionLevel]::Optimal) | Out-Null
  } finally {
    $archive.Dispose()
  }

  if ($Quiet) {
    Write-Host "portable zip: $zip"
  } else {
    $size = (Get-Item $zip).Length
    Write-Host "便携包已生成：$zip（$size B）"
    $z = [System.IO.Compression.ZipFile]::OpenRead((Resolve-Path $zip).Path)
    try {
      foreach ($e in $z.Entries) { Write-Host ("  {0}  {1} B" -f $e.FullName, $e.Length) }
      # 逆斜杠条目 = 解压错位隐患，直接失败
      $bad = @($z.Entries | Where-Object { $_.FullName.Contains('\') })
      if ($bad.Count) { throw "zip 含反斜杠条目名（$($bad.Count) 个）" }
      # 2026-12-25：单文件布局，只允许宿主 exe 一个条目。
      if ($z.Entries.Count -ne 1 -or $z.Entries[0].FullName -ne "dd-run-$Version.exe") {
        throw "便携包含非预期成员：$($z.Entries.FullName -join ', ')"
      }
    } finally {
      $z.Dispose()
    }
  }
} finally {
  Pop-Location
}
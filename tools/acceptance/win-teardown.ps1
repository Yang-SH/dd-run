# 机器腿验收 · 第 3 步：收尾与隔离复核（2026-12-09）
#
# 停掉隔离实例、复核真实用户数据哈希未变、记录清理结论。清单 §1.2 要求
# 「结束后恢复并复核」——这一步就是那个复核。
#
# 用法：
#   pwsh -File tools/acceptance/win-teardown.ps1 -Dir target\acceptance\p1-7-p1-14-20261209-120000
#
# 产物：cleanup.json
#   verdict = unchanged  真实 config/usage/history/trust 与开工前逐字节一致
#   verdict = changed    有文件被改动/新增/删除 → 验收结论无效，先排查再重跑
#
# 判定口径：只比对 preflight 记录过的四个文件（存在性 + SHA256 + 大小）；
# 不为「真实目录里出现了新文件」判失败（宿主日常运行本来会写日志/缓存）。

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Dir,
    [string]$Reason = '验收结束，按剧本收尾'
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

$sessionPath = Join-Path $Dir 'session.json'
if (-not (Test-Path -LiteralPath $sessionPath)) { throw "找不到 $sessionPath（这不是 win-preflight.ps1 建的验收目录？）" }
$session = Get-Content -LiteralPath $sessionPath -Raw | ConvertFrom-Json

$beforePath = Join-Path $Dir 'real-data-before\hashes.json'
if (-not (Test-Path -LiteralPath $beforePath)) { throw "找不到 $beforePath：没有开工快照就无法复核隔离" }
$before = Get-Content -LiteralPath $beforePath -Raw | ConvertFrom-Json

function Get-Sha256([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

$stopped = @()
if ($session.pid) {
    $proc = Get-Process -Id $session.pid -ErrorAction SilentlyContinue
    if ($proc) {
        Stop-Process -Id $session.pid -Force
        $stopped += $session.pid
        Start-Sleep -Milliseconds 500
    }
}
# 兜底：按验收目录路径匹配残留进程（同一份副本被重复拉起时 pid 会变）。
$appDir = Join-Path $Dir 'app'
foreach ($candidate in Get-Process -Name 'dd-run' -ErrorAction SilentlyContinue) {
    try {
        $path = $candidate.Path
    } catch {
        continue
    }
    if ($path -and $path.StartsWith($appDir, [StringComparison]::OrdinalIgnoreCase)) {
        Stop-Process -Id $candidate.Id -Force
        $stopped += $candidate.Id
    }
}

# ── 真数据复核 ──────────────────────────────────────────────────
$rows = foreach ($row in $before.files) {
    $path = Join-Path $before.source_dir $row.file
    $exists = Test-Path -LiteralPath $path
    $sha = if ($exists) { Get-Sha256 $path } else { $null }
    $size = if ($exists) { (Get-Item -LiteralPath $path).Length } else { $null }
    $same = ($exists -eq [bool]$row.exists) -and ($sha -eq $row.sha256)
    [ordered]@{
        file        = $row.file
        before_sha  = $row.sha256
        after_sha   = $sha
        before_size = $row.size
        after_size  = $size
        unchanged   = $same
    }
}

$changed = @($rows | Where-Object { -not $_.unchanged })
$result = [ordered]@{
    finished_at       = (Get-Date).ToString('o')
    leg               = $session.leg
    reason            = $Reason
    stopped_pids      = @($stopped | Sort-Object -Unique)
    real_data_checked = (Join-Path $before.source_dir '')
    files             = @($rows)
    changed_files     = @($changed | ForEach-Object { $_.file })
    verdict           = if ($changed.Count -eq 0) { 'unchanged' } else { 'changed' }
}

$outPath = Join-Path $Dir 'cleanup.json'
$result | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $outPath -Encoding utf8

Write-Host "[teardown] 停止进程：$(if ($stopped) { ($stopped | Sort-Object -Unique) -join ', ' } else { '无' })"
if ($changed.Count -eq 0) {
    Write-Host '[teardown] 真实用户数据逐字节未变（verdict=unchanged）'
} else {
    Write-Warning "[teardown] 真实用户数据被改动：$(($changed | ForEach-Object { $_.file }) -join ', ')（verdict=changed，本次验收结论无效）"
}
Write-Host "[teardown] 结论：$outPath"

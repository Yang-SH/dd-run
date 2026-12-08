<#
.SYNOPSIS
    P3 观察期的单次采样：一条命令同时采 V1（唤起时延）/ V3（白帧）/ V4（隐藏期 CPU·内存），
    每次运行追加一行 CSV，供连续多天累计成曲线。

.DESCRIPTION
    方案 docs/cloak-launcher-2026-12-07.md §10 P3 / §17.4。三个指标的口径与 §17.2 一致：

    - **V1 应用侧**（可优化量）：从日志读 `快速路径命中 … 耗时=Nµs（定位 / 揭开 / 抢前台）`，
      取总耗时。这是热键线程 cloak off + 抢前台的实测值，目标 ≤ 3ms。
    - **V1 屏幕侧**（旁证）：复用 `measure-show.ps1` 的屏幕差分，给出「按键到面板区域
      出现完整内容」的毫秒数。单次抓屏本身 25–30ms，读作「≤ 一个抓屏周期」。
      未命中快速路径（走 fallback）的轮次，日志里不会有 `快速路径命中` 行，按 `null` 记。
    - **V3 白帧**：同一轮里屏幕采样首次判定「已上屏」时，颜色种类 ≤ `BlankColors` 即记一次白帧。
    - **V4 隐藏期**：静置 `CpuSeconds` 秒，读进程 CPU 时间增量与工作集/私有提交。

    输出一行 CSV（UTF-8，无 BOM），列固定；文件不存在时先写表头。

.PARAMETER Rounds
    唤起/收起循环次数，默认 5。

.PARAMETER CpuSeconds
    隐藏期静置采样的秒数，默认 60（目标判据是「60s 增量 < 0.05s」）。

.PARAMETER SettleBeforeCpu
    采样 V4 前的静置秒数（等聚合/重绘余波停下），默认 5。

.PARAMETER Csv
    累计 CSV 路径，默认 `<repo>/docs/p3-curves.csv`。

.PARAMETER ProcessName
    进程名过滤，默认 `dd-run*`（兼容开发版与已装版）。

.EXAMPLE
    # 每天跑 3 次（早/午/晚），连续 3 天
    pwsh -NoProfile -File tools/probes/p3-curves.ps1 -Rounds 5

.NOTES
    前置：dd-run 在跑、热键已注册、面板在默认居中位置（`-Region*` 按实际位置/DPI 调整）。
    日志路径取 `%APPDATA%\dd-run\logs\dd-run.log`；无 DEBUG 行（未设 `DDRUN_LOG=debug`）
    时应用侧一栏为 `null`，此时只产出 V3/V4。
#>
[CmdletBinding()]
param(
    [int]$Rounds = 5,
    [int]$CpuSeconds = 60,
    [int]$SettleBeforeCpu = 5,
    [string]$Csv = '',
    [string]$ProcessName = 'dd-run*',
    [int]$RegionX = 700,
    [int]$RegionY = 300,
    [int]$RegionW = 250,
    [int]$RegionH = 140,
    [int]$DiffPercent = 10,
    [int]$BlankColors = 4
)

$ErrorActionPreference = 'Stop'
$repo = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Csv) { $Csv = Join-Path $repo 'docs\p3-curves.csv' }
$log = Join-Path $env:APPDATA 'dd-run\logs\dd-run.log'

$proc = Get-Process | Where-Object { $_.ProcessName -like $ProcessName } | Select-Object -First 1
if (-not $proc) { throw "未找到进程 $ProcessName：请先启动 dd-run。" }

# ── V1 应用侧：从日志取本轮的 `快速路径命中 … 耗时=Nµs` ──
function Get-FastPathMicros {
    param([datetime]$Since)
    if (-not (Test-Path $log)) { return @() }
    $out = @()
    foreach ($line in (Get-Content $log)) {
        if ($line -notmatch '快速路径命中') { continue }
        $ts = [datetimeoffset]::MinValue
        if (-not [datetimeoffset]::TryParse(($line -split ' ')[0], [cultureinfo]::InvariantCulture, [ref]$ts)) { continue }
        if ($ts.LocalDateTime -lt $Since) { continue }
        if ($line -match '耗时=(\d+)µs') { $out += [int]$Matches[1] }
    }
    , $out
}

# ── V4 隐藏期：先让交互余波（聚合/重绘）停下来，再测增量 ──
Start-Sleep -Seconds $SettleBeforeCpu
$cpu0 = $proc.TotalProcessorTime.TotalSeconds
Start-Sleep -Seconds $CpuSeconds
$proc.Refresh()
$cpuDelta = [math]::Round($proc.TotalProcessorTime.TotalSeconds - $cpu0, 3)
$wsMb = [int]($proc.WorkingSet64 / 1MB)
$privMb = [int]($proc.PrivateMemorySize64 / 1MB)

# ── V1 屏幕侧 + V3 白帧：复用 measure-show.ps1 的采样 ──
$since = (Get-Date).AddSeconds(-1)
$probeArgs = @(
    '-NoProfile', '-File', (Join-Path $PSScriptRoot 'measure-show.ps1'),
    '-Rounds', $Rounds, '-ProcessName', $ProcessName,
    '-RegionX', $RegionX, '-RegionY', $RegionY, '-RegionW', $RegionW, '-RegionH', $RegionH,
    '-DiffPercent', $DiffPercent, '-BlankColors', $BlankColors
)
$probe = & pwsh @probeArgs 2>&1 | Out-String
$paint = @()
foreach ($line in ($probe -split "`r?`n")) {
    # 表格行形如：`    1   43.00       1     100.00     31 dd-run     635,250-...`
    if ($line -match '^\s*(\d+)\s+([\d.]+)\s+(\d+)\s+([\d.]+)\s+(\d+)\s+(\S+)') {
        $paint += [pscustomobject]@{
            Round   = [int]$Matches[1]
            PaintMs = [int][double]$Matches[2]
            Colors  = [int]$Matches[5]
        }
    }
}
$paintMs = if ($paint.Count) { ($paint | ForEach-Object { $_.PaintMs }) -join ';' } else { '' }
$medianPaint = if ($paint.Count) { ($paint | ForEach-Object { $_.PaintMs } | Sort-Object)[[int]($paint.Count / 2)] } else { '' }
$blankFrames = @($paint | Where-Object { $_.Colors -le $BlankColors }).Count

$fast = Get-FastPathMicros -Since $since
$fastCsv = if ($fast.Count) { $fast -join ';' } else { 'null' }
$fastMedian = if ($fast.Count) { ($fast | Sort-Object)[[int]($fast.Count / 2)] } else { 'null' }
$hitRate = if ($Rounds -gt 0) { '{0}/{1}' -f $fast.Count, $Rounds } else { '0/0' }

# ── 追加一行 CSV ──
if (-not (Test-Path $Csv)) {
    $header = 'time,fast_path_hit,fast_us_median,fast_us_all,paint_ms_median,paint_ms_all,blank_frames,cpu_seconds,cpu_delta,ws_mb,priv_mb'
    Set-Content -LiteralPath $Csv -Value $header -Encoding utf8NoBOM
}
$row = @(
    (Get-Date).ToString('yyyy-MM-dd HH:mm:ss'),
    $hitRate,
    $fastMedian,
    $fastCsv,
    $medianPaint,
    $paintMs,
    $blankFrames,
    $CpuSeconds,
    $cpuDelta,
    $wsMb,
    $privMb
) -join ','
Add-Content -LiteralPath $Csv -Value $row -Encoding utf8NoBOM

[pscustomobject]@{
    Time           = (Get-Date).ToString('HH:mm:ss')
    FastPathHit    = $hitRate
    FastUsMedian   = $fastMedian
    PaintMsMedian  = $medianPaint
    BlankFrames    = $blankFrames
    CpuDelta60s    = $cpuDelta
    WorkingSetMb   = $wsMb
    PrivateMb      = $privMb
    Csv            = $Csv
} | Format-List

<#
.SYNOPSIS
    测量 dd-run「按下唤起热键 → 屏幕真的出现面板」的时延，并检测白帧/位置/前台。

.DESCRIPTION
    方案 docs/cloak-launcher-2026-12-07.md §9.2 的 V1/V3 探针（Windows only）。

    为什么用**屏幕采样**而不是日志时间戳：常驻窗口 + DWM cloak 下，真正的呈现由
    热键线程完成（cloak off 直接合成，不经过 egui 的 `ui()`），日志里的
    `快速路径命中` 只代表「已揭开」，不等于「用户已看到」。

    抓屏走 `CopyFromScreen` + `LockBits` 一次整块 `Marshal.Copy`（≈0.2ms），
    比对在编译好的 C# 里做——PowerShell 的 `Bitmap.GetPixel` 逐点循环会把
    单次采样拖到 10ms 以上，测出来的「上屏时延」里有一半是探针自己的开销。
    单次采样 ≈ `CopyFromScreen` 自身耗时（本机 3–6ms）。

    可见性判定（不依赖 cloak 读回，本机 `DwmGetWindowAttribute` 返回 E_INVALIDARG）：
    1. 状态信号用**前台进程**——唤起时 `activate_window` 会把 dd-run 抢到前台，
       收起时归还上一个窗口；据此把面板对齐到「隐藏」态；
    2. 隐藏态先采一份**基线**，唤起后逐次采样，与基线差异超过 `DiffPercent`
       即判定「面板已上屏」，差值比例即白帧的反面证据（空白帧 ≈ 基线）。

    结果仍应读作「≤N ms」：DWM 合成在 vblank 更新，屏幕采样天然滞后一帧左右。

.PARAMETER Hotkey
    SendKeys 语法，默认 '^ '（Ctrl+Space = 配置里的 MOD_CONTROL + VK_SPACE）。

.PARAMETER Rounds
    「隐藏 → 唤起」循环次数，默认 5。

.PARAMETER ProcessName
    进程名过滤，默认 `dd-run*`（同时匹配开发版 `dd-run` 与已装版 `dd-run-0.4.0`）。

.PARAMETER BlankColors
    采样区颜色种类 ≤ 该值视为纯色（空白/单色骨架）；内容帧通常 15–40 种。仅作参考输出。

.PARAMETER DiffPercent
    与隐藏基线不同的采样点占比超过该值即判定「已上屏」，默认 10（%）。

.EXAMPLE
    pwsh -File tools/probes/measure-show.ps1 -Rounds 5

.NOTES
    前置：dd-run 已在运行且热键已注册；脚本只发键 + 读屏，不改任何文件。
    DPI ≠ 100% 时 -RegionX/Y/W/H 需按物理像素给（面板尺寸 × DPI/96）。
#>
[CmdletBinding()]
param(
    [string]$Hotkey = '^ ',
    [int]$Rounds = 5,
    [string]$ProcessName = 'dd-run*',
    [int]$RegionX = 700,
    [int]$RegionY = 300,
    [int]$RegionW = 250,
    [int]$RegionH = 140,
    [int]$Step = 4,
    [int]$BlankColors = 4,
    [int]$DiffPercent = 10,
    [int]$SettleMs = 700,
    [int]$TimeoutMs = 500
)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms | Out-Null
Add-Type -AssemblyName System.Drawing | Out-Null

if (-not ('DdProbe.Win32' -as [type])) {
    Add-Type -Namespace DdProbe -Name Win32 -MemberDefinition @'
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern int GetWindowThreadProcessId(IntPtr hWnd, out int pid);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr hWnd, out RECT rect);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
[StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
'@
}

# 比对下沉到 C#（PowerShell 逐点循环会把粒度拖到 10ms+），抓屏仍走
# CopyFromScreen + LockBits —— 只做一次整块 Marshal.Copy，开销 ~0.2ms。
if (-not ('DdProbe.Grabber' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;

namespace DdProbe {
    public static class Grabber {
        /// 按 Step 像素抽样比较，返回不同点占比（%）
        public static double DiffPercent(byte[] a, byte[] b, int w, int h, int stride, int step) {
            if (a == null || b == null || a.Length != b.Length) return 100.0;
            long diff = 0, total = 0;
            for (int y = 0; y < h; y += step) {
                int row = y * stride;
                for (int x = 0; x < w; x += step) {
                    int i = row + x * 4;
                    total++;
                    if (a[i] != b[i] || a[i + 1] != b[i + 1] || a[i + 2] != b[i + 2]) diff++;
                }
            }
            return total == 0 ? 0.0 : Math.Round(100.0 * diff / total, 1);
        }

        /// 抽样区的不同颜色数（用于「纯色 = 空白帧」的旁证）
        public static int ColorCount(byte[] buf, int w, int h, int stride, int step) {
            if (buf == null) return 0;
            var set = new HashSet<int>();
            for (int y = 0; y < h; y += step) {
                int row = y * stride;
                for (int x = 0; x < w; x += step) {
                    int i = row + x * 4;
                    set.Add(buf[i] | (buf[i + 1] << 8) | (buf[i + 2] << 16));
                }
            }
            return set.Count;
        }
    }
}
'@
}

$proc = Get-Process | Where-Object { $_.ProcessName -like $ProcessName } | Select-Object -First 1
if (-not $proc) { throw "未找到进程 $ProcessName：请先启动面板。" }
$hwnd = $proc.MainWindowHandle
$ws = New-Object -ComObject WScript.Shell

# Ctrl+Space 走 keybd_event（微秒级、不夹带 SendKeys 自身的注入开销）；
# 其它组合退回 SendKeys（通用但每次要多花 10–20ms，测时就不可信了）。
function Send-Toggle {
    if ($Hotkey -eq '^ ') {
        [DdProbe.Win32]::keybd_event(0x11, 0, 0, [UIntPtr]::Zero)   # Ctrl down
        [DdProbe.Win32]::keybd_event(0x20, 0, 0, [UIntPtr]::Zero)   # Space down
        Start-Sleep -Milliseconds 1
        [DdProbe.Win32]::keybd_event(0x20, 0, 2, [UIntPtr]::Zero)   # Space up
        [DdProbe.Win32]::keybd_event(0x11, 0, 2, [UIntPtr]::Zero)   # Ctrl up
    } else {
        $ws.SendKeys($Hotkey)
    }
}

function Get-ForegroundName {
    $pidFg = 0
    [void][DdProbe.Win32]::GetWindowThreadProcessId([DdProbe.Win32]::GetForegroundWindow(), [ref]$pidFg)
    (Get-Process -Id $pidFg -ErrorAction SilentlyContinue).ProcessName
}

function Get-Snapshot {
    $bmp = New-Object System.Drawing.Bitmap -ArgumentList $RegionW, $RegionH, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    try {
        $g.CopyFromScreen($RegionX, $RegionY, 0, 0, $bmp.Size)
        $rect = New-Object System.Drawing.Rectangle -ArgumentList 0, 0, $RegionW, $RegionH
        $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $buf = New-Object byte[] ($data.Stride * $RegionH)
            [System.Runtime.InteropServices.Marshal]::Copy($data.Scan0, $buf, 0, $buf.Length)
            , @{ Buf = $buf; Stride = $data.Stride }
        } finally { $bmp.UnlockBits($data) }
    } finally { $g.Dispose(); $bmp.Dispose() }
}

function Save-Snapshot {
    # 判定「白帧」时把那一帧落盘留证（PS 侧逐行 Marshal.Copy，仅走一次，不计入测时）
    param($Snap, [string]$Path)
    $bmp = New-Object System.Drawing.Bitmap -ArgumentList $RegionW, $RegionH, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    try {
        $rect = New-Object System.Drawing.Rectangle -ArgumentList 0, 0, $RegionW, $RegionH
        $data = $bmp.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::WriteOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            for ($y = 0; $y -lt $RegionH; $y++) {
                [System.Runtime.InteropServices.Marshal]::Copy(
                    $Snap.Buf, $y * $Snap.Stride,
                    [IntPtr]::Add($data.Scan0, $y * $data.Stride), $RegionW * 4)
            }
        } finally { $bmp.UnlockBits($data) }
        $bmp.Save($Path, [System.Drawing.Imaging.ImageFormat]::Png)
    } finally { $bmp.Dispose() }
}

# ── 对齐到隐藏态：dd-run 占据前台 = 面板正显示，按一次收起 ──
for ($try = 1; $try -le 3; $try++) {
    if ((Get-ForegroundName) -ne $proc.ProcessName) { break }
    Send-Toggle
    Start-Sleep -Milliseconds $SettleMs
}
if ((Get-ForegroundName) -eq $proc.ProcessName) { throw '无法把面板对齐到隐藏态（热键未生效？）' }

$results = @()
for ($i = 1; $i -le $Rounds; $i++) {
    $base = Get-Snapshot
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    Send-Toggle

    $firstMs = -1; $firstDiff = 0; $firstColors = 0; $fgAtPaint = ''; $samples = 0
    while ($sw.Elapsed.TotalMilliseconds -lt $TimeoutMs) {
        $snap = Get-Snapshot
        $elapsed = $sw.Elapsed.TotalMilliseconds
        $samples++
        $diff = [DdProbe.Grabber]::DiffPercent($base.Buf, $snap.Buf, $RegionW, $RegionH, $snap.Stride, $Step)
        if ($diff -ge $DiffPercent) {
            $firstMs = [math]::Round($elapsed)
            $firstDiff = $diff
            $firstColors = [DdProbe.Grabber]::ColorCount($snap.Buf, $RegionW, $RegionH, $snap.Stride, $Step)
            $fgAtPaint = Get-ForegroundName
            if ($firstColors -le $BlankColors) {
                # 判成「白帧」时留证：否则事后无法区分「真的空白」与「探针抓错区域」
                $shot = Join-Path $PSScriptRoot ("..\..\target\probe-blank-{0}.png" -f $i)
                try { Save-Snapshot -Snap $snap -Path $shot; Write-Host "  白帧留证：$shot" } catch { Write-Host "  白帧留证失败：$($_.Exception.Message)" }
            }
            break
        }
    }
    $sw.Stop()

    $rect = New-Object DdProbe.Win32+RECT
    [void][DdProbe.Win32]::GetWindowRect($hwnd, [ref]$rect)
    $results += [pscustomobject]@{
        Round       = $i
        PaintMs     = if ($firstMs -lt 0) { ">$TimeoutMs" } else { $firstMs }
        Samples     = $samples
        DiffPercent = $firstDiff
        Colors      = $firstColors
        Foreground  = $fgAtPaint
        Rect        = "$($rect.Left),$($rect.Top)-$($rect.Right),$($rect.Bottom)"
    }

    # 收起，给下一轮一个干净的隐藏基线
    Send-Toggle
    Start-Sleep -Milliseconds $SettleMs
}

$results | Format-Table -AutoSize
$ok = @($results | Where-Object { $_.PaintMs -is [int] })
if ($ok.Count -gt 0) {
    $ms = $ok.PaintMs
    $avgSamples = [math]::Round(($ok.Samples | Measure-Object -Average).Average, 1)
    "首次上屏：min {0}ms / max {1}ms（每轮 {2} 次采样，读作「≤N ms」）" -f `
    (($ms | Measure-Object -Minimum).Minimum), (($ms | Measure-Object -Maximum).Maximum), $avgSamples
    $blank = @($results | Where-Object { $_.PaintMs -is [int] -and $_.Colors -le $BlankColors })
    "白帧：{0}" -f $(if ($blank.Count) { "检测到 $($blank.Count) 次" } else { '0（首帧即内容）' })
    $fgBad = @($results | Where-Object { $_.PaintMs -is [int] -and $_.Foreground -ne $proc.ProcessName })
    "抢前台：{0}" -f $(if ($fgBad.Count) { "$($fgBad.Count) 轮未拿到前台" } else { '每轮均拿到前台' })
}

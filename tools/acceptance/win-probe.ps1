# 机器腿验收 · 第 2 步：现场取证（2026-12-09）
#
# 每一步验收动作之后跑一次：把「当前前台窗口是谁、dd-run 面板在哪、在哪个
# 显示器、DPI 多少、完整性级别多少」拍成 JSON + PNG，落到验收目录里。
# 只读 + 截图，不改任何系统状态。
#
# 用法：
#   pwsh -File tools/acceptance/win-probe.ps1 -Dir target\acceptance\p1-7-p1-14-20261209-120000 -Label 01-before-switch
#
# 产物：probe-<label>.json / probe-<label>.png（窗口截图，PrintWindow 优先）
#
# 判据见 docs/acceptance-leg-runbook-2026-12-09.md：P1-7/P1-14 看
# `foreground.integrity_rid` 与 `panel.visible`；P1-11 看 `foreground.process`
# 是否被 dd-run 抢走；P1-12/P1-17 看 `panel.monitor.device` 与 `panel.dpi`。

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Dir,
    [Parameter(Mandatory = $true)][string]$Label
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest
Add-Type -AssemblyName System.Drawing

if (-not (Test-Path -LiteralPath $Dir)) { throw "验收目录不存在：$Dir（先跑 win-preflight.ps1）" }

if (-not ('DdRunAcceptance.Probe' -as [type])) {
    Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

namespace DdRunAcceptance {
    [StructLayout(LayoutKind.Sequential)]
    public struct RECT { public int Left, Top, Right, Bottom; }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct MONITORINFOEX {
        public int cbSize; public RECT rcMonitor; public RECT rcWork; public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string szDevice;
    }

    [StructLayout(LayoutKind.Sequential)]
    struct SID_AND_ATTRIBUTES { public IntPtr Sid; public uint Attributes; }

    [StructLayout(LayoutKind.Sequential)]
    struct TOKEN_USER { public SID_AND_ATTRIBUTES User; }

    public class WindowFacts {
        public long hwnd;
        public string title;
        public int pid;
        public string process;
        public int integrity_rid;
        public bool visible;
        public RECT rect;
        public string monitor;
        public int dpi;
        public string exe;
        public string wnd_class;
    }

    public static class Probe {
        [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hwnd, StringBuilder text, int max);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hwnd, StringBuilder text, int max);
        [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
        [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hwnd);
        [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr hwnd, out RECT rect);
        [DllImport("user32.dll")] static extern uint GetDpiForWindow(IntPtr hwnd);
        [DllImport("user32.dll")] static extern IntPtr MonitorFromWindow(IntPtr hwnd, uint flags);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr monitor, ref MONITORINFOEX info);
        [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr hwnd, IntPtr hdc, uint flags);
        [DllImport("kernel32.dll")] static extern IntPtr OpenProcess(uint access, bool inherit, uint pid);
        [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);
        [DllImport("advapi32.dll")] static extern bool OpenProcessToken(IntPtr process, uint access, out IntPtr token);
        [DllImport("advapi32.dll")] static extern bool GetTokenInformation(IntPtr token, int infoClass, IntPtr buffer, uint length, out uint returned);
        [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthority(IntPtr sid, uint index);
        [DllImport("advapi32.dll")] static extern IntPtr GetSidSubAuthorityCount(IntPtr sid);
        [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern bool QueryFullProcessImageNameW(IntPtr process, uint flags, StringBuilder name, ref int size);

        const uint PROCESS_QUERY_LIMITED_INFORMATION = 0x1000;
        const uint TOKEN_QUERY = 0x8;
        const int TokenIntegrityLevel = 25;

        // 完整性级别 RID：0x1000 中(Medium) / 0x2000 高(High) / 0x3000 系统 / 0x2100 提升
        public static int IntegrityRid(IntPtr process) {
            IntPtr token;
            if (!OpenProcessToken(process, TOKEN_QUERY, out token)) return -1;
            try {
                uint size;
                GetTokenInformation(token, TokenIntegrityLevel, IntPtr.Zero, 0, out size);
                IntPtr buffer = Marshal.AllocHGlobal((int)size);
                try {
                    if (!GetTokenInformation(token, TokenIntegrityLevel, buffer, size, out size)) return -1;
                    var label = (SID_AND_ATTRIBUTES)Marshal.PtrToStructure(buffer, typeof(SID_AND_ATTRIBUTES));
                    IntPtr countPtr = GetSidSubAuthorityCount(label.Sid);
                    byte count = Marshal.ReadByte(countPtr);
                    IntPtr ridPtr = GetSidSubAuthority(label.Sid, (uint)(count - 1));
                    return Marshal.ReadInt32(ridPtr);
                } finally { Marshal.FreeHGlobal(buffer); }
            } finally { CloseHandle(token); }
        }

        public static string ProcessName(uint pid) {
            try { return System.Diagnostics.Process.GetProcessById((int)pid).ProcessName; } catch { return null; }
        }

        public static string ProcessPath(uint pid) {
            IntPtr handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
            if (handle == IntPtr.Zero) return null;
            try {
                var sb = new StringBuilder(1024);
                int size = sb.Capacity;
                return QueryFullProcessImageNameW(handle, 0, sb, ref size) ? sb.ToString() : null;
            } finally { CloseHandle(handle); }
        }

        public static WindowFacts Describe(IntPtr hwnd) {
            if (hwnd == IntPtr.Zero) return null;
            var sb = new StringBuilder(512);
            GetWindowTextW(hwnd, sb, sb.Capacity);
            var cls = new StringBuilder(256);
            GetClassNameW(hwnd, cls, cls.Capacity);
            uint pid;
            GetWindowThreadProcessId(hwnd, out pid);
            RECT rect;
            GetWindowRect(hwnd, out rect);
            var facts = new WindowFacts {
                hwnd = hwnd.ToInt64(),
                title = sb.ToString(),
                wnd_class = cls.ToString(),
                pid = (int)pid,
                process = ProcessName(pid),
                exe = ProcessPath(pid),
                visible = IsWindowVisible(hwnd),
                rect = rect,
                dpi = (int)GetDpiForWindow(hwnd)
            };
            IntPtr handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid);
            if (handle != IntPtr.Zero) {
                try { facts.integrity_rid = IntegrityRid(handle); } finally { CloseHandle(handle); }
            } else {
                facts.integrity_rid = -1;   // 打不开 = 权限不足（通常即更高完整性）
            }
            IntPtr monitor = MonitorFromWindow(hwnd, 2);   // MONITOR_DEFAULTTONEAREST
            var info = new MONITORINFOEX();
            info.cbSize = Marshal.SizeOf(typeof(MONITORINFOEX));
            if (GetMonitorInfoW(monitor, ref info)) facts.monitor = info.szDevice;
            return facts;
        }
    }
}
'@
}

function ConvertTo-Row($facts) {
    if ($null -eq $facts) { return $null }
    [ordered]@{
        hwnd          = $facts.hwnd
        title         = $facts.title
        class         = $facts.wnd_class
        # Win32 标准对话框类名：单实例弹窗 / 错误框都是它。验收时不能把它当面板。
        is_dialog     = ($facts.wnd_class -eq '#32770')
        pid           = $facts.pid
        process       = $facts.process
        exe           = $facts.exe
        integrity_rid = $facts.integrity_rid
        integrity     = switch ($facts.integrity_rid) {
            4096 { 'medium' }
            8192 { 'high' }
            8448 { 'high+' }
            12288 { 'system' }
            default { 'unknown/denied' }
        }
        visible       = $facts.visible
        monitor       = $facts.monitor
        dpi           = $facts.dpi
        rect          = [ordered]@{ left = $facts.rect.Left; top = $facts.rect.Top; right = $facts.rect.Right; bottom = $facts.rect.Bottom }
        width         = $facts.rect.Right - $facts.rect.Left
        height        = $facts.rect.Bottom - $facts.rect.Top
    }
}

$foreground = [DdRunAcceptance.Probe]::Describe([DdRunAcceptance.Probe]::GetForegroundWindow())

# dd-run 面板：按进程名找可见窗口（隔离实例的可执行名也是 dd-run.exe）。
# 优先非对话框窗口；只找到对话框（典型是「已在运行」单实例提示）时单独标记，
# 免得把弹窗误当成面板截进证据里。
$candidates = @()
foreach ($proc in Get-Process -Name 'dd-run*' -ErrorAction SilentlyContinue) {
    $handle = $proc.MainWindowHandle
    if ($handle -ne [IntPtr]::Zero) {
        $candidate = [DdRunAcceptance.Probe]::Describe($handle)
        if ($candidate -and $candidate.visible) { $candidates += $candidate }
    }
}
$panel = @($candidates | Where-Object { $_.wnd_class -ne '#32770' }) | Select-Object -First 1
$dialog = @($candidates | Where-Object { $_.wnd_class -eq '#32770' }) | Select-Object -First 1
if (-not $panel) { $panel = $dialog }

$stamp = (Get-Date).ToString('o')
$row = [ordered]@{
    label       = $Label
    captured_at = $stamp
    foreground  = ConvertTo-Row $foreground
    panel       = ConvertTo-Row $panel
    # 只出现对话框、没有真面板 = 本步的「面板可见性」判据不成立，看这里。
    panel_is_dialog = [bool]($panel -and $panel.wnd_class -eq '#32770')
    session     = $null
}

$sessionPath = Join-Path $Dir 'session.json'
$sessionPid = $null
if (Test-Path -LiteralPath $sessionPath) {
    $session = Get-Content -LiteralPath $sessionPath -Raw | ConvertFrom-Json
    $sessionPid = $session.pid
    $row.session = [ordered]@{ leg = $session.leg; pid = $session.pid; host = $session.host }
}
# 机器上若同时开着日常实例，面板可能是别人的。这条判据把「这是本次验收实例的
# 窗口」变成可核对的事实，而不是靠人眼认。
$row.session_match = if ($sessionPid) { [bool]($panel -and $panel.pid -eq $sessionPid) } else { $null }

$jsonPath = Join-Path $Dir "probe-$Label.json"
$row | ConvertTo-Json -Depth 8 | Set-Content -LiteralPath $jsonPath -Encoding utf8

$pngPath = Join-Path $Dir "probe-$Label.png"
$captured = $false
if ($panel) {
    # PrintWindow 优先（被遮挡也能拍），失败回落屏幕拷贝。System.Drawing 在
    # PS7 里只能由脚本侧使用（编译型 Add-Type 需要 System.Drawing.Common 引用）。
    $facts = [DdRunAcceptance.Probe]::Describe([IntPtr]$panel.hwnd)
    $width = [Math]::Max($facts.rect.Right - $facts.rect.Left, 1)
    $height = [Math]::Max($facts.rect.Bottom - $facts.rect.Top, 1)
    $bitmap = New-Object System.Drawing.Bitmap $width, $height
    $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
    try {
        $hdc = $graphics.GetHdc()
        try {
            $ok = [DdRunAcceptance.Probe]::PrintWindow([IntPtr]$panel.hwnd, $hdc, 2)
        } finally {
            $graphics.ReleaseHdc($hdc)
        }
        if (-not $ok) {
            $graphics.CopyFromScreen($facts.rect.Left, $facts.rect.Top, 0, 0, (New-Object System.Drawing.Size $width, $height))
        }
        $bitmap.Save($pngPath, [System.Drawing.Imaging.ImageFormat]::Png)
        $captured = $true
    } finally {
        $graphics.Dispose()
        $bitmap.Dispose()
    }
}

Write-Host "[probe] $Label → $jsonPath"
if ($foreground) {
    Write-Host ("  前台：{0} (pid {1}, {2}, {3} dpi, {4})" -f $foreground.title, $foreground.pid, $foreground.process, $foreground.dpi, $foreground.monitor)
}
if ($panel) {
    Write-Host ("  面板：{0}×{1} @ ({2},{3})，显示器 {4}，DPI {5}，类名 {6}" -f ($panel.rect.Right - $panel.rect.Left), ($panel.rect.Bottom - $panel.rect.Top), $panel.rect.Left, $panel.rect.Top, $panel.monitor, $panel.dpi, $panel.wnd_class)
    if ($panel.wnd_class -eq '#32770') {
        Write-Warning "  只找到对话框（多半是「dd-run 已在运行」单实例提示）：先退出日常实例再重跑本次验收"
    }
    if ($captured) { Write-Host "  截图：$pngPath" }
} else {
    Write-Host '  面板：未找到可见的 dd-run 窗口（若本步预期隐藏，这是正常结果）'
}

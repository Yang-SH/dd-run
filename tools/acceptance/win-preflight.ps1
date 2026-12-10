# 机器腿验收 · 第 1 步：隔离实例 + 真数据快照（2026-12-09）
#
# 用途：P1-7/P1-14（窗口切换器提权腿）、P1-11（无拦截机器热键）、P1-12/P1-17
# （多屏 / DPI / RDP）共用同一个起手式——把宿主与 sidecar 复制到验收目录、
# 建隔离 APPDATA，并把真实用户数据先做哈希快照，收尾用 win-teardown.ps1 复核。
#
# 清单 §1.2 的约束逐条落在这里：
#   ① 隔离优先：子进程的 APPDATA / LOCALAPPDATA 指向验收目录，不碰真实
#      `%APPDATA%\dd-run`（真实目录只读哈希，不写）。
#   ② 系统副作用最小化：本脚本不注册热键、不抢焦点、不改显示设置；`-Start`
#      只在用户显式要求时拉起实例。
#   ③ 文件安全：只复制二进制，不改名 / 不覆盖任何用户文件。
#   ④ 证据：所有产物落在 `target/acceptance/<leg>-<时间戳>/`（gitignore），
#      剧本见 docs/acceptance-leg-runbook-2026-12-09.md。
#
# 用法：
#   pwsh -File tools/acceptance/win-preflight.ps1 -Leg p1-7-p1-14 -Start
#   pwsh -File tools/acceptance/win-preflight.ps1 -Leg p1-11 -DryRun
#
# 产物：
#   real-data-before/hashes.json   真实 config/usage/history/trust 的 SHA256
#   session.json                   本次验收的机器 / 二进制 / 路径 / 显示器清单
#   app/                           宿主与 sidecar 副本（从 -BinDir 复制）
#   appdata/dd-run/                隔离的用户数据（首次启动后由宿主创建）

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)]
    [ValidateSet('p1-7-p1-14', 'p1-11', 'p1-12-p1-17')]
    [string]$Leg,

    # 二进制来源；默认取 release 工作区产物（本机 `cargo build --release` 之后）。
    [string]$BinDir = (Join-Path $PSScriptRoot '..\..\target\release'),

    # 验收证据根目录。
    [string]$Root = (Join-Path $PSScriptRoot '..\..\target\acceptance'),

    # 显式拉起隔离实例（不勾选则只做准备与快照）。
    [switch]$Start,

    # 只校验参数与路径、打印将要写入的文件，不落盘（剧本演练用）。
    [switch]$DryRun
)

$ErrorActionPreference = 'Stop'
Set-StrictMode -Version Latest

function Write-Step([string]$Message) { Write-Host "[preflight] $Message" }

function Get-Sha256([string]$Path) {
    if (-not (Test-Path -LiteralPath $Path)) { return $null }
    return (Get-FileHash -LiteralPath $Path -Algorithm SHA256).Hash
}

# 真数据快照：只记录哈希，绝不写入。
function Get-RealDataHashes {
    $dir = Join-Path $env:APPDATA 'dd-run'
    $names = @('config.json', 'usage.json', 'history.json', 'trust.json')
    $rows = foreach ($name in $names) {
        $path = Join-Path $dir $name
        $exists = Test-Path -LiteralPath $path
        [ordered]@{
            file       = $name
            exists     = $exists
            size       = if ($exists) { (Get-Item -LiteralPath $path).Length } else { $null }
            sha256     = if ($exists) { Get-Sha256 $path } else { $null }
            written_at = if ($exists) { (Get-Item -LiteralPath $path).LastWriteTime.ToString('o') } else { $null }
        }
    }
    [ordered]@{
        captured_at = (Get-Date).ToString('o')
        source_dir  = $dir
        files       = @($rows)
    }
}

function Get-MonitorSnapshot {
    if (-not ('DdRunAcceptance.Screen' -as [type])) {
        Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
namespace DdRunAcceptance {
    public class ScreenInfo {
        public string device;
        public int left, top, right, bottom;
        public bool primary;
        public int dpi;
    }
    public static class Screen {
        [StructLayout(LayoutKind.Sequential)]
        struct RECT { public int Left, Top, Right, Bottom; }
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct MONITORINFOEX {
            public int cbSize; public RECT rcMonitor; public RECT rcWork; public uint dwFlags;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string szDevice;
        }
        delegate bool MonitorEnumProc(IntPtr hMonitor, IntPtr hdc, ref RECT rect, IntPtr data);
        [DllImport("user32.dll")] static extern bool EnumDisplayMonitors(IntPtr hdc, IntPtr clip, MonitorEnumProc proc, IntPtr data);
        [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool GetMonitorInfoW(IntPtr monitor, ref MONITORINFOEX info);
        [DllImport("shcore.dll")] static extern int GetDpiForMonitor(IntPtr monitor, int type, out uint dpiX, out uint dpiY);
        public static List<ScreenInfo> All() {
            var list = new List<ScreenInfo>();
            MonitorEnumProc proc = (IntPtr monitor, IntPtr hdc, ref RECT rect, IntPtr data) => {
                var info = new MONITORINFOEX();
                info.cbSize = Marshal.SizeOf(typeof(MONITORINFOEX));
                if (GetMonitorInfoW(monitor, ref info)) {
                    uint dpiX = 96, dpiY = 96;
                    GetDpiForMonitor(monitor, 0, out dpiX, out dpiY);
                    list.Add(new ScreenInfo {
                        device = info.szDevice,
                        left = info.rcMonitor.Left, top = info.rcMonitor.Top,
                        right = info.rcMonitor.Right, bottom = info.rcMonitor.Bottom,
                        primary = (info.dwFlags & 1) != 0,
                        dpi = (int)dpiX
                    });
                }
                return true;
            };
            EnumDisplayMonitors(IntPtr.Zero, IntPtr.Zero, proc, IntPtr.Zero);
            return list;
        }
    }
}
'@
    }
    # 注意别写 `@($rows)`：单屏时 $rows 就是一个有序字典，@() 会把它的 6 个键
    # 当元素展开，Count 变 6、JSON 也塌成对象而不是数组。用显式数组兜住。
    $list = [System.Collections.Generic.List[object]]::new()
    foreach ($s in [DdRunAcceptance.Screen]::All()) {
        $list.Add([ordered]@{
            device  = $s.device
            primary = $s.primary
            dpi     = $s.dpi
            rect    = [ordered]@{ left = $s.left; top = $s.top; right = $s.right; bottom = $s.bottom }
            width   = $s.right - $s.left
            height  = $s.bottom - $s.top
        })
    }
    return , $list.ToArray()
}

# ── 参数与路径校验 ───────────────────────────────────────────────
$BinDir = [IO.Path]::GetFullPath($BinDir)
$Root = [IO.Path]::GetFullPath($Root)
$BinDir = (Resolve-Path -LiteralPath $BinDir).Path

$hostExe = Join-Path $BinDir 'dd-run.exe'
if (-not (Test-Path -LiteralPath $hostExe)) {
    # 安装目录里宿主是**版本化**文件名（dd-run-0.4.0.exe，见 tools/package.sh），
    # 这里放行唯一匹配；多个匹配时不猜，要求先复制成 dd-run.exe。
    $versioned = @(Get-ChildItem -LiteralPath $BinDir -Filter 'dd-run-*.exe' -File |
        Where-Object { $_.Name -notlike 'dd-run-cli*' })
    if ($versioned.Count -eq 1) {
        $hostExe = $versioned[0].FullName
        Write-Step "宿主取版本化文件名：$(Split-Path -Leaf $hostExe)（验收目录里统一复制为 dd-run.exe）"
    }
    elseif ($versioned.Count -gt 1) {
        $names = ($versioned | ForEach-Object Name) -join '、'
        throw "$BinDir 下有多个 dd-run-*.exe（$names）：请先把要验收的那个复制成 dd-run.exe，或换一个 -BinDir"
    }
    else {
        throw "找不到 $hostExe（也没有 dd-run-*.exe）：先跑 `cargo build --release`（或传 -BinDir 指向已有产物目录）"
    }
}
# sidecar 位置有两种口径：构建目录在 bin 根，安装目录在 `extensions.d\`
# （见 tools/package.sh 的随包归集）。两处都找，验收目录里统一放 app\ 根。
$sidecarDirs = @($BinDir, (Join-Path $BinDir 'extensions.d')) | Where-Object { Test-Path -LiteralPath $_ }
$sidecars = @(foreach ($d in $sidecarDirs) { Get-ChildItem -LiteralPath $d -Filter 'dd-ext-*.exe' -File })
if ($sidecars.Count -eq 0) {
    throw "$BinDir 下（含 extensions.d\）没有 dd-ext-*.exe：sidecar 至少需要 dd-ext-search.exe"
}

$stamp = (Get-Date).ToString('yyyyMMdd-HHmmss')
$dir = Join-Path $Root "$Leg-$stamp"

# 单实例互斥体名是 `Local\dd-run-single-instance`，按会话生效、不随 APPDATA 走；
# 日常实例在跑时，隔离实例只会弹「已在运行」然后挂住，面板类判据全废。这里先拦，
# 免得验收目录建了一堆、证据却是一个假窗口。放在落盘之前，失败不留垃圾目录。
if ($Start) {
    $foreign = @(Get-Process -Name 'dd-run*' -ErrorAction SilentlyContinue | Where-Object {
        try { -not $_.Path.StartsWith($BinDir, [StringComparison]::OrdinalIgnoreCase) } catch { $true }
    })
    if ($foreign.Count -gt 0) {
        $list = ($foreign | ForEach-Object { "$($_.ProcessName) (PID $($_.Id))" }) -join '、'
        throw "已有 dd-run 实例在跑：$list。单实例互斥体不分目录，隔离实例只会弹窗挂住。请先从托盘退出这些实例，再重跑本命令。"
    }
}
Write-Step "验收目录：$dir"
Write-Step "二进制：$BinDir（宿主 $(Split-Path -Leaf $hostExe) + sidecar $($sidecars.Count) 个）"

$realBefore = Get-RealDataHashes
$monitors = Get-MonitorSnapshot
Write-Step "显示器 $($monitors.Count) 块，主屏 DPI $(($monitors | Where-Object { $_.primary }).dpi)"

if ($DryRun) {
    Write-Host '[preflight] -DryRun：不落盘。将要写入：'
    Write-Host "  $dir\real-data-before\hashes.json"
    Write-Host "  $dir\session.json"
    Write-Host "  $dir\app\（宿主 + $($sidecars.Count) 个 sidecar 副本）"
    Write-Host "  $dir\appdata\ / $dir\localappdata\"
    return
}

# ── 落盘 ────────────────────────────────────────────────────────
New-Item -ItemType Directory -Path (Join-Path $dir 'real-data-before') -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $dir 'app') -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $dir 'appdata') -Force | Out-Null
New-Item -ItemType Directory -Path (Join-Path $dir 'localappdata') -Force | Out-Null

$realBefore | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath (Join-Path $dir 'real-data-before\hashes.json') -Encoding utf8

# 宿主在验收目录里统一叫 dd-run.exe（`-Start` 与剧本都按这个名字拉起），
# 源文件是 versioned（dd-run-0.4.0.exe）时也不改名地留在 app\ 里会拉不起来。
Copy-Item -LiteralPath $hostExe -Destination (Join-Path $dir 'app\dd-run.exe') -Force
foreach ($sidecar in $sidecars) {
    Copy-Item -LiteralPath $sidecar.FullName -Destination (Join-Path $dir 'app') -Force
}

$binHashes = foreach ($exe in Get-ChildItem -LiteralPath (Join-Path $dir 'app') -Filter *.exe -File) {
    [ordered]@{ file = $exe.Name; size = $exe.Length; sha256 = Get-Sha256 $exe.FullName }
}

$session = [ordered]@{
    leg              = $Leg
    started_at       = (Get-Date).ToString('o')
    host             = $env:COMPUTERNAME
    user             = $env:USERNAME
    os               = [System.Environment]::OSVersion.VersionString
    pwsh             = $PSVersionTable.PSVersion.ToString()
    bin_dir          = $BinDir
    binaries         = @($binHashes)
    isolated_appdata = (Join-Path $dir 'appdata')
    isolated_local   = (Join-Path $dir 'localappdata')
    real_data        = (Join-Path $dir 'real-data-before\hashes.json')
    monitors         = $monitors
    pid              = $null
}
$sessionPath = Join-Path $dir 'session.json'
$session | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $sessionPath -Encoding utf8

# 启动前先记住真实环境变量值，`-Start` 用完必须原样还原（不改宿主环境）。
$realAppData = $env:APPDATA
$realLocalAppData = $env:LOCALAPPDATA

if ($Start) {
    # 隔离实例沿用真实 config.json：热键、面板尺寸、开关与日常一致。默认热键 Alt+Space
    # 常与输入法/办公套件撞号，不复制会让真人按惯用热键唤不出面板（本机热键已被改为
    # Ctrl+Space）。真实文件只读——只复制，不改、不删；teardown 会重哈希复核未变。
    $realConfig = Join-Path $realAppData 'dd-run\config.json'
    $mirrorData = Join-Path $session.isolated_appdata 'dd-run'
    $mirroredConfig = $false
    if (Test-Path -LiteralPath $realConfig) {
        New-Item -ItemType Directory -Path $mirrorData -Force | Out-Null
        Copy-Item -LiteralPath $realConfig -Destination (Join-Path $mirrorData 'config.json') -Force
        $mirroredConfig = $true
        $session.mirrored_config = $true
        $session | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $sessionPath -Encoding utf8
        Write-Step '已镜像真实 config.json 到隔离目录（热键/面板设置与日常一致）'
    }
    # 子进程环境覆盖：只给 APPDATA / LOCALAPPDATA，其余继承（PATH 等照常）。
    # 不用 USERPROFILE 覆盖——文件搜索的默认三根靠 SHGetKnownFolderPath 解析，
    # 覆盖 APPDATA 已足够把用户数据隔离开。
    $env:APPDATA = $session.isolated_appdata
    $env:LOCALAPPDATA = $session.isolated_local
    try {
        $proc = Start-Process -FilePath (Join-Path $dir 'app\dd-run.exe') -PassThru
    } finally {
        $env:APPDATA = $realAppData
        $env:LOCALAPPDATA = $realLocalAppData
    }
    Start-Sleep -Seconds 3
    $session.pid = $proc.Id
    $session | ConvertTo-Json -Depth 6 | Set-Content -LiteralPath $sessionPath -Encoding utf8
    $isolatedData = Join-Path $session.isolated_appdata 'dd-run'
    $isolatedConfig = Join-Path $isolatedData 'config.json'
    if ($mirroredConfig) {
        # 镜像过 config.json 时它不再能当自证：改看宿主写的 usage.json（用一次面板后出现）。
        if (Test-Path -LiteralPath (Join-Path $isolatedData 'usage.json')) {
            Write-Step "隔离已自证：$isolatedData\usage.json 由隔离实例写出（真实 %APPDATA%\dd-run 未动）"
        } else {
            Write-Warning "已镜像 config.json，但 $isolatedData 还没有 usage.json——唤出面板用一次再跑 win-probe.ps1 复核"
        }
    } elseif (Test-Path -LiteralPath $isolatedConfig) {
        Write-Step "隔离已自证：配置写在 $isolatedData\config.json（真实 %APPDATA%\dd-run 未动）"
    } elseif (Test-Path -LiteralPath $isolatedData) {
        # 只建了 logs 说明进程刚起步（或互斥体被别处占住时也会这样），不算自证。
        Write-Warning "只看到 $isolatedData 但没有 config.json——唤出面板一次再跑 win-probe.ps1 复核"
    } else {
        Write-Warning "实例已起（PID $($proc.Id)），但 $isolatedData 尚未创建——先唤出面板一次（默认 Alt+Space）再复核"
    }
    if (-not (Get-Process -Id $proc.Id -ErrorAction SilentlyContinue)) {
        Write-Warning "PID $($proc.Id) 已经退出：看 win-probe.ps1 是否拍到对话框（单实例冲突的典型表现）"
    }
} else {
    Write-Step '未加 -Start：只做准备与快照。要起隔离实例：加 -Start 重跑，或手动执行：'
    Write-Host "  `$env:APPDATA='$($session.isolated_appdata)'; `$env:LOCALAPPDATA='$($session.isolated_local)'; & '$dir\app\dd-run.exe'"
}

Write-Step "下一步：按 docs/acceptance-leg-runbook-2026-12-09.md 的「$Leg」步骤操作，每步跑 win-probe.ps1 -Dir `"$dir`" -Label <步骤名>"
Write-Step "收尾：win-teardown.ps1 -Dir `"$dir`"（停进程 + 复核真实数据哈希未变）"

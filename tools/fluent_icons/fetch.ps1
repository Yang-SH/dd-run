# 重新生成 crates/dd-gui/assets/icons/fluent/*.png —— 宿主默认图标集（Fluent 2）。
#
# 上游：microsoft/fluentui-system-icons（MIT），取 24 regular 档 SVG。
# 产物不变量（ui::fluent 的单测会校验）：64×64、纯白单色、透明底；渲染时按主题
# token tint，所以亮/暗/高对比三套主题共用同一份资产。
#
# 为什么用 `gh api` 而不是 raw.githubusercontent.com：后者在本机网络下大量超时
# （见 CHANGELOG [Unreleased] 2026-12-11 条目），`gh api` 走已认证的 API 稳定。
#
# 跑法（Windows PowerShell 7；PATH 需含 gh 与 Git）：
#   pwsh -File tools/fluent_icons/fetch.ps1
#   pwsh -File tools/fluent_icons/fetch.ps1 -Only folder,document   # 只重出几张
#
# 换图步骤：改下表 → 跑本脚本 → 跑 `cargo test -p dd-gui --lib fluent`（尺寸/非空
# 单测）→ 跑 `cargo test -p dd-gui --lib fluent_icon_preview -- --ignored` 肉眼看
# `target/fluent-trial/fluent-{dark,light,hc}.png`。

param(
    [string[]]$Only = @(),
    [string]$Chrome = 'C:\Program Files\Google\Chrome\Application\chrome.exe'
)

$ErrorActionPreference = 'Stop'

# png 文件名 ← 上游目录名（含空格）/ 文件 slug
$icons = @(
    @{ png = 'calculator.png';  dir = 'Calculator';    slug = 'calculator' },
    @{ png = 'code.png';        dir = 'Code';          slug = 'code' },
    @{ png = 'app_generic.png'; dir = 'App Generic';   slug = 'app_generic' },
    @{ png = 'search.png';      dir = 'Search';        slug = 'search' },
    @{ png = 'window.png';      dir = 'Window';        slug = 'window' },
    @{ png = 'folder.png';      dir = 'Folder';        slug = 'folder' },
    @{ png = 'folder_zip.png';  dir = 'Folder Zip';    slug = 'folder_zip' },
    @{ png = 'document.png';    dir = 'Document';      slug = 'document' },
    @{ png = 'image.png';       dir = 'Image';         slug = 'image' },
    @{ png = 'music_note.png';  dir = 'Music Note 2';  slug = 'music_note_2' },
    @{ png = 'video.png';       dir = 'Video';         slug = 'video' },
    @{ png = 'settings.png';    dir = 'Settings';      slug = 'settings' },
    @{ png = 'text_font.png';   dir = 'Text Font';     slug = 'text_font' },
    @{ png = 'book_open.png';   dir = 'Book Open';     slug = 'book_open' }
)

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
$outDir = Join-Path $repoRoot 'crates/dd-gui/assets/icons/fluent'
$work = Join-Path $repoRoot 'target/fluent-icons-work'
$profileDir = Join-Path $work 'chrome-profile'
New-Item -ItemType Directory -Force -Path $outDir, $work | Out-Null

if (-not (Test-Path -LiteralPath $Chrome)) { throw "找不到 Chrome：$Chrome（-Chrome 指定路径）" }

foreach ($icon in $icons) {
    if ($Only.Count -gt 0 -and ($Only -notcontains $icon.png.Replace('.png', ''))) { continue }

    $apiPath = "/repos/microsoft/fluentui-system-icons/contents/assets/$($icon.dir)/SVG/ic_fluent_$($icon.slug)_24_regular.svg"
    $b64 = gh api $apiPath --jq .content
    if ($LASTEXITCODE -ne 0 -or -not $b64) { throw "取 SVG 失败：$($icon.dir)" }

    $svg = [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String(($b64 -join '')))
    # 单色白 + 64 像素内禀尺寸：形状全交给 alpha，颜色由渲染侧 tint 决定
    $svg = $svg.Replace('fill="#212121"', 'fill="#FFFFFF"')
    if ($svg -notmatch 'fill="#FFFFFF"') { throw "$($icon.png) 不含预期的 #212121 填充，上游结构可能变了" }
    $svg = $svg -replace 'width="24"\s+height="24"', 'width="64" height="64"'

    $svgPath = Join-Path $work ($icon.png.Replace('.png', '.svg'))
    [IO.File]::WriteAllText($svgPath, $svg, [Text.UTF8Encoding]::new($false))

    $pngPath = Join-Path $outDir $icon.png
    if (Test-Path -LiteralPath $pngPath) { Remove-Item -LiteralPath $pngPath }
    # 坑：`file:///` 后面必须跟绝对路径，且 headless 必须带 --no-sandbox；
    # 还必须给独立 --user-data-dir——否则会挂到用户已开的 Chrome 上、参数被忽略、
    # 一张图也写不出来（退出码仍是 0）。
    $uri = 'file:///' + ($svgPath -replace '\\', '/')
    & $Chrome --headless=new --disable-gpu --no-sandbox --hide-scrollbars `
        --default-background-color=00000000 --window-size=64,64 `
        "--user-data-dir=$profileDir" "--screenshot=$pngPath" $uri 2>$null | Out-Null

    $size = (Get-Item -LiteralPath $pngPath).Length
    Write-Output ("{0,-18} {1,6} B" -f $icon.png, $size)
}

Write-Output '完成（尺寸/非空由 cargo test -p dd-gui --lib fluent 校验）'

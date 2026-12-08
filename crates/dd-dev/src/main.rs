//! 开发辅助：`cargo dev` —— 构建宿主与文件搜索 sidecar，并把 sidecar 同步进
//! dev 的 `extensions.d`。
//!
//! **为什么需要它**：Cargo 没有「构建后钩子」。`build.rs` 在本 crate 链接之前运行，
//! 拿不到同一次构建刚产出的 exe；靠它拷贝只能拿到**上一轮**的二进制，正是
//! 2026-12-08 走查踩到的坑（`target\debug\extensions.d\dd-ext-search.exe` 仍是
//! 修复前的 `306B5D…`，宿主却已换新，导致 `all_fixed` 数字骗人）。因此把
//! 「构建 + 同步」收进一个入口：`cargo dev`。
//!
//! 同步两件东西（与 `tools/package.sh` 的 `dist/extensions.d/` 成员一致）：
//! - `target/<profile>/dd-ext-search.exe` → `target/<profile>/extensions.d/`
//! - `examples/extensions.d/com.ddrun.filesearch.json` → 同上（清单是静态的，
//!   仅在缺失/漂移时补）
//!
//! **注意**：sidecar 字节一变，信任台账里钉的哈希就对不上，首次拉起会被判
//! `Pending`——这是设计（同版篡改要拦）。本工具在副本确实更新时会点明这一点，
//! 免得误以为是回归。
//!
//! 零外部依赖：刻意不引 `sha2` 等库（仓库纪律「`Cargo.lock` 零新增」），
//! 改动判定用整文件字节比较。

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

/// sidecar 可执行名（Windows 带 `.exe`）。
fn sidecar_exe() -> &'static str {
    if cfg!(windows) {
        "dd-ext-search.exe"
    } else {
        "dd-ext-search"
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("[dd-dev] 失败：{e}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let mut build = true;
    let mut release_flag: Option<bool> = None;
    for arg in env::args().skip(1) {
        match arg.as_str() {
            "sync" => {}
            "--no-build" => build = false,
            "--release" => release_flag = Some(true),
            "dev" | "--debug" => release_flag = Some(false),
            "-h" | "--help" => {
                print_help();
                return Ok(());
            }
            other => return Err(format!("未知参数 `{other}`（--help 看用法）")),
        }
    }

    // 目标目录：从本可执行文件位置反推（`<target>/<profile>/dd-dev.exe`），
    // 这样 `CARGO_TARGET_DIR` 自定义时也对。
    let exe = env::current_exe().map_err(|e| format!("定位自身可执行文件失败：{e}"))?;
    let profile_dir = exe.parent().ok_or("可执行文件没有父目录")?.to_path_buf();
    let target_dir = profile_dir
        .parent()
        .ok_or("目标目录推断失败")?
        .to_path_buf();
    // 仓库根：目标目录的父目录；不使用 `CARGO_TARGET_DIR` 在仓库外时也能对上
    // 的唯一依据是 `Cargo.toml` 在根。
    let root = target_dir.parent().ok_or("仓库根推断失败")?.to_path_buf();
    if !root.join("Cargo.toml").is_file() {
        return Err(format!(
            "仓库根推断失败（`{}` 下没有 Cargo.toml）——请在仓库内运行 `cargo dev`",
            root.display()
        ));
    }

    let profile_name = profile_dir
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("debug")
        .to_string();
    let release = release_flag.unwrap_or(profile_name == "release");

    println!(
        "[dd-dev] 仓库 {}｜目标 {}｜profile {}{}",
        root.display(),
        target_dir.display(),
        profile_name,
        if release { "（release）" } else { "" }
    );

    if build {
        let mut cmd = Command::new(env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
        cmd.current_dir(&root)
            .args(["build", "-p", "dd-gui", "--bin", "dd-run"])
            .args(["-p", "dd-ext", "--bin", "dd-ext-search"]);
        if release {
            cmd.arg("--release");
        }
        println!(
            "[dd-dev] 构建：cargo build -p dd-gui --bin dd-run -p dd-ext --bin dd-ext-search{}",
            if release { " --release" } else { "" }
        );
        let status = cmd
            .status()
            .map_err(|e| format!("拉起 cargo 失败：{e}（请确认 cargo 在 PATH）"))?;
        if !status.success() {
            return Err(format!("构建失败（{status}）"));
        }
    }

    let ext_dir = profile_dir.join("extensions.d");
    fs::create_dir_all(&ext_dir).map_err(|e| format!("创建 {} 失败：{e}", ext_dir.display()))?;

    let exe_src = profile_dir.join(sidecar_exe());
    let exe_changed = sync_file(&exe_src, &ext_dir.join(sidecar_exe()), true)?;
    if !exe_src.is_file() {
        return Err(format!(
            "找不到 {}——先不带 --no-build 跑一次，或单独 `cargo build -p dd-ext --bin dd-ext-search`",
            exe_src.display()
        ));
    }

    let manifest_src = root
        .join("examples")
        .join("extensions.d")
        .join("com.ddrun.filesearch.json");
    sync_file(
        &manifest_src,
        &ext_dir.join("com.ddrun.filesearch.json"),
        false,
    )?;

    if exe_changed {
        println!(
            "[dd-dev] 注意：sidecar 字节已变 → 信任台账钉的哈希失配，宿主首次拉起会判「待批准」\
             （设置页「扩展」点一次允许即可，重新进入该栏会自动刷新判定）"
        );
    }
    Ok(())
}

/// 把 `src` 同步到 `dst`；返回「是否真的写入了」。
///
/// `required = true` 时 `src` 缺失视为错误；否则标记为跳过（清单等可选件）。
fn sync_file(src: &Path, dst: &Path, required: bool) -> Result<bool, String> {
    if !src.is_file() {
        if required {
            return Err(format!("源文件不存在：{}", src.display()));
        }
        println!("[dd-dev] 跳过（源缺失）：{}", src.display());
        return Ok(false);
    }
    let want = fs::read(src).map_err(|e| format!("读 {} 失败：{e}", src.display()))?;
    if let Ok(have) = fs::read(dst) {
        if have == want {
            println!("[dd-dev] 已是最新：{}", dst.display());
            return Ok(false);
        }
    }
    // 覆盖前先把旧件挪到 `.prev`（与 package.sh 的安装覆盖口径一致，便于回滚比对）。
    if dst.is_file() {
        let bak: PathBuf = dst.with_extension(format!(
            "{}.prev",
            dst.extension().and_then(|s| s.to_str()).unwrap_or("bin")
        ));
        let _ = fs::copy(dst, &bak);
    }
    fs::copy(src, dst).map_err(|e| format!("写 {} 失败：{e}", dst.display()))?;
    println!("[dd-dev] 已更新：{}（{} B）", dst.display(), want.len());
    Ok(true)
}

fn print_help() {
    println!(
        "dd-dev —— 构建宿主 + 文件搜索 sidecar，并同步进 dev 的 extensions.d\n\
         \n\
         用法：cargo dev [sync|--no-build|--release|--debug|--help]\n\
         \n\
         sync        构建并同步（默认动作，等价于不带参数）\n\
         --no-build  只同步，不跑 cargo build\n\
         --release   同步 release profile（默认按本 exe 所在 profile 推断）\n\
         --debug     强制 debug profile\n\
         \n\
         同步内容：target/<profile>/dd-ext-search.exe 与\n\
         examples/extensions.d/com.ddrun.filesearch.json → target/<profile>/extensions.d/"
    );
}

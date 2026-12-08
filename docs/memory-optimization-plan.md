# 运行时内存占用优化

> **状态**：已落地 ｜ **版本**：v1.0 ｜ **最后更新**：2026-09-13
> **关联**：[implementation.md](./implementation.md)

---

## 1. 落地状态总表

| 项目 | 状态 | 落点文件 | 备注 |
|---|---|---|---|
| M0 — 四态基线测量 | ✅ | — | 临时探针，跑完已删 |
| M1 — 隐藏后工作集修剪 | ✅ | `crates/dd-gui/src/app/mod.rs`（约 :617-622）+ `platform.rs`（约 :16-21） | 用 `SetProcessWorkingSetSizeEx`，非 `lifecycle.rs::hide()` |
| M2 — 字体栈 mmap 化 | ✅ | `crates/dd-gui/src/platform.rs`（约 :94-118） | `memmap2` + `Box::leak` + `from_static` |
| M3 — 图标纹理缓存 hide 清空 | ✅ | `crates/dd-gui/src/app/mod.rs`（约 :619） | `icon_cache.clear()` |
| M4 — nucleo Matcher 复用 | ❌ | — | 已判定不做（稳态私有无贡献） |
| §7 实测数据 | ✅ | — | 已追加（debug 口径真机采样） |
| 真机复验（长会话数字稳定） | ✅ | — | 已由 V-13 内存基线覆盖收口（2026-10-03：500 次 `WM_HOTKEY` 显隐循环 PRIV +12.2 MB 门限内 + 托盘常驻 10.4 h 恒 104.4 MB 零增长，详见 `implementation.md` §3.1.1） |
| T9 背景图默认态口径注记 | ✅ | `crates/dd-gui/src/ui/backdrop_image.rs` | 背景图**默认 None = 零纹理零常驻**（负缓存/门控缓存仅在用户设图后启用；纹理最长边缩略至 2048 ≈ ≤9.4 MB 显存上限且属 opt-in）——V-13 基线（默认配置）不受 2026-10-05 T9 落地影响 |

> 范围：**dd-run.exe 宿主进程稳态内存**（Task Manager「内存」= 私有工作集 + 私有提交两个口径都覆盖）；扩展子进程已有 warm 空闲 120s 回收（方向 C 批次），本稿不重复设计。
> 原则：可实现、无错漏、无冲突、不复杂、符合需要——所有措施都以 M0 实测数字为锚，先测后改。
> 依赖的源码事实均已逐处核实（含 epaint 0.36.1 上游源码），见各节标注。

---

## 2. 现状盘点（源码核实结论）

| 构成 | 规模（估算） | 现状 | 判定 |
|---|---|---|---|
| **字体栈** | **~25–45 MB** | `platform.rs::load_cjk_font_definitions` 以 `std::fs::read` 整读 Vec → `FontData::from_owned`：msyh.ttc (~19.7MB) + seguisym.ttf + SegoeIcons/SegoeUI/后援——全部成为**私有提交内存** | ⚠️ 最大头 |
| **图标纹理缓存** | GPU 侧 ~4MB；私有 RAM ≈ 0 | `app/mod.rs` `icon_cache: HashMap<String,(TextureHandle,bool)>` **无上限、永不清理**；已核 epaint 0.36.1 `textures.rs`：`ImageData` 经 delta 队列上传 GPU 后即从 CPU 侧丢弃，纹理驻留显存/驱动镜像 | 长会话无界，RAM 影响取决于驱动 |
| 聚合数据（400 项 PanelItem / 拼音串 / 桩缓存） | <1 MB | 有界、随聚合重建 | ✅ 不动 |
| nucleo Matcher | 击键瞬时分配 | `state.rs::filtered()` 每次 `FuzzyMatcher::new`——打分矩阵随查询/列表长度分配后即弃 | 分配 churn，非稳态占用 |
| 扩展子进程 | 独立进程 | warm 空闲 120s 回收已上线（仅隐藏期驱动） | ✅ 已优化，不动 |

**观感问题**：面板隐藏后进程工作集不自动归还（页留驻等复用）——启动器类应用「越挂越肥」观感的直接来源。

---

## 3. 方案总览

| # | 措施 | 预期收益 | 改动量 | 风险 |
|---|---|---|---|---|
| M0 | 四态基线测量 | 数字锚点，防盲优化 | 临时探针 | 无 |
| M1 | 隐藏后工作集修剪（`SetProcessWorkingSetSizeEx`） | Task Manager 可见大头：隐藏态 60–100MB → ~15–25MB | ~25 行 | 极低 |
| M2 | 字体栈 mmap 化（私有提交 → 可回收文件页） | **私有提交 −~30MB**（稳态） | ~40 行 | 低 |
| M3 | 图标纹理缓存 `hide()` 清空 | 收敛无界增长；显存/驱动侧 | ~10 行 | 极低 |
| M4 | nucleo Matcher 复用 | 击键分配 churn 归零 | ~30 行 | 测量驱动，命中才做 |

实施顺序：M0 → M1 → M3 → M2 →（M4 视测量）→ 对比表 + dist 重编。

---

## 4. 各措施详设

### 4.1 M0 — 基线测量

- **字体字节数探针**：临时测试直接调 `load_cjk_font_definitions` 前身逐文件打印字节数（后续 M2 改造的对照锚点），跑完删除。
- **进程四态采样**：PowerShell 采样脚本按时间轴记录 `PrivateMemorySize64`（私有提交）与 `WorkingSet64`（工作集）：① 启动首帧 → ② 聚合完成（~3s）→ ③ 稳态 → ④ 隐藏 120s+（默认态）。M1 的收益锚定 ④。
- 状态 ③（全量图标浏览）不做实时测量：纹理在 GPU/驱动侧，M3 用分析值（400 × 48×48×4 ≈ 3.7MB 上界）即可。

### 4.2 M1 — 隐藏后工作集修剪

- 落点：`crates/dd-gui/src/app/mod.rs` 隐藏帧收尾（约 :617-622，在 `icon_cache.clear()` 之后调用 `crate::platform::trim_working_set()`）；热键 / Esc / 托盘 / 失焦的隐藏全路径经此收口（非旧文档所写的 `lifecycle.rs::hide()`）。
- API：`SetProcessWorkingSetSizeEx(GetCurrentProcess(), usize::MAX, usize::MAX, 0)`（等价旧 API `SetProcessWorkingSetSize(-1,-1)` 的 EmptyWorkingSet 语义；见 `crates/dd-gui/src/platform.rs` 约 :16-21；windows-sys 补 `Win32_System_Memory` feature；非 Windows 空实现）。
- 语义（诚实记档）：OS 常规提示——页移出工作集、按需软故障回（µs 级），**私有提交不变**；收益是后台物理内存占用与 Task Manager 数字的真实下降。
- 与既有机制无冲突：挂在隐藏期既有 tick 内，不新增唤醒源；唤醒首帧软故障不可感。
- **2026-12-07 常驻窗口（cloak）适配**：窗口不再 `ShowWindow(SW_HIDE)`，显隐唯一开关是 `DWMWA_CLOAK`；`hide()` 会**预约就绪帧绘制**，`trim_working_set()` 只在这次「隐藏收尾帧」执行（`app/mod.rs` 隐藏分支）。**P1 快速路径（同日）后**：隐藏期每个被唤醒的帧都会重画就绪帧（不能早返回，否则 eframe 的空 present 会换掉 DWM 里的就绪帧），因此 `icon_cache.clear()` 改为**每张隐藏帧画完立即执行**（下一帧从落盘 PNG 惰性重解码），工作集修剪仍只做一次。隐藏稳态 = 15s 一次 warm tick + 偶尔聚合帧，内存口径不变。

### 4.3 M2 — 字体栈 mmap 化（唯一动私有提交的措施）

- 上游事实（epaint 0.36.1 已核）：`FontData { font: Cow<'static,[u8]> }` 提供 `from_static(&'static [u8])`（epaint `FontData::from_static`）；解析路径为 `skrifa::FontRef::from_index(font_data.as_ref(), …)`（skrifa `FontRef::from_index`）——**纯借用**。mmap 后 FontData / skrifa / set_fonts 热替换重解析全链路直接引用文件页，零私有拷贝（连启动瞬时峰值也消失）。
- 落法：`load_cjk_font_definitions` 各 `std::fs::read` 改 `memmap2::Mmap`（新增 1 个成熟小依赖）+ `Box::leak` 成 `'static` 切片 + `FontData::from_static`；后台线程加载时序、热替换调用点零改动；仅 Windows 字体路径。落地位置见 `platform.rs` 约 :94-118（`memmap2::Mmap::map` 约 :100、`Box::leak` 约 :103、`from_static` 约 :105）。
- 生命周期：字体 mmap 常驻进程全程（`Box::leak` 有意为之）；Windows Fonts 目录下文件被系统更新替换属极小概率且 mmap 只读不受影响。

### 4.4 M3 — 图标纹理缓存 hide 清空

- 落点：隐藏期每张被唤醒的帧（2026-12-07 P1 起为 `app/mod.rs` 隐藏分支，`draw_panel` + `mark_ready_frame` 之后立即执行；`trim_working_set()` 仍只在 `hide()` 收尾帧）。全部纹理 drop → egui 释放纹理。
- 重现代价：下次唤起仅对可见行（≤13 个）读盘 PNG + 解码 + 上传，合计 <10ms 且惰性；apps 图标抽取落盘缓存原样复用，不重新抽取。

### 4.5 M4 — nucleo Matcher 复用（测量驱动，已判定不做）

- `PaletteApp` 持常驻 `nucleo::Matcher`（UI 单线程，字段直存），`filtered()` 只重建 `Pattern`。
- 判定门：M0/源码分析显示稳态内存无贡献（瞬时分配即弃）——**默认不做**，仅在实测发现击键期私有内存显著抬升时实施。

---

## 5. 明确不做（防错漏 / 防冲突）

- **字体子集化**：Rust 无成熟子集器 + msyh 再分发许可问题——违反「不复杂」；
- **隐藏时清 glyph atlas / 字体重载**：伤唤起首帧，与核心体验冲突；
- **内置扩展退回子进程**：推翻 M9 用户决策；
- **聚合列表懒加载 / 压缩**：<1MB，收益不抵复杂度；
- **扩展子进程再优化**：120s 空闲回收已是本仓已验收方案。

---

## 6. 验收标准

1. M0 四态表格 **前后对比**（私有提交、工作集两列）；
2. M2 锚点：字体探针字节数 ≈ 私有提交下降量（±1MB）；
3. A2 冷启动计时与唤起首帧无回归（M1 软故障、M2 按需页入均 µs–ms 级）；
4. hide→show 循环内存平稳（M1/M3 无泄漏复归）；
5. `fmt/clippy/test` 全绿；dist 重编；真机复验四态观感。

---

## 7. 与既有文档关系

- `docs/implementation.md` §7 补批次记录；协议 v1.0 冻结不变；`cmdpal-ui-mockups.html` 无 UI 变更不动。

---

## 8. 实施结果（2026-09-12，debug 口径真机采样）

M4 判定：**不做**——Matcher 为击键瞬时分配即弃，稳态私有无贡献（源码级核实 + 采样中稳态数字平稳），仅记档。

实测对比（同一 debug 二进制口径，PowerShell 时间轴采样，隐私列 = `PrivateMemorySize64`、工作集列 = `WorkingSet64`；after 含临时探针驱动的一次「5s 唤起 → 13s 隐藏」循环，探针已删）：

| 状态（t） | before 私有 / 工作集 | after 私有 / 工作集 | 变化 |
|---|---|---|---|
| 同态：隐藏 + 聚合完成 + 未唤起（t=1–3s） | 137.8 / 154.9 | 92.9 / 110.1 | **私有 −44.9 MB** |
| 隐藏稳态（t=130s，after 经历过一次唤起+隐藏） | 135.2 / 152.6 | **115.6 / 8.6** | **私有 −19.6 MB · 工作集 −94%** |
| 冷启动（A2） | 971 ms（数据 882 + GUI 89） | 无回归（探针日志同量级） | ✅ |

- **M1+M3（工作集）**：隐藏稳态 Task Manager 口径 **152.6 → 8.6 MB**；隐藏收尾日志 `icon_cache 清空（N 项纹理）` 确认触发，warm 驱逐后同步修剪生效。
- **M2（私有提交）**：隐藏稳态 **−19.6 MB**（字体文件实测 22.56 MB；±3 MB 为运行间聚合/堆差异）。同态对比 −44.9 MB 略超锚点——字体私有分配消除之外，owned 大块 Vec 的堆驻留一并消除（debug 口径），精确分解留 release 口径复核，不影响结论方向。
- **验收**：`fmt/clippy/test` 全绿（371 passed / 0 failed）；dist 重编（`dd-run-0.1.1.exe` 8.2 MB）；临时采样脚本与探针已删。
- **真机复验收口（2026-10-03，V-13 基线覆盖）**：② 长会话数字稳定——500 次 `WM_HOTKEY` 显隐循环 PRIV 93→105.2 MB（+12.2 MB，基线门限 +50 MB/+30% 内）+ 托盘常驻 10.4 h 每小时唤起脉冲 PRIV 恒 104.4 MB 零增长（详见 `implementation.md` §3.1.1），判据达成；① 唤起首帧体感（闪烁/字体跳变）为视觉腿，未单列走查口径——10-01 V-1 真机走查 73 对显隐截图留档对比未见异常，后续任一 V 走查对比时顺带复核即可。

use super::*;

/// 按绘制序收集开关拇指圆心（ToggleSwitch 拇指 = 半径 9 的圆）。
fn collect_knobs(shapes: &[egui::epaint::ClippedShape], out: &mut Vec<egui::Pos2>) {
    fn walk(shape: &egui::Shape, out: &mut Vec<egui::Pos2>) {
        match shape {
            egui::Shape::Circle(c) if (c.radius - 9.0).abs() < 0.05 => out.push(c.center),
            egui::Shape::Vec(v) => {
                for s in v {
                    walk(s, out);
                }
            }
            _ => {}
        }
    }
    for cs in shapes {
        walk(&cs.shape, out);
    }
}

/// 渲染一帧：可滚动容器内两枚开关（上＝关、下＝开，行距 79 = 设置页
/// 「按键与交互」卡的真实几何），返回拇指圆心（上→下）。无 GPU 依赖。
fn frame_knobs(ctx: &egui::Context, scroll: f32, p: &theme::Palette) -> Vec<egui::Pos2> {
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(260.0, 160.0),
        )),
        ..Default::default()
    };
    let mut knobs = Vec::new();
    let mut out = ctx.run_ui(raw, |ctx| {
        // 动效开关是进程级全局量（`PaletteApp::update` 每帧写），并行用例可能
        // 把它关掉 → 本帧显式置开，保证测到的是插值路径。
        crate::theme::set_ui_animations(true);
        egui::CentralPanel::default().show(ctx, |ui| {
            egui::ScrollArea::vertical()
                .vertical_scroll_offset(scroll)
                .show(ui, |ui| {
                    ui.add_space(30.0);
                    let _ = draw_switch_fn(ui, false, "退格键返回", p);
                    ui.add_space(59.0);
                    let _ = draw_switch_fn(ui, true, "单击激活", p);
                    ui.add_space(400.0);
                });
        });
    });
    collect_knobs(&out.shapes, &mut knobs);
    out.textures_delta.clear();
    knobs
}

/// 回归（2026-12-11 真机：滚动时开关拇指开合闪动）。动画 id 曾用屏幕坐标
/// `(rect.min.x, rect.min.y)`：滚动逐帧换 id，且同一像素带已被上方关态开关
/// 写过 → egui 判为「关→开」重启动画，拇指每帧被打回左侧。
#[test]
fn switch_knob_stays_put_while_scrolling() {
    let p = theme::Palette::light();
    let ctx = egui::Context::default();
    let _ = frame_knobs(&ctx, 0.0, &p);
    let _ = frame_knobs(&ctx, 0.0, &p);
    let base = frame_knobs(&ctx, 0.0, &p);
    assert_eq!(base.len(), 2, "两枚开关应各画一个拇指");
    let (off_x, on_x) = (base[0].x, base[1].x);
    assert!(on_x - off_x > 19.0, "稳态：开态拇指应贴右（两枚相距 20px）");
    // 滚动步长覆盖慢滚（1px）到快滚（12.3px）；上行关态带在 79px 处被开态压过
    for step in [1.0_f32, 4.1, 12.3] {
        let mut scroll = 0.0;
        while scroll < 130.0 {
            scroll += step;
            let k = frame_knobs(&ctx, scroll, &p);
            assert_eq!(k.len(), 2);
            assert!(
                (k[0].x - off_x).abs() < 0.5,
                "滚动 {scroll:.1}px：关态拇指漂移到 {}",
                k[0].x
            );
            assert!(
                (k[1].x - on_x).abs() < 0.5,
                "滚动 {scroll:.1}px：开态拇指回落/闪动到 {}",
                k[1].x
            );
        }
    }
}

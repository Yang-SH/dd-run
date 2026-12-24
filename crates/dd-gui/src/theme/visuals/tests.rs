use super::*;

/// S-20：滚动条 overlay 档位——静默 0 / 悬停 3 / 拖拽（最大）6。
#[test]
fn scrollbar_overlay_constants() {
    let ctx = Context::default();
    apply(&ctx, ThemePreference::Dark, None, Colorization::default());
    let style = ctx.style_of(Theme::Dark);
    let scroll = &style.spacing.scroll;
    assert_eq!(scroll.dormant_handle_opacity, 0.0, "静默不可见");
    assert_eq!(scroll.floating_width, 3.0, "悬停 3px");
    assert_eq!(scroll.bar_width, 6.0, "拖拽/悬停展开 6px");
    assert_eq!(scroll.active_handle_opacity, 0.6);
    assert_eq!(scroll.interact_handle_opacity, 1.0);
}

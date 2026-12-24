use super::*;
use dd_protocol::model::Sender;

fn invoke(id: &str, query: &str) -> InvokeParams {
    InvokeParams {
        id: id.to_string(),
        sender: Sender::TopLevel,
        context: Some(dd_protocol::messages::InvokeContext {
            query: (!query.is_empty()).then(|| query.to_string()),
            selected_item_id: None,
            form_data: None,
            confirmed: None,
        }),
    }
}

#[test]
fn eval_basic_arithmetic() {
    assert_eq!(eval_expr("2+3*4").unwrap(), 14.0);
    assert_eq!(eval_expr("(2+3)*4").unwrap(), 20.0);
    assert_eq!(eval_expr("7%3").unwrap(), 1.0);
    assert_eq!(eval_expr("-3+1").unwrap(), -2.0);
    assert_eq!(eval_expr("1e2+1").unwrap(), 101.0);
}

#[test]
fn eval_power_right_assoc_and_consts() {
    assert_eq!(eval_expr("2^10").unwrap(), 1024.0);
    assert_eq!(eval_expr("2^3^2").unwrap(), 512.0, "^ 右结合");
    assert_eq!(eval_expr("2^0.5").unwrap(), std::f64::consts::SQRT_2);
    let pi = eval_expr("pi*2").unwrap();
    assert!((pi - std::f64::consts::TAU).abs() < 1e-9);
}

#[test]
fn eval_errors() {
    assert_eq!(eval_expr(""), Err(EvalError::Empty));
    assert_eq!(eval_expr("1/0"), Err(EvalError::DivisionByZero));
    assert_eq!(eval_expr("(1+2"), Err(EvalError::UnterminatedGroup));
    assert_eq!(eval_expr("1+"), Err(EvalError::MissingOperand));
    assert_eq!(eval_expr("2 2"), Err(EvalError::MissingOperator(2)));
    assert!(matches!(eval_expr("abc"), Err(EvalError::Unexpected(_, _))));
    assert_eq!(
        eval_expr("(-1)^0.5"),
        Err(EvalError::Domain),
        "非整数幂开负根 → 非有限"
    );
}

/// R-13：257 层括号嵌套（以及 257 个一元符号链）→ `EvalError::Domain`
/// ——递归在展开前被拒，宿主进程不再有栈溢出（abort）风险。
#[test]
fn r13_depth_over_limit_rejected() {
    let deep = format!("{}1{}", "(".repeat(257), ")".repeat(257));
    assert_eq!(eval_expr(&deep), Err(EvalError::Domain));
    // 一元符号链同机制守卫（实现期发现的同源无界递归向量）
    let signs = "-".repeat(257);
    assert_eq!(eval_expr(&format!("{signs}1")), Err(EvalError::Domain));
}

/// R-13：256 层内正常求值（合法深嵌套不误拒）。
#[test]
fn r13_depth_at_limit_ok() {
    let deep = format!("{}1{}", "(".repeat(256), ")".repeat(256));
    assert_eq!(eval_expr(&deep), Ok(1.0));
    // 混合合法用例：括号 + 一元符号均在限内（100 个负号 = 偶次取负 → +1）
    assert_eq!(
        eval_expr(&format!(
            "{}{}1{}",
            "(".repeat(100),
            "-".repeat(100),
            ")".repeat(100)
        )),
        Ok(1.0)
    );
}

#[test]
fn format_number_trim() {
    assert_eq!(format_number(4.0), "4");
    assert_eq!(format_number(2.5), "2.5");
    assert_eq!(format_number(-0.0), "0");
    assert_eq!(format_number(1.0 / 3.0 * 3.0), "1", "浮点回整");
}

/// P2 回归锚：|v| ≥ 2¹²⁷ 越过 i128 上限——原 `as i128` 饱和转换把 2^128
/// 显示成 i128::MAX（貌似正确的错误答案）。
///
/// 显示形态（2026-10-10 用户定案 C）：≥1e21 回落科学计数法（对齐 JS
/// `Number.toString()` ≥1e21 语义），明示 f64 ~16 位精度边界，无尾随 0
/// 伪装精确问题；<1e21 的整数展开保持不变（1e20 在 f64 中精确可表示）。
#[test]
fn format_number_beyond_i128_range_is_exact() {
    assert_eq!(format_number(2.0f64.powi(128)), "3.402823669209385e38");
    assert_eq!(format_number(-2.0f64.powi(128)), "-3.402823669209385e38");
    // ≥1e21 阈值边界：1e21 自身即走科学计数法
    assert_eq!(format_number(1e21), "1e21");
    // <1e21 保持整数展开（1e20 = 2²⁰×5²⁰，f64 精确可表示）
    assert_eq!(format_number(1e20), "100000000000000000000");
    // i128 范围内行为回归
    assert_eq!(format_number(4.0), "4");
    // 负零防御：极小负数 round 为 -0.0，须与 -0.0 字面量同归一为 "0"
    assert_eq!(format_number(-1e-300), "0");
}

#[test]
fn invoke_evaluates_query_and_requests_clipboard() {
    let (result, effects) = handle_invoke(&invoke("calc.eval.query", "2+2*3"));
    assert!(matches!(result, CommandResult::ShowToast { .. }));
    if let CommandResult::ShowToast { message, .. } = &result {
        assert_eq!(message, "= 8");
    }
    assert_eq!(effects.len(), 1, "成功求值应复制到剪贴板");
    assert!(matches!(
        &effects[0],
        Effect::HostRequest {
            method: "host/set_clipboard",
            ..
        }
    ));
}

#[test]
fn invoke_strips_calc_prefix() {
    let (result, effects) = handle_invoke(&invoke("calc.eval", "calc 2+2"));
    assert!(matches!(result, CommandResult::ShowToast { .. }));
    assert_eq!(effects.len(), 1, "带 calc 前缀也应成功求值");
}

/// 真机反馈（2026-09-04）：用户照兜底项「= {query}」的提示直接输入 "=1+1"
/// 后选中 → 旧实现把 `=` 一并喂给求值器 → MissingOperand。前导 `=` 应剥离。
#[test]
fn invoke_strips_leading_equals() {
    let (result, effects) = handle_invoke(&invoke("calc.eval.query", "=1+1"));
    if let CommandResult::ShowToast { message, .. } = &result {
        assert_eq!(message, "= 2", "前导 = 应剥离后求值");
    } else {
        panic!("expected ShowToast");
    }
    assert_eq!(effects.len(), 1);
    // 前缀组合："calc = 2^8"
    let (result, _) = handle_invoke(&invoke("calc.eval", "calc = 2^8"));
    if let CommandResult::ShowToast { message, .. } = &result {
        assert_eq!(message, "= 256");
    } else {
        panic!("expected ShowToast");
    }
}

#[test]
fn invoke_reports_parse_error_without_effect() {
    let (result, effects) = handle_invoke(&invoke("calc.eval.query", "1/0"));
    assert!(matches!(result, CommandResult::ShowToast { .. }));
    if let CommandResult::ShowToast { message, .. } = &result {
        assert!(message.contains("无法计算"), "got {message}");
    }
    assert!(effects.is_empty());
}

#[test]
fn invoke_without_query_shows_usage() {
    let (result, effects) = handle_invoke(&invoke("calc.eval", ""));
    assert!(matches!(result, CommandResult::ShowToast { .. }));
    assert!(effects.is_empty());
}

// ── N8：函数 / 进制 / 日期 ──────────────────────────────────────

/// N8：函数求值——单参 / 双参 / 嵌套 / 常量实参混用。
#[test]
fn n8_functions_evaluate() {
    assert_eq!(eval_expr("sqrt(16)").unwrap(), 4.0);
    assert_eq!(eval_expr("abs(-3)").unwrap(), 3.0);
    assert_eq!(eval_expr("min(2, 5)").unwrap(), 2.0);
    assert_eq!(eval_expr("max(2, 5)").unwrap(), 5.0);
    assert_eq!(eval_expr("pow(2, 10)").unwrap(), 1024.0);
    assert_eq!(eval_expr("sqrt(sqrt(16))").unwrap(), 2.0);
    assert_eq!(eval_expr("round(2.5)").unwrap(), 3.0);
    assert_eq!(eval_expr("floor(2.9)").unwrap(), 2.0);
    assert_eq!(eval_expr("ceil(2.1)").unwrap(), 3.0);
    assert!(
        (eval_expr("log(100)").unwrap() - 2.0).abs() < 1e-9,
        "log = 常用对数"
    );
    assert_eq!(eval_expr("sin(0)").unwrap(), 0.0);
    // 表达式实参 + 常量混用
    assert_eq!(eval_expr("max(2*3, 5)").unwrap(), 6.0);
    assert!((eval_expr("sqrt(pi)").unwrap() - 1.772).abs() < 1e-3);
}

/// N8：函数错误面——未知函数 / arity / 定义域（NaN/±inf → Domain）。
#[test]
fn n8_function_errors() {
    assert_eq!(eval_expr("foo(1)"), Err(EvalError::Unexpected('f', 0)));
    assert_eq!(eval_expr("sqrt(1, 2)"), Err(EvalError::BadArity(0)));
    assert_eq!(eval_expr("min(1)"), Err(EvalError::BadArity(0)));
    assert_eq!(eval_expr("min(1, 2, 3)"), Err(EvalError::BadArity(0)));
    assert_eq!(eval_expr("sqrt(-1)"), Err(EvalError::Domain));
    assert_eq!(eval_expr("ln(0)"), Err(EvalError::Domain));
    assert_eq!(
        eval_expr("mod(5, 0)"),
        Err(EvalError::Domain),
        "除零经 NaN 归 Domain"
    );
    assert_eq!(eval_expr("exp(1000)"), Err(EvalError::Domain));
    // pi/e 常量后随 '(' 保持旧语义（顶层 MissingOperator），不被吞作函数
    assert!(matches!(
        eval_expr("pi(2)"),
        Err(EvalError::MissingOperator(_))
    ));
    // 深度守卫覆盖函数实参递归（R-13 既有 paren 用例语义在函数通道成立）
    let nested = format!("sqrt({}1{})", "sqrt(".repeat(256), ")".repeat(256));
    assert_eq!(eval_expr(&nested), Err(EvalError::Domain));
    // 单参调用内垃圾 → 统一 BadArity（非 ')' 收口语义，§parse_call）
    assert_eq!(eval_expr("sqrt(2 2)"), Err(EvalError::BadArity(0)));
}

/// N8：进制字面量——0x/0b/0o（含大写前缀）；`0e5` 等仍走十进制路径。
#[test]
fn n8_radix_literals() {
    assert_eq!(eval_expr("0xff").unwrap(), 255.0);
    assert_eq!(eval_expr("0XFF").unwrap(), 255.0);
    assert_eq!(eval_expr("0b101").unwrap(), 5.0);
    assert_eq!(eval_expr("0o17").unwrap(), 15.0);
    assert_eq!(eval_expr("0x1 + 0x1").unwrap(), 2.0);
    assert_eq!(eval_expr("0xff * 2").unwrap(), 510.0);
    assert!(eval_expr("0x").is_err(), "无数字位");
    assert!(eval_expr("0xg").is_err());
    assert_eq!(eval_expr("0e5").unwrap(), 0.0, "十进制科学计数法回归");
    assert_eq!(eval_expr("00").unwrap(), 0.0, "前导零十进制回归");
}

/// N8：进制转换——`X in hex|bin|oct|dec`；负数/小数/未知基数边界。
#[test]
fn n8_radix_conversion() {
    assert_eq!(
        eval("255 in hex").unwrap(),
        CalcOutcome::Radix("0xFF".into())
    );
    assert_eq!(
        eval("0xff in dec").unwrap(),
        CalcOutcome::Radix("255".into()),
        "dec 裸整数串"
    );
    assert_eq!(
        eval("0b101 in oct").unwrap(),
        CalcOutcome::Radix("0o5".into())
    );
    assert_eq!(
        eval("100 in bin").unwrap(),
        CalcOutcome::Radix("0b1100100".into())
    );
    assert_eq!(
        eval("16 in hex").unwrap(),
        CalcOutcome::Radix("0x10".into())
    );
    // 大小写不敏感的基数名
    assert_eq!(
        eval("255 in HEX").unwrap(),
        CalcOutcome::Radix("0xFF".into())
    );
    // 表达式 lhs
    assert_eq!(
        eval("2*8 in hex").unwrap(),
        CalcOutcome::Radix("0x10".into())
    );
    // 边界：负数 / 小数 / 未知基数（放行常规路径）
    assert_eq!(eval("-4 in hex"), Err(EvalError::NotInteger));
    assert_eq!(eval("2.5 in hex"), Err(EvalError::NotInteger));
    assert!(matches!(eval("2 in x"), Err(EvalError::MissingOperator(_))));
}

/// N8：日期形态——today/now/位移/错误形态；`todayx` 不误吞为日期前缀。
#[test]
fn n8_date_forms() {
    use chrono::Duration as CDur;
    // today（零位移）= 本地今天 + 星期后缀
    let expected_today = {
        let d = Local::now().date_naive();
        format!("{d}")
    };
    match eval("today").unwrap() {
        CalcOutcome::Text(t) => {
            assert!(
                t.starts_with(&expected_today),
                "today = 本地日期前缀（实得 {t}）"
            );
            assert!(
                t.contains('周') || t.contains("Mon") || t.contains("Tue"),
                "带星期后缀"
            );
        }
        other => panic!("today 应为 Text，实得 {other:?}"),
    }
    // now 形态 = YYYY-MM-DD HH:MM
    match eval("now").unwrap() {
        CalcOutcome::Text(t) => {
            assert_eq!(t.len(), 16, "now = YYYY-MM-DD HH:MM（实得 {t}）");
            assert!(t.contains(':'));
        }
        other => panic!("now 应为 Text，实得 {other:?}"),
    }
    // 位移：与 impl 同法计算期望日（格式锁 + 算术锁）
    match eval("today + 30 days").unwrap() {
        CalcOutcome::Text(t) => {
            let want = (Local::now().date_naive() + CDur::days(30)).to_string();
            assert!(
                t.starts_with(&want),
                "today + 30 days（实得 {t}，期望前缀 {want}）"
            );
        }
        other => panic!("应为 Text，实得 {other:?}"),
    }
    match eval("today - 2 weeks").unwrap() {
        CalcOutcome::Text(t) => {
            let want = (Local::now().date_naive() - CDur::days(14)).to_string();
            assert!(t.starts_with(&want), "today - 2 weeks（实得 {t}）");
        }
        other => panic!("应为 Text，实得 {other:?}"),
    }
    // 紧凑空白与单位缩写
    assert!(eval("today+30days").is_ok());
    assert!(eval("today + 3 d").is_ok());
    // 错误形态
    assert_eq!(eval("today + 3 months"), Err(EvalError::BadDate));
    assert_eq!(eval("today +"), Err(EvalError::BadDate));
    assert_eq!(eval("today + x days"), Err(EvalError::BadDate));
    // todayx 不进日期分支 → 常规路径 unknown ident
    assert!(matches!(eval("todayx"), Err(EvalError::Unexpected('t', 0))));
}

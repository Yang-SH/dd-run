use super::*;

fn m(s: &str) -> Frame {
    Frame::Message(s.to_string())
}

#[test]
fn splits_multiple_messages_in_one_chunk() {
    let mut d = Decoder::with_default_limit();
    let frames = d.push(b"{\"a\":1}\n{\"a\":2}\n");
    assert_eq!(frames, vec![m("{\"a\":1}"), m("{\"a\":2}")]);
    assert_eq!(d.buffered(), 0);
}

/// P3 回归锚：单 chunk 万行应全部成帧、一行不丢（旧 O(n²) 实现语义等价，
/// 本测试锁定正确性；性能另见 `push_quadratic_regression_bound`）。
#[test]
fn push_many_small_lines_in_one_chunk_is_all_frames() {
    let mut d = Decoder::with_default_limit();
    let mut chunk = Vec::with_capacity(30_000);
    for _ in 0..10_000 {
        chunk.extend_from_slice(b"{}\n");
    }
    let frames = d.push(&chunk);
    assert_eq!(frames.len(), 10_000, "单 chunk 万行应全部成帧，一行不丢");
    assert!(frames.iter().all(|f| matches!(f, Frame::Message(_))));
    assert!(d.buf.is_empty(), "无残留");
}

/// P3 性能回归（宽松阈值防 CI 抖动；debug 构建下也须通过）：旧 O(n²)
/// 实现 debug 下 20 万小行 > 数秒，O(n) 新实现 < 1s（余量 10 倍）。
#[test]
fn push_quadratic_regression_bound() {
    let mut d = Decoder::with_default_limit();
    let mut chunk = Vec::with_capacity(400_000);
    for _ in 0..200_000 {
        chunk.extend_from_slice(b"x\n");
    }
    let t = std::time::Instant::now();
    let frames = d.push(&chunk);
    assert_eq!(frames.len(), 200_000);
    assert!(
        t.elapsed() < std::time::Duration::from_secs(1),
        "elapsed = {:?}",
        t.elapsed()
    );
}

#[test]
fn retains_partial_message_across_pushes() {
    // §2.4：一次 read 可能返回半条消息
    let mut d = Decoder::with_default_limit();
    assert!(d.push(b"{\"a\":").is_empty());
    assert_eq!(d.buffered(), 5);
    let frames = d.push(b"1}\n");
    assert_eq!(frames, vec![m("{\"a\":1}")]);
}

#[test]
fn strips_trailing_cr() {
    let mut d = Decoder::with_default_limit();
    let frames = d.push(b"{\"a\":1}\r\n");
    assert_eq!(frames, vec![m("{\"a\":1}")]);
}

#[test]
fn ignores_empty_lines() {
    let mut d = Decoder::with_default_limit();
    let frames = d.push(b"\n\n{\"a\":1}\n\n");
    assert_eq!(frames, vec![m("{\"a\":1}")]);
}

#[test]
fn rejects_oversized_message() {
    let mut d = Decoder::new(8);
    let frames = d.push(b"123456789\n{\"a\":1}\n");
    assert_eq!(
        frames,
        vec![Frame::TooLarge { size: 9, max: 8 }, m("{\"a\":1}")]
    );
}

#[test]
fn reports_invalid_utf8() {
    let mut d = Decoder::with_default_limit();
    let frames = d.push(&b"\xff\xfe\n"[..]);
    assert_eq!(frames, vec![Frame::InvalidUtf8]);
}

// ── S-02（2026-09-23）：未终止残留同样受 max 约束 ──

/// 对端持续发送**不含换行**的字节流：缓冲区必须有界，且只报一次 `TooLarge`。
#[test]
fn unterminated_stream_is_bounded_and_reports_once() {
    let mut d = Decoder::new(1024);
    let chunk = vec![b'A'; 512];
    let mut too_large = 0usize;
    for _ in 0..8 {
        // 共 4 KiB，上限 1 KiB
        for f in d.push(&chunk) {
            if matches!(f, Frame::TooLarge { .. }) {
                too_large += 1;
            }
        }
    }
    assert_eq!(too_large, 1, "超限只报一次（避免帧洪泛）");
    assert!(
        d.buffered() <= 1024,
        "残留缓冲必须受上限约束，实得 {}",
        d.buffered()
    );
    assert!(d.is_poisoned(), "超限后应毒化");
}

/// 毒化后：入参全丢、零帧、缓冲不增长；`reset()` 后恢复可用。
#[test]
fn poisoned_decoder_discards_until_reset() {
    let mut d = Decoder::new(8);
    let _ = d.push(&[b'A'; 64]); // 触发毒化
    assert!(d.is_poisoned());

    let frames = d.push(b"{\"a\":1}\n");
    assert!(frames.is_empty(), "毒化期间不得产出任何帧");
    assert_eq!(d.buffered(), 0, "毒化期间不得累积");

    d.reset();
    assert!(!d.is_poisoned());
    let frames = d.push(b"{\"a\":1}\n");
    assert_eq!(frames, vec![m("{\"a\":1}")], "reset 后恢复切帧");
}

/// 边界：残留恰好等于上限**不**毒化；多 1 字节才毒化（与 `line.len() > max` 同口径）。
#[test]
fn residual_limit_boundary_is_exclusive() {
    let mut d = Decoder::new(16);
    assert!(d.push(&[b'A'; 16]).is_empty(), "恰好等于上限 → 不报错");
    assert!(!d.is_poisoned());
    let frames = d.push(b"B");
    assert_eq!(
        frames,
        vec![Frame::TooLarge { size: 17, max: 16 }],
        "多 1 字节即超限"
    );
}

#[test]
fn encode_appends_newline_and_rejects_bare_newline() {
    assert_eq!(encode("{}").unwrap(), b"{}\n");
    assert_eq!(encode("a\nb"), Err(BareNewlineError));
}

#[test]
fn message_roundtrip_via_serde() {
    use crate::model::CommandResult;
    let r = CommandResult::ShowToast {
        message: "= 2".into(),
        duration_ms: Some(2000),
    };
    let bytes = encode_message(&r).unwrap();
    assert_eq!(
        &bytes[..],
        b"{\"kind\":\"ShowToast\",\"args\":{\"message\":\"= 2\",\"duration_ms\":2000}}\n"
    );
    let line = std::str::from_utf8(&bytes).unwrap().trim_end_matches('\n');
    let back: CommandResult = decode_message(line).unwrap();
    assert_eq!(back, r);
}

use crate::capture::{compute_capture_rect, preprocess_for_ocr, CapturedRegion};
use crate::ocr::{clean_word, hit_test_word, OcrResult, OcrWordBox};
use widget_core::Rect;

fn sample_ocr() -> OcrResult {
    OcrResult {
        lines: vec!["An ephemeral, state-of-the-art idea.".to_string()],
        words: vec![
            OcrWordBox {
                text: "An".to_string(),
                x: 20.0,
                y: 40.0,
                width: 24.0,
                height: 20.0,
                line_index: 0,
            },
            OcrWordBox {
                text: "ephemeral,".to_string(),
                x: 52.0,
                y: 40.0,
                width: 96.0,
                height: 20.0,
                line_index: 0,
            },
            OcrWordBox {
                text: "state-of-the-art".to_string(),
                x: 158.0,
                y: 40.0,
                width: 140.0,
                height: 20.0,
                line_index: 0,
            },
        ],
    }
}

#[test]
fn test_clean_word_preserves_internal_hyphen_and_apostrophe() {
    assert_eq!(clean_word("\"ephemeral,\""), "ephemeral");
    assert_eq!(clean_word("(state-of-the-art!)"), "state-of-the-art");
    assert_eq!(clean_word("don't."), "don't");
    assert_eq!(clean_word("（测试）。"), "测试");
}

#[test]
fn test_hit_test_exact_and_screen_rect() {
    let hit = hit_test_word(&sample_ocr(), (90, 50), (100, 200), 1.0).expect("should hit");
    assert_eq!(hit.word, "ephemeral");
    assert_eq!(hit.context_line, "An ephemeral, state-of-the-art idea.");
    assert_eq!(
        hit.screen_rect,
        Rect {
            left: 152,
            top: 240,
            right: 248,
            bottom: 260,
        }
    );
}

#[test]
fn test_hit_test_merges_adjacent_cjk_chars() {
    let ocr = OcrResult {
        lines: vec!["屏幕查词工具".to_string()],
        words: vec![
            OcrWordBox {
                text: "屏".to_string(),
                x: 10.0,
                y: 10.0,
                width: 16.0,
                height: 16.0,
                line_index: 0,
            },
            OcrWordBox {
                text: "幕".to_string(),
                x: 27.0,
                y: 10.0,
                width: 16.0,
                height: 16.0,
                line_index: 0,
            },
            OcrWordBox {
                text: "查".to_string(),
                x: 44.0,
                y: 10.0,
                width: 16.0,
                height: 16.0,
                line_index: 0,
            },
            OcrWordBox {
                text: "词".to_string(),
                x: 61.0,
                y: 10.0,
                width: 16.0,
                height: 16.0,
                line_index: 0,
            },
        ],
    };
    let hit = hit_test_word(&ocr, (34, 18), (0, 0), 1.0).expect("should hit CJK");
    assert_eq!(hit.word, "屏幕查词");
}

#[test]
fn test_hit_test_nearest_fallback_and_far_miss() {
    let near = hit_test_word(&sample_ocr(), (153, 50), (0, 0), 1.0).expect("should fallback");
    assert_eq!(near.word, "ephemeral");
    assert!(hit_test_word(&sample_ocr(), (500, 160), (0, 0), 1.0).is_none());
}

#[test]
fn test_compute_capture_rect_clamps_to_monitor() {
    let monitor = Rect {
        left: 0,
        top: 0,
        right: 1920,
        bottom: 1080,
    };
    let rect = compute_capture_rect((10, 10), (640.0, 180.0), monitor, 1.25);
    assert_eq!(rect.left, 0);
    assert_eq!(rect.top, 0);
    assert_eq!(rect.right, 800);
    assert_eq!(rect.bottom, 225);
}

#[test]
fn test_preprocess_for_ocr_upscales_small_and_large_regions_with_opaque_alpha() {
    let small = CapturedRegion {
        width: 4,
        height: 2,
        bgra: vec![200u8; 4 * 2 * 4],
        screen_rect: Rect {
            left: 0,
            top: 0,
            right: 4,
            bottom: 2,
        },
        local_cursor: (2, 1),
        scale: 1.0,
    };
    let prep_small = preprocess_for_ocr(&small);
    assert_eq!(prep_small.width, 12);
    assert_eq!(prep_small.height, 6);
    assert_eq!(prep_small.upscale_factor, 3.0);
    assert!(prep_small
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .all(|px| px[3] == 255));

    let large = CapturedRegion {
        width: 700,
        height: 2,
        bgra: vec![200u8; 700 * 2 * 4],
        screen_rect: Rect {
            left: 0,
            top: 0,
            right: 700,
            bottom: 2,
        },
        local_cursor: (350, 1),
        scale: 1.0,
    };
    let prep_large = preprocess_for_ocr(&large);
    assert_eq!(prep_large.width, 1400);
    assert_eq!(prep_large.height, 4);
    assert_eq!(prep_large.upscale_factor, 2.0);
    assert!(prep_large
        .bgra
        .as_chunks::<4>()
        .0
        .iter()
        .all(|px| px[3] == 255));
}

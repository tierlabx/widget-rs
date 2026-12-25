use crate::ocr::{is_cjk_char, OcrWordBox};
use std::collections::VecDeque;

const DB_THRESH: f32 = 0.2;
const BOX_THRESH: f32 = 0.4;
const UNCLIP_RATIO: f32 = 1.4;

/// 检测模型输出的单行文本框（原始裁切图坐标）
#[derive(Clone, Debug, PartialEq)]
pub struct DetBox {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub score: f32,
}

/// 解析 PP-OCRv6 `inference.yml` 中 `character_dict:` 列表
///
/// 第 0 位固定为 CTC blank token，末尾按 PaddleOCR 惯例补 `" "` 空格字符。
pub fn parse_character_dict_from_yml(content: &str) -> Vec<String> {
    let mut dict = vec![String::new()];
    let mut in_dict = false;
    let mut base_indent: Option<usize> = None;

    for raw_line in content.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let indent = raw_line.len() - raw_line.trim_start().len();

        if !in_dict {
            if trimmed == "character_dict:" || trimmed.starts_with("character_dict:") {
                in_dict = true;
                base_indent = Some(indent);
            }
            continue;
        }

        if let Some(bi) = base_indent {
            if indent <= bi && !trimmed.starts_with('-') {
                break;
            }
        }

        if let Some(rest) = trimmed.strip_prefix('-') {
            let item = unquote_yaml_scalar(rest.trim());
            dict.push(item);
        }
    }

    if dict.len() > 1 && !dict.iter().any(|s| s == " ") {
        dict.push(" ".to_string());
    }
    dict
}

fn unquote_yaml_scalar(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        raw[1..raw.len() - 1].replace("''", "'")
    } else if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        serde_json::from_str::<String>(raw).unwrap_or_else(|_| raw[1..raw.len() - 1].to_string())
    } else {
        raw.to_string()
    }
}

/// 从 DBNet 概率图中提取连通域文本框并按行顺序排列（映射回原始图像坐标）
pub fn extract_db_boxes(
    prob_map: &[f32],
    map_w: usize,
    map_h: usize,
    src_w: f32,
    src_h: f32,
) -> Vec<DetBox> {
    if map_w == 0 || map_h == 0 || prob_map.len() < map_w * map_h {
        return Vec::new();
    }

    let mut visited = vec![false; map_w * map_h];
    let mut queue = VecDeque::new();
    let mut boxes = Vec::new();
    let scale_x = src_w / map_w as f32;
    let scale_y = src_h / map_h as f32;

    for sy in 0..map_h {
        for sx in 0..map_w {
            let idx = sy * map_w + sx;
            if visited[idx] || prob_map[idx] < DB_THRESH {
                continue;
            }

            visited[idx] = true;
            queue.push_back((sx, sy));

            let mut min_x = sx;
            let mut max_x = sx;
            let mut min_y = sy;
            let mut max_y = sy;
            let mut count = 0usize;
            let mut sum_prob = 0.0f32;

            while let Some((cx, cy)) = queue.pop_front() {
                let ci = cy * map_w + cx;
                count += 1;
                sum_prob += prob_map[ci];
                min_x = min_x.min(cx);
                max_x = max_x.max(cx);
                min_y = min_y.min(cy);
                max_y = max_y.max(cy);

                let neighbors = [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ];
                for (nx, ny) in neighbors {
                    if nx < map_w && ny < map_h {
                        let ni = ny * map_w + nx;
                        if !visited[ni] && prob_map[ni] >= DB_THRESH {
                            visited[ni] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }

            let bw = (max_x - min_x + 1) as f32;
            let bh = (max_y - min_y + 1) as f32;
            let avg_score = sum_prob / count.max(1) as f32;
            if count < 6 || avg_score < BOX_THRESH || bw < 3.0 || bh < 3.0 {
                continue;
            }

            // 按 DBNet 惯例依据面积与周长比值外扩文本框
            let area = bw * bh;
            let perim = (bw + bh) * 2.0;
            let expand = (area * (UNCLIP_RATIO - 1.0) / perim.max(1.0)).clamp(1.0, 18.0);

            let x1 = ((min_x as f32 - expand) * scale_x).clamp(0.0, src_w);
            let y1 = ((min_y as f32 - expand) * scale_y).clamp(0.0, src_h);
            let x2 = ((max_x as f32 + 1.0 + expand) * scale_x).clamp(0.0, src_w);
            let y2 = ((max_y as f32 + 1.0 + expand) * scale_y).clamp(0.0, src_h);

            if x2 - x1 >= 6.0 && y2 - y1 >= 6.0 {
                boxes.push(DetBox {
                    x: x1,
                    y: y1,
                    w: x2 - x1,
                    h: y2 - y1,
                    score: avg_score,
                });
            }
        }
    }

    // 阅读顺序排序：垂直中心差小于行高一半视作同一行，同行按 X 升序
    boxes.sort_by(|a, b| {
        let ay = a.y + a.h * 0.5;
        let by = b.y + b.h * 0.5;
        let line_tol = a.h.min(b.h) * 0.5;
        if (ay - by).abs() <= line_tol {
            a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal)
        } else {
            ay.partial_cmp(&by).unwrap_or(std::cmp::Ordering::Equal)
        }
    });
    boxes
}

struct CharSpan {
    ch: String,
    t_start: usize,
    t_end: usize,
}

fn is_latin_word_char(s: &str) -> bool {
    let mut chars = s.chars();
    match (chars.next(), chars.next()) {
        (Some(c), None) => c.is_ascii_alphanumeric() || matches!(c, '-' | '\''),
        _ => false,
    }
}

/// CTC 贪心解码，并按时间步区间映射回像素 X 范围生成单词/CJK 单字框
pub fn ctc_decode_word_boxes(
    logits: &[f32],
    steps: usize,
    num_classes: usize,
    charset: &[String],
    det_box: &DetBox,
    line_index: usize,
) -> (String, Vec<OcrWordBox>) {
    if steps == 0 || num_classes == 0 || logits.len() < steps * num_classes {
        return (String::new(), Vec::new());
    }

    let mut spans: Vec<CharSpan> = Vec::new();
    let mut prev_idx: usize = 0;

    for t in 0..steps {
        let row = &logits[t * num_classes..(t + 1) * num_classes];
        let mut best_i = 0usize;
        let mut best_v = f32::NEG_INFINITY;
        for (i, &v) in row.iter().enumerate() {
            if v > best_v {
                best_v = v;
                best_i = i;
            }
        }
        if best_i != 0 {
            if best_i == prev_idx {
                if let Some(last) = spans.last_mut() {
                    last.t_end = t + 1;
                }
            } else if let Some(ch) = charset.get(best_i) {
                if !ch.is_empty() {
                    spans.push(CharSpan {
                        ch: ch.clone(),
                        t_start: t,
                        t_end: t + 1,
                    });
                }
            }
        }
        prev_idx = best_i;
    }

    let full_text: String = spans.iter().map(|s| s.ch.as_str()).collect();
    let step_to_x = |t: usize| det_box.x + (t as f32 / steps as f32) * det_box.w;

    let mut words = Vec::new();
    let mut i = 0;
    while i < spans.len() {
        let ch = spans[i].ch.as_str();
        if ch.trim().is_empty() {
            i += 1;
            continue;
        }
        if is_latin_word_char(ch) {
            let start = i;
            let mut text = String::new();
            while i < spans.len() && is_latin_word_char(&spans[i].ch) {
                text.push_str(&spans[i].ch);
                i += 1;
            }
            let x1 = step_to_x(spans[start].t_start);
            let x2 = step_to_x(spans[i - 1].t_end).max(x1 + 4.0);
            words.push(OcrWordBox {
                text,
                x: x1,
                y: det_box.y,
                width: x2 - x1,
                height: det_box.h,
                line_index,
            });
        } else {
            let x1 = step_to_x(spans[i].t_start);
            let x2 = step_to_x(spans[i].t_end).max(x1 + 4.0);
            if ch.chars().any(is_cjk_char) || !ch.trim().is_empty() {
                words.push(OcrWordBox {
                    text: ch.to_string(),
                    x: x1,
                    y: det_box.y,
                    width: x2 - x1,
                    height: det_box.h,
                    line_index,
                });
            }
            i += 1;
        }
    }

    (full_text.trim().to_string(), words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_character_dict_from_yml() {
        let yml = "PostProcess:\n  character_dict:\n    - 'a'\n    - 'b'\n    - 你\n    - ''''\nOther: true\n";
        let dict = parse_character_dict_from_yml(yml);
        assert_eq!(dict[0], "");
        assert_eq!(dict[1], "a");
        assert_eq!(dict[2], "b");
        assert_eq!(dict[3], "你");
        assert_eq!(dict[4], "'");
        assert_eq!(dict.last().map(String::as_str), Some(" "));
    }

    #[test]
    fn test_extract_db_boxes_finds_connected_component() {
        let w = 20;
        let h = 10;
        let mut map = vec![0.0f32; w * h];
        for y in 2..6 {
            for x in 3..10 {
                map[y * w + x] = 0.9;
            }
        }
        let boxes = extract_db_boxes(&map, w, h, 200.0, 100.0);
        assert_eq!(boxes.len(), 1);
        assert!(boxes[0].x < 35.0 && boxes[0].w > 60.0);
        assert!(boxes[0].score > 0.85);
    }

    #[test]
    fn test_ctc_decode_word_boxes_aligns_latin_and_cjk() {
        let charset = vec![
            "".to_string(),
            "h".to_string(),
            "i".to_string(),
            " ".to_string(),
            "你".to_string(),
        ];
        // 时间步: h, h, blank, i, space, 你
        let seq = [1usize, 1, 0, 2, 3, 4];
        let num_c = charset.len();
        let mut logits = vec![0.0f32; seq.len() * num_c];
        for (t, &cls) in seq.iter().enumerate() {
            logits[t * num_c + cls] = 5.0;
        }
        let det = DetBox {
            x: 10.0,
            y: 20.0,
            w: 120.0,
            h: 24.0,
            score: 0.95,
        };
        let (text, words) = ctc_decode_word_boxes(&logits, seq.len(), num_c, &charset, &det, 0);
        assert_eq!(text, "hi 你");
        assert_eq!(words.len(), 2);
        assert_eq!(words[0].text, "hi");
        assert_eq!(words[1].text, "你");
        assert!(words[0].x < words[1].x);
    }
}

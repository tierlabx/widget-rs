use crate::ocr::{clean_word, is_cjk_char, OcrResult, OcrWordBox};
use crate::types::{CandidateKind, TermCandidate};
use widget_core::Rect;

const MAX_CANDIDATES: usize = 3;
const MAX_LINE_CANDIDATE_CHARS: usize = 80;

/// 构建目标行及其上下相邻行组成的多行上下文段落（供 AI 语境理解）
pub fn build_multiline_context(lines: &[String], line_index: usize) -> String {
    if lines.is_empty() {
        return String::new();
    }
    let start = line_index.saturating_sub(1);
    let end = (line_index + 1).min(lines.len().saturating_sub(1));
    lines[start..=end]
        .iter()
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn union_rect(words: &[OcrWordBox], origin: (i32, i32)) -> Rect {
    let mut x1 = f32::MAX;
    let mut y1 = f32::MAX;
    let mut x2 = f32::MIN;
    let mut y2 = f32::MIN;
    for w in words {
        x1 = x1.min(w.x);
        y1 = y1.min(w.y);
        x2 = x2.max(w.x + w.width);
        y2 = y2.max(w.y + w.height);
    }
    Rect {
        left: origin.0 + x1.round() as i32,
        top: origin.1 + y1.round() as i32,
        right: origin.0 + x2.round() as i32,
        bottom: origin.1 + y2.round() as i32,
    }
}

fn join_cleaned_words(words: &[OcrWordBox], is_cjk: bool) -> String {
    if is_cjk {
        words
            .iter()
            .map(|w| clean_word(&w.text))
            .filter(|s| !s.is_empty())
            .collect::<String>()
    } else {
        words
            .iter()
            .map(|w| clean_word(&w.text))
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn is_valid_latin_neighbor(raw: &str) -> bool {
    let cleaned = clean_word(raw);
    cleaned.len() >= 2 || cleaned == "I"
}

fn push_unique(out: &mut Vec<TermCandidate>, text: String, rect: Rect, kind: CandidateKind) {
    let trimmed = text.trim();
    if trimmed.is_empty() || out.len() >= MAX_CANDIDATES {
        return;
    }
    let key = trimmed.to_ascii_lowercase();
    if out.iter().any(|c| c.text.to_ascii_lowercase() == key) {
        return;
    }
    out.push(TermCandidate {
        text: trimmed.to_string(),
        screen_rect: rect,
        kind,
    });
}

/// 基于 OCR 命中词及同行相邻词生成精简候选列表（主词 + 最多 1 个高质量词组 + 整句）
pub fn build_term_candidates(
    result: &OcrResult,
    picked_idx: usize,
    primary_word: &str,
    primary_rect: Rect,
    origin: (i32, i32),
) -> Vec<TermCandidate> {
    let mut out = Vec::with_capacity(MAX_CANDIDATES);
    push_unique(
        &mut out,
        primary_word.to_string(),
        primary_rect,
        CandidateKind::Word,
    );

    let Some(picked) = result.words.get(picked_idx) else {
        return out;
    };
    let line_idx = picked.line_index;

    let line_entries: Vec<(usize, &OcrWordBox)> = result
        .words
        .iter()
        .enumerate()
        .filter(|(_, w)| w.line_index == line_idx && !clean_word(&w.text).is_empty())
        .collect();
    let Some(pos) = line_entries.iter().position(|(idx, _)| *idx == picked_idx) else {
        return out;
    };

    let primary_is_cjk = primary_word.chars().any(is_cjk_char);

    if primary_is_cjk {
        // CJK：若为主合并词，仅补充光标单字
        let single_clean = clean_word(&picked.text);
        if !single_clean.is_empty() && single_clean != primary_word {
            push_unique(
                &mut out,
                single_clean,
                union_rect(std::slice::from_ref(picked), origin),
                CandidateKind::Word,
            );
        } else if pos + 1 < line_entries.len() {
            let slice = [line_entries[pos].1.clone(), line_entries[pos + 1].1.clone()];
            push_unique(
                &mut out,
                join_cleaned_words(&slice, true),
                union_rect(&slice, origin),
                CandidateKind::Phrase,
            );
        }
    } else {
        // 拉丁词：过滤 OCR 碎片单字符词，优先右邻有效词，其次左邻有效词
        let mut added_phrase = false;
        if pos + 1 < line_entries.len() && is_valid_latin_neighbor(&line_entries[pos + 1].1.text) {
            let slice = [line_entries[pos].1.clone(), line_entries[pos + 1].1.clone()];
            push_unique(
                &mut out,
                join_cleaned_words(&slice, false),
                union_rect(&slice, origin),
                CandidateKind::Phrase,
            );
            added_phrase = true;
        }
        if !added_phrase && pos > 0 && is_valid_latin_neighbor(&line_entries[pos - 1].1.text) {
            let slice = [line_entries[pos - 1].1.clone(), line_entries[pos].1.clone()];
            push_unique(
                &mut out,
                join_cleaned_words(&slice, false),
                union_rect(&slice, origin),
                CandidateKind::Phrase,
            );
        }
    }

    // 追加整行候选（去重且不超过 80 字符）
    let line_text = result
        .lines
        .get(line_idx)
        .map(|s| s.trim().to_string())
        .unwrap_or_default();
    if !line_text.is_empty() && line_text.chars().count() <= MAX_LINE_CANDIDATE_CHARS {
        let all_words: Vec<OcrWordBox> = line_entries.iter().map(|(_, w)| (*w).clone()).collect();
        if !all_words.is_empty() {
            push_unique(
                &mut out,
                line_text,
                union_rect(&all_words, origin),
                CandidateKind::Line,
            );
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn word(text: &str, x: f32, y: f32, w: f32, line: usize) -> OcrWordBox {
        OcrWordBox {
            text: text.to_string(),
            x,
            y,
            width: w,
            height: 20.0,
            line_index: line,
        }
    }

    #[test]
    fn test_build_multiline_context() {
        let lines = vec![
            "First line".to_string(),
            "Target line".to_string(),
            "Third line".to_string(),
            "Fourth line".to_string(),
        ];
        assert_eq!(
            build_multiline_context(&lines, 1),
            "First line\nTarget line\nThird line"
        );
        assert_eq!(
            build_multiline_context(&lines, 0),
            "First line\nTarget line"
        );
    }

    #[test]
    fn test_build_term_candidates_latin_compact_and_filters_noise() {
        let ocr = OcrResult {
            lines: vec!["take a deep breath".to_string()],
            words: vec![
                word("take", 10.0, 10.0, 40.0, 0),
                word("a", 56.0, 10.0, 14.0, 0),
                word("deep", 76.0, 10.0, 44.0, 0),
                word("breath", 126.0, 10.0, 56.0, 0),
            ],
        };
        let primary_rect = Rect {
            left: 176,
            top: 210,
            right: 220,
            bottom: 230,
        };
        let cands = build_term_candidates(&ocr, 2, "deep", primary_rect, (100, 200));
        assert_eq!(cands.len(), 3);
        assert_eq!(cands[0].text, "deep");
        assert_eq!(cands[1].text, "deep breath");
        assert_eq!(cands[2].kind, CandidateKind::Line);
        assert_eq!(cands[2].screen_rect.left, 110);
        assert_eq!(cands[2].screen_rect.right, 282);

        // OCR 把 "and" 拆成 "a" 时不应生成 "Commit a" 噪声短语
        let noisy = OcrResult {
            lines: vec!["Commit a nd push".to_string()],
            words: vec![
                word("Commit", 0.0, 0.0, 50.0, 0),
                word("a", 54.0, 0.0, 10.0, 0),
                word("nd", 68.0, 0.0, 20.0, 0),
            ],
        };
        let noisy_cands = build_term_candidates(&noisy, 0, "Commit", primary_rect, (0, 0));
        assert!(!noisy_cands.iter().any(|c| c.text == "Commit a"));
        assert_eq!(noisy_cands.len(), 2);
    }

    #[test]
    fn test_build_term_candidates_cjk_compact() {
        let ocr = OcrResult {
            lines: vec!["屏幕查词".to_string()],
            words: vec![
                word("屏", 10.0, 10.0, 16.0, 0),
                word("幕", 26.0, 10.0, 16.0, 0),
                word("查", 42.0, 10.0, 16.0, 0),
                word("词", 58.0, 10.0, 16.0, 0),
            ],
        };
        let primary_rect = Rect {
            left: 10,
            top: 10,
            right: 74,
            bottom: 30,
        };
        let cands = build_term_candidates(&ocr, 1, "屏幕查词", primary_rect, (0, 0));
        assert!(cands.len() <= 3);
        assert_eq!(cands[0].text, "屏幕查词");
        assert!(cands.iter().any(|c| c.text == "幕"));
    }
}

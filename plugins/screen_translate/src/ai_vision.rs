use crate::capture::CapturedRegion;
use crate::config::ScreenTranslateConfig;
use crate::types::ContextExplain;
use image::{ImageBuffer, Rgb};
use serde::Deserialize;
use widget_core::http::HttpTimeouts;
use widget_core::http_post::http_post_json;
use widget_core::Rect;

/// AI 视觉直读结果（单次多模态请求完成识词与语境解释）
pub struct VisionLookupOutput {
    pub word: String,
    pub phonetic: Option<String>,
    pub context_line: String,
    pub explain: ContextExplain,
    pub screen_rect: Rect,
}

#[derive(Deserialize)]
struct VisionChatResponse {
    choices: Vec<VisionChoice>,
}

#[derive(Deserialize)]
struct VisionChoice {
    message: VisionMessage,
}

#[derive(Deserialize)]
struct VisionMessage {
    content: String,
}

#[derive(Deserialize)]
struct VisionPayload {
    #[serde(default)]
    word: String,
    #[serde(default)]
    phonetic: Option<String>,
    #[serde(default)]
    meaning: String,
    #[serde(default)]
    sentence: Option<String>,
    #[serde(default)]
    context_line: Option<String>,
    #[serde(default)]
    alternatives: Vec<String>,
}

/// 纯 Rust 标准 Base64 编码器（避免额外引入依赖 crate）
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = if chunk.len() > 1 { chunk[1] as u32 } else { 0 };
        let b2 = if chunk.len() > 2 { chunk[2] as u32 } else { 0 };
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        if chunk.len() > 1 {
            out.push(TABLE[((n >> 6) & 63) as usize] as char);
        } else {
            out.push('=');
        }
        if chunk.len() > 2 {
            out.push(TABLE[(n & 63) as usize] as char);
        } else {
            out.push('=');
        }
    }
    out
}

/// 将内存截屏 BGRA 缓冲编码为 PNG Base64 字符串；可选在光标处绘制醒目十字准星
pub fn encode_region_png_base64(
    region: &CapturedRegion,
    draw_crosshair: bool,
) -> anyhow::Result<String> {
    let w = region.width.max(1) as u32;
    let h = region.height.max(1) as u32;
    let mut img: ImageBuffer<Rgb<u8>, Vec<u8>> = ImageBuffer::new(w, h);

    for (idx, px) in region.bgra.as_chunks::<4>().0.iter().enumerate() {
        let x = (idx as u32) % w;
        let y = (idx as u32) / w;
        if y < h {
            img.put_pixel(x, y, Rgb([px[2], px[1], px[0]]));
        }
    }

    if draw_crosshair {
        let cx = region.local_cursor.0.clamp(0, w.saturating_sub(1) as i32) as u32;
        let cy = region.local_cursor.1.clamp(0, h.saturating_sub(1) as i32) as u32;
        let red = Rgb([239, 68, 68]);
        for dx in -8i32..=8 {
            if dx.abs() < 2 {
                continue;
            }
            let x = (cx as i32 + dx).clamp(0, w.saturating_sub(1) as i32) as u32;
            img.put_pixel(x, cy, red);
        }
        for dy in -8i32..=8 {
            if dy.abs() < 2 {
                continue;
            }
            let y = (cy as i32 + dy).clamp(0, h.saturating_sub(1) as i32) as u32;
            img.put_pixel(cx, y, red);
        }
    }

    let mut png_bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut png_bytes);
    img.write_to(&mut cursor, image::ImageFormat::Png)?;
    Ok(encode_base64(&png_bytes))
}

/// 使用多模态视觉大模型直接识别红色准星指向的文字并给出语境翻译
pub fn recognize_and_explain(
    region: &CapturedRegion,
    cfg: &ScreenTranslateConfig,
) -> anyhow::Result<VisionLookupOutput> {
    let base = cfg.ai_base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        anyhow::bail!("使用 AI 视觉识图前请在设置中配置 Base URL 与 API Key");
    }
    let endpoint = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };
    let model = cfg.effective_vision_model();
    if model.is_empty() {
        anyhow::bail!("未配置 AI 视觉模型名称");
    }

    let img_b64 = encode_region_png_base64(region, true)?;
    let system_prompt = "你是屏幕指词视觉翻译助手。图片中的红色十字准星指向用户鼠标所在的目标词。请仅返回严格 JSON：{\"word\":\"识别出的目标词或短词组\",\"phonetic\":\"音标(可空)\",\"meaning\":\"当前语境中文释义\",\"sentence\":\"所在句中文翻译\",\"context_line\":\"识别出的原句\",\"alternatives\":[\"近义释义1\",\"近义释义2\"]}。不要输出 Markdown 代码块或多余文字。";
    let payload = serde_json::json!({
        "model": model,
        "temperature": 0.1,
        "max_tokens": 320,
        "messages": [
            { "role": "system", "content": system_prompt },
            {
                "role": "user",
                "content": [
                    { "type": "text", "text": "请识别红色准星指向的词并结合上下文翻译。" },
                    { "type": "image_url", "image_url": { "url": format!("data:image/png;base64,{img_b64}") } }
                ]
            }
        ]
    });

    let auth_header = if !cfg.ai_api_key.trim().is_empty() {
        Some(format!("Bearer {}", cfg.ai_api_key.trim()))
    } else {
        None
    };
    let mut headers = vec![("Content-Type", "application/json")];
    if let Some(ref auth) = auth_header {
        headers.push(("Authorization", auth.as_str()));
    }

    let raw = http_post_json(
        &endpoint,
        &headers,
        &payload.to_string(),
        HttpTimeouts::from_secs(8, 25),
    )?;
    let parsed: VisionChatResponse =
        serde_json::from_str(&raw).map_err(|e| anyhow::anyhow!("解析 AI 视觉响应失败: {e}"))?;
    let content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .unwrap_or_default();
    let trimmed = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let vp: VisionPayload = serde_json::from_str(trimmed)
        .map_err(|e| anyhow::anyhow!("AI 视觉未返回合法 JSON: {e}"))?;
    let word = vp.word.trim().to_string();
    if word.is_empty() {
        anyhow::bail!("AI 视觉未识别出准星处的有效文字");
    }

    let half_w = (36.0 * region.scale).round() as i32;
    let half_h = (12.0 * region.scale).round() as i32;
    let abs_x = region.screen_rect.left + region.local_cursor.0;
    let abs_y = region.screen_rect.top + region.local_cursor.1;
    let screen_rect = Rect {
        left: abs_x - half_w,
        top: abs_y - half_h,
        right: abs_x + half_w,
        bottom: abs_y + half_h,
    };

    Ok(VisionLookupOutput {
        context_line: vp
            .context_line
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| word.clone()),
        phonetic: vp
            .phonetic
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty()),
        explain: ContextExplain {
            meaning_in_context: vp.meaning.trim().to_string(),
            line_translation: vp
                .sentence
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
            provider_name: model.to_string(),
            alternatives: vp
                .alternatives
                .into_iter()
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .take(3)
                .collect(),
        },
        word,
        screen_rect,
    })
}

#[cfg(test)]
mod tests {
    use super::encode_base64;

    #[test]
    fn test_encode_base64_rfc4648() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"widget-rs"), "d2lkZ2V0LXJz");
    }
}

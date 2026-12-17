use crate::config::ScreenTranslateConfig;
use crate::types::ContextExplain;
use serde::Deserialize;
use widget_core::http::HttpTimeouts;
use widget_core::http_post::http_post_json;

#[derive(Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatMessage,
}

#[derive(Deserialize)]
struct ChatMessage {
    content: String,
}

#[derive(Deserialize)]
struct StructuredExplain {
    #[serde(default)]
    meaning: String,
    #[serde(default)]
    sentence: Option<String>,
}

/// 通过 OpenAI 兼容 `/chat/completions` 接口请求语境释义
pub fn request_context_explain(
    cfg: &ScreenTranslateConfig,
    word: &str,
    context_line: &str,
) -> anyhow::Result<ContextExplain> {
    let base = cfg.ai_base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        anyhow::bail!("未配置 AI 接口地址");
    }
    let endpoint = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };

    let system_prompt = "你是屏幕指词翻译助手。请仅返回 JSON 对象：{\"meaning\":\"目标词在当前语境中的简明中文释义\",\"sentence\":\"整句自然中文翻译\"}，不要输出额外解释或 Markdown 代码块。";
    let user_prompt = format!("目标词：{word}\n上下文：{context_line}");

    let payload = serde_json::json!({
        "model": cfg.ai_model.trim(),
        "temperature": 0.2,
        "max_tokens": 256,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_prompt }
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
        HttpTimeouts::from_secs(6, 18),
    )?;
    let parsed: ChatCompletionResponse =
        serde_json::from_str(&raw).map_err(|e| anyhow::anyhow!("解析 AI 响应失败: {e}"))?;
    let content = parsed
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .unwrap_or_default();

    Ok(parse_explain_content(&content, cfg.ai_model.trim()))
}

fn parse_explain_content(content: &str, provider: &str) -> ContextExplain {
    let trimmed = content
        .trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    if let Ok(s) = serde_json::from_str::<StructuredExplain>(trimmed) {
        if !s.meaning.trim().is_empty() {
            return ContextExplain {
                meaning_in_context: s.meaning.trim().to_string(),
                line_translation: s
                    .sentence
                    .map(|v| v.trim().to_string())
                    .filter(|v| !v.is_empty()),
                provider_name: provider.to_string(),
            };
        }
    }

    ContextExplain {
        meaning_in_context: trimmed.to_string(),
        line_translation: None,
        provider_name: provider.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::parse_explain_content;

    #[test]
    fn test_parse_explain_json_and_fence() {
        let raw = "```json\n{\"meaning\":\"短暂的\",\"sentence\":\"一个短暂的想法。\"}\n```";
        let out = parse_explain_content(raw, "gpt-4o-mini");
        assert_eq!(out.meaning_in_context, "短暂的");
        assert_eq!(out.line_translation.as_deref(), Some("一个短暂的想法。"));
        assert_eq!(out.provider_name, "gpt-4o-mini");
    }
}

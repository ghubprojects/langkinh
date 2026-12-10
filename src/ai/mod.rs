pub mod dify;
pub mod mock;

use anyhow::{anyhow, Context, Result};
use serde::{Deserialize, Deserializer};
use serde_json::Value;
use std::future::Future;
use std::pin::Pin;

#[derive(Debug, Clone, Deserialize)]
pub struct PolishResponse {
    pub detected_text: String,
    pub natural: String,
    pub concise: String,
    pub polite: String,
    #[serde(deserialize_with = "deserialize_bullets")]
    pub explanation_vi: Vec<String>,
}

#[derive(Debug, Clone)]
pub enum AiRequest {
    Text(String),
    Image { png_bytes: Vec<u8> },
}

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;
pub type StageCallback = Box<dyn Fn(&str) + Send + Sync>;

pub trait AiClient: Send + Sync {
    fn polish<'a>(
        &'a self,
        req: AiRequest,
        on_stage: StageCallback,
    ) -> BoxFuture<'a, Result<PolishResponse>>;
    fn test_connection<'a>(&'a self) -> BoxFuture<'a, Result<String>>;
}

fn deserialize_bullets<'de, D>(deserializer: D) -> std::result::Result<Vec<String>, D::Error>
where
    D: Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum StringOrVec {
        List(Vec<String>),
        Single(String),
    }

    match StringOrVec::deserialize(deserializer)? {
        StringOrVec::List(items) => Ok(items
            .into_iter()
            .map(|s| {
                s.trim()
                    .trim_start_matches(['•', '-', '*'])
                    .trim()
                    .to_string()
            })
            .filter(|s| !s.is_empty())
            .collect()),
        StringOrVec::Single(s) => Ok(s
            .lines()
            .map(|line| {
                line.trim()
                    .trim_start_matches(['•', '-', '*'])
                    .trim()
                    .to_string()
            })
            .filter(|line| !line.is_empty())
            .collect()),
    }
}

pub fn parse_polish_response(raw: &Value) -> Result<PolishResponse> {
    // 1. Thử parse trực tiếp nếu raw đã là object chứa đủ 5 trường
    if has_polish_keys(raw) {
        return serde_json::from_value(raw.clone()).context("Lỗi parse JSON kết quả AI");
    }

    // 2. Bóc lớp vỏ Dify Workflow: { "data": { "outputs": ... } }
    let target = raw
        .get("data")
        .and_then(|d| d.get("outputs"))
        .or_else(|| raw.get("outputs"))
        .unwrap_or(raw);

    if has_polish_keys(target) {
        return serde_json::from_value(target.clone()).context("Lỗi parse outputs từ Dify");
    }

    // 3. Nếu Dify output bọc kết quả trong 1 key con (VD: "result", "text", "output", hoặc 1 key bất kỳ)
    if let Some(obj) = target.as_object() {
        for preferred in [
            "result",
            "result_image",
            "result_text",
            "output",
            "text",
            "json",
            "structured_output",
        ] {
            if let Some(val) = obj.get(preferred) {
                if let Ok(parsed) = parse_inner_value(val) {
                    return Ok(parsed);
                }
            }
        }
        if obj.len() == 1 {
            if let Some((_, only_val)) = obj.iter().next() {
                if let Ok(parsed) = parse_inner_value(only_val) {
                    return Ok(parsed);
                }
            }
        }
    }

    if let Some(s) = target.as_str() {
        return parse_json_str(s);
    }

    Err(anyhow!(
        "Dữ liệu Dify trả về không đúng định dạng 5 trường JSON chuẩn"
    ))
}

fn has_polish_keys(v: &Value) -> bool {
    v.get("natural").is_some() && v.get("concise").is_some() && v.get("polite").is_some()
}

fn parse_inner_value(val: &Value) -> Result<PolishResponse> {
    if has_polish_keys(val) {
        return serde_json::from_value(val.clone()).context("Lỗi parse object lồng nhau");
    }
    if let Some(s) = val.as_str() {
        return parse_json_str(s);
    }
    Err(anyhow!("Giá trị con không phải kết quả hợp lệ"))
}

fn parse_json_str(s: &str) -> Result<PolishResponse> {
    let cleaned = strip_markdown_fence(s.trim());
    let val: Value =
        serde_json::from_str(cleaned).context("Chuỗi trả về từ LLM không phải JSON hợp lệ")?;
    serde_json::from_value(val).context("JSON không khớp cấu trúc PolishResponse")
}

fn strip_markdown_fence(s: &str) -> &str {
    let mut text = s.trim();
    if let Some(rest) = text.strip_prefix("```json") {
        text = rest.trim();
    } else if let Some(rest) = text.strip_prefix("```") {
        text = rest.trim();
    }
    if let Some(rest) = text.strip_suffix("```") {
        text = rest.trim();
    }
    text
}

pub fn truncate_snippet(s: &str, max_chars: usize) -> String {
    let single_line = s.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut chars = single_line.chars();
    let head: String = chars.by_ref().take(max_chars).collect();
    if chars.next().is_some() {
        format!("{}...", head)
    } else {
        head
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_dify_outputs_top_level() {
        let raw = json!({
            "data": {
                "status": "succeeded",
                "outputs": {
                    "detected_text": "I very like this feature.",
                    "natural": "I really like this feature.",
                    "concise": "Love this feature.",
                    "polite": "I truly appreciate this feature.",
                    "explanation_vi": [
                        "Không dùng 'very' đứng trước động từ thường 'like', thay bằng 'really'."
                    ]
                }
            }
        });
        let parsed = parse_polish_response(&raw).unwrap();
        assert_eq!(parsed.natural, "I really like this feature.");
        assert_eq!(parsed.explanation_vi.len(), 1);
    }

    #[test]
    fn parse_nested_markdown_json_and_string_bullets() {
        let raw = json!({
            "data": {
                "outputs": {
                    "result": "```json\n{\n  \"detected_text\": \"Please give me feedback soon.\",\n  \"natural\": \"Let me know what you think when you get a chance.\",\n  \"concise\": \"Feedback soon, please.\",\n  \"polite\": \"I would appreciate your feedback at your earliest convenience.\",\n  \"explanation_vi\": \"• 'Give me feedback soon' hơi thẳng.\\n• Thay bằng 'at your earliest convenience' sẽ lịch sự hơn.\"\n}\n```"
                }
            }
        });
        let parsed = parse_polish_response(&raw).unwrap();
        assert_eq!(parsed.explanation_vi.len(), 2);
        assert!(parsed.explanation_vi[0].contains("hơi thẳng"));
    }

    #[test]
    fn parse_result_image_and_result_text_outputs() {
        for key in ["result_image", "result_text"] {
            let raw = json!({
                "data": {
                    "outputs": {
                        (key): {
                            "detected_text": "Original",
                            "natural": "Nat",
                            "concise": "Con",
                            "polite": "Pol",
                            "explanation_vi": ["Lý do 1"]
                        }
                    }
                }
            });
            let parsed = parse_polish_response(&raw).unwrap();
            assert_eq!(parsed.natural, "Nat");
            assert_eq!(parsed.explanation_vi, vec!["Lý do 1"]);
        }
    }

    #[test]
    fn truncate_snippet_collapses_whitespace_and_caps_length() {
        let short = truncate_snippet("  hello   world  ", 20);
        assert_eq!(short, "hello world");
        let long = truncate_snippet(&"a".repeat(250), 180);
        assert_eq!(long.len(), 183);
        assert!(long.ends_with("..."));
    }
}

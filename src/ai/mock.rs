use crate::ai::{AiClient, AiRequest, BoxFuture, PolishResponse, StageCallback};
use anyhow::Result;
use std::time::Duration;

pub struct MockAiClient;

impl AiClient for MockAiClient {
    fn polish<'a>(
        &'a self,
        req: AiRequest,
        on_stage: StageCallback,
    ) -> BoxFuture<'a, Result<PolishResponse>> {
        Box::pin(async move {
            match req {
                AiRequest::Text(input) => {
                    on_stage("Đang phân tích văn bản (Mock)...");
                    tokio::time::sleep(Duration::from_millis(350)).await;
                    let trimmed = input.trim();
                    let detected = if trimmed.is_empty() {
                        "I very agree with your idea about this task.".to_string()
                    } else {
                        trimmed.to_string()
                    };
                    Ok(PolishResponse {
                        detected_text: detected.clone(),
                        natural: format!("Sounds great — I'm completely on board with your idea. (Mock: {})", shorten(&detected)),
                        concise: "I fully agree with your idea.".to_string(),
                        polite: "I completely agree with your proposal and appreciate the thoughtful direction.".to_string(),
                        explanation_vi: vec![
                            "Chế độ Mock đang bật để bạn thử giao diện không tốn token Dify.".to_string(),
                            "Tránh dịch sát kiểu Vinglish (VD: 'very agree' → 'strongly agree' hoặc 'completely agree').".to_string(),
                            "Vào Cài đặt → tắt 'Chế độ Mock' và dán Dify API Key để dùng AI thật.".to_string(),
                        ],
                    })
                }
                AiRequest::Image { png_bytes } => {
                    on_stage("Đang tải ảnh lên (Mock)...");
                    tokio::time::sleep(Duration::from_millis(250)).await;
                    on_stage("Đang trích xuất & phân tích (Mock)...");
                    tokio::time::sleep(Duration::from_millis(450)).await;
                    let kb = (png_bytes.len() as f32 / 1024.0).max(1.0);
                    Ok(PolishResponse {
                        detected_text: format!("Can you check this bug for me ASAP? ({:.0} KB PNG)", kb),
                        natural: "Hey, could you take a quick look at this bug when you have a moment?".to_string(),
                        concise: "Could you check this bug when free?".to_string(),
                        polite: "Would you mind looking into this issue at your earliest convenience? Thank you!".to_string(),
                        explanation_vi: vec![
                            "Ảnh chụp vùng màn hình đã được cắt thành công trong RAM dưới dạng PNG.".to_string(),
                            "Dùng 'take a quick look' thay cho 'check' nghe tự nhiên và thân thiện hơn trong chat công việc.".to_string(),
                            "Hạn chế viết 'ASAP' nếu không quá khẩn cấp để tránh cảm giác thúc ép.".to_string(),
                        ],
                    })
                }
            }
        })
    }

    fn test_connection<'a>(&'a self) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            tokio::time::sleep(Duration::from_millis(200)).await;
            Ok("Mock Mode đang hoạt động (không gọi mạng thật).".to_string())
        })
    }
}

fn shorten(s: &str) -> String {
    let mut chars = s.chars();
    let head: String = chars.by_ref().take(36).collect();
    if chars.next().is_some() {
        format!("{}...", head)
    } else {
        head
    }
}

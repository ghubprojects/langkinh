use crate::ai::{
    parse_polish_response, truncate_snippet, AiClient, AiRequest, BoxFuture, PolishResponse,
    StageCallback,
};
use anyhow::{anyhow, bail, Context, Result};
use reqwest::multipart::{Form, Part};
use serde_json::{json, Value};
use std::time::Duration;

pub struct DifyClient {
    base_url: String,
    api_key: String,
    http: reqwest::Client,
}

pub fn build_http_client() -> Result<reqwest::Client> {
    reqwest::Client::builder()
        .timeout(Duration::from_secs(45))
        .build()
        .context("Không khởi tạo được HTTP client")
}

impl DifyClient {
    pub fn with_client(
        http: reqwest::Client,
        base_url: impl Into<String>,
        api_key: impl Into<String>,
    ) -> Self {
        Self {
            base_url: base_url.into().trim().trim_end_matches('/').to_string(),
            api_key: api_key.into().trim().to_string(),
            http,
        }
    }

    fn ensure_configured(&self) -> Result<()> {
        if self.base_url.is_empty() {
            bail!("Chưa cấu hình Dify Base URL");
        }
        if self.api_key.is_empty() {
            bail!("Chưa nhập Dify API Key. Vui lòng mở Cài đặt để điền hoặc bật Chế độ Mock.");
        }
        Ok(())
    }

    async fn upload_image(&self, png_bytes: Vec<u8>) -> Result<String> {
        let part = Part::bytes(png_bytes)
            .file_name("snip.png")
            .mime_str("image/png")
            .context("Lỗi tạo multipart PNG")?;

        let form = Form::new()
            .part("file", part)
            .text("user", "langkinh-local");

        let url = format!("{}/files/upload", self.base_url);
        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_key)
            .multipart(form)
            .send()
            .await
            .context("Không thể tải ảnh lên Dify")?;

        let status = resp.status();
        let raw_text = resp
            .text()
            .await
            .context("Không đọc được phản hồi upload ảnh từ Dify")?;

        let parsed: Option<Value> = serde_json::from_str(&raw_text).ok();
        if !status.is_success() {
            let msg = parsed
                .as_ref()
                .and_then(|v| v.get("message"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| truncate_snippet(&raw_text, 180));
            bail!("Dify upload lỗi ({}): {}", status.as_u16(), msg);
        }

        let body = parsed.ok_or_else(|| {
            anyhow!(
                "Phản hồi upload ảnh từ Dify không phải JSON: {}",
                truncate_snippet(&raw_text, 180)
            )
        })?;

        body.get("id")
            .and_then(|v| v.as_str())
            .map(ToString::to_string)
            .ok_or_else(|| anyhow!("Dify upload không trả về file id"))
    }

    async fn run_workflow(&self, inputs: Value) -> Result<PolishResponse> {
        let url = format!("{}/workflows/run", self.base_url);
        let payload = json!({
            "inputs": inputs,
            "response_mode": "blocking",
            "user": "langkinh-local"
        });

        let resp = self
            .http
            .post(&url)
            .bearer_auth(&self.api_key)
            .json(&payload)
            .send()
            .await
            .context("Không thể kết nối tới Dify Workflow")?;

        let status = resp.status();
        let raw_text = resp
            .text()
            .await
            .context("Không đọc được phản hồi từ Dify Workflow")?;

        let parsed: Option<Value> = serde_json::from_str(&raw_text).ok();
        if !status.is_success() {
            let msg = parsed
                .as_ref()
                .and_then(|v| v.get("message"))
                .and_then(|v| v.as_str())
                .map(ToString::to_string)
                .unwrap_or_else(|| truncate_snippet(&raw_text, 180));
            bail!("Dify API lỗi ({}): {}", status.as_u16(), msg);
        }

        let body = parsed.ok_or_else(|| {
            anyhow!(
                "Phản hồi từ Dify Workflow không phải JSON: {}",
                truncate_snippet(&raw_text, 180)
            )
        })?;

        if let Some(wf_status) = body.pointer("/data/status").and_then(|v| v.as_str()) {
            if wf_status == "failed" {
                let err = body
                    .pointer("/data/error")
                    .and_then(|v| v.as_str())
                    .unwrap_or("Workflow thực thi thất bại");
                bail!("Dify Workflow lỗi: {}", truncate_snippet(err, 180));
            }
        }

        parse_polish_response(&body)
    }
}

impl AiClient for DifyClient {
    fn polish<'a>(
        &'a self,
        req: AiRequest,
        on_stage: StageCallback,
    ) -> BoxFuture<'a, Result<PolishResponse>> {
        Box::pin(async move {
            self.ensure_configured()?;
            match req {
                AiRequest::Text(text) => {
                    on_stage("Đang phân tích văn bản...");
                    let inputs = json!({
                        "input_type": "text",
                        "raw_text": text
                    });
                    self.run_workflow(inputs).await
                }
                AiRequest::Image { png_bytes } => {
                    on_stage("Đang tải ảnh lên Dify...");
                    let file_id = self.upload_image(png_bytes).await?;
                    on_stage("Đang trích xuất & phân tích...");
                    let inputs = json!({
                        "input_type": "image",
                        "screenshot": {
                            "transfer_method": "local_file",
                            "upload_file_id": file_id,
                            "type": "image"
                        }
                    });
                    self.run_workflow(inputs).await
                }
            }
        })
    }

    fn test_connection<'a>(&'a self) -> BoxFuture<'a, Result<String>> {
        Box::pin(async move {
            self.ensure_configured()?;
            let url = format!("{}/parameters", self.base_url);
            let resp = self
                .http
                .get(&url)
                .bearer_auth(&self.api_key)
                .send()
                .await
                .context("Không kết nối được tới máy chủ Dify")?;

            let status = resp.status();
            if status.is_success() {
                Ok("Kết nối Dify thành công!".to_string())
            } else {
                let raw_text = resp.text().await.unwrap_or_default();
                let parsed: Option<Value> = serde_json::from_str(&raw_text).ok();
                let msg = parsed
                    .as_ref()
                    .and_then(|v| v.get("message"))
                    .and_then(|v| v.as_str())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| truncate_snippet(&raw_text, 180));
                bail!("Kết nối thất bại ({}): {}", status.as_u16(), msg)
            }
        })
    }
}

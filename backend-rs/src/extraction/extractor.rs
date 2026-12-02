use std::time::Instant;

use schemars::schema_for;
use serde_json::{json, Value};

use crate::{
    config::AppConfig,
    error::AppError,
    extraction::{
        prompts::{build_system_prompt, build_user_prompt, PromptVersion},
        schema::PurchaseOrderExtraction,
        validator::validate_business_rules,
    },
};

pub struct ExtractionOutput {
    pub data: PurchaseOrderExtraction,
    pub warnings: Vec<String>,
    pub elapsed_ms: i32,
    pub model: String,
}

pub struct POExtractor<'a> {
    client: &'a reqwest::Client,
    config: &'a AppConfig,
}

impl<'a> POExtractor<'a> {
    pub fn new(client: &'a reqwest::Client, config: &'a AppConfig) -> Self {
        Self { client, config }
    }

    pub async fn extract(
        &self,
        raw_ocr_text: &str,
        prompt_version: PromptVersion,
    ) -> Result<ExtractionOutput, AppError> {
        if self.config.llm_api_key.trim().is_empty() {
            return Err(AppError::Internal(
                "LLM_API_KEY belum dikonfigurasi".to_string(),
            ));
        }

        let start = Instant::now();
        let schema_value = strict_po_json_schema();
        let system_prompt = build_system_prompt(prompt_version);
        let user_prompt = build_user_prompt(raw_ocr_text);

        let mut messages = vec![
            json!({ "role": "system", "content": system_prompt }),
            json!({ "role": "user", "content": user_prompt }),
        ];

        let max_attempts = 3; // 1 percobaan awal + maksimal 2x retry
        let mut last_error = String::new();

        for attempt in 1..=max_attempts {
            let content = self
                .call_chat_completions(&messages, &schema_value)
                .await?;

            match serde_json::from_str::<PurchaseOrderExtraction>(&content) {
                Ok(data) => {
                    let warnings = validate_business_rules(&data);
                    return Ok(ExtractionOutput {
                        data,
                        warnings,
                        elapsed_ms: start.elapsed().as_millis() as i32,
                        model: self.config.llm_model.clone(),
                    });
                }
                Err(parse_err) => {
                    last_error = format!("Percobaan {attempt} gagal validasi JSON: {parse_err}");
                    tracing::warn!("{last_error}");
                    if attempt < max_attempts {
                        messages.push(json!({ "role": "assistant", "content": content }));
                        messages.push(json!({
                            "role": "user",
                            "content": format!(
                                "Output JSON sebelumnya tidak valid ({parse_err}). Perbaiki dan kembalikan hanya JSON valid sesuai skema."
                            )
                        }));
                    }
                }
            }
        }

        Err(AppError::Internal(format!(
            "Ekstraksi LLM gagal setelah {max_attempts} percobaan: {last_error}"
        )))
    }

    async fn call_chat_completions(
        &self,
        messages: &[Value],
        schema_value: &Value,
    ) -> Result<String, AppError> {
        let base = self.config.llm_base_url.trim_end_matches('/');
        let url = format!("{base}/chat/completions");

        let body = json!({
            "model": self.config.llm_model,
            "messages": messages,
            "temperature": 0.0,
            "reasoning": { "effort": "low" },
            "response_format": {
                "type": "json_schema",
                "json_schema": {
                    "name": "purchase_order_extraction",
                    "strict": true,
                    "schema": schema_value
                }
            }
        });

        let resp = self
            .client
            .post(&url)
            .bearer_auth(&self.config.llm_api_key)
            .json(&body)
            .send()
            .await
            .map_err(|e| AppError::Internal(format!("Gagal menghubungi LLM API: {e}")))?;

        if !resp.status().is_success() {
            let status = resp.status();
            let err_text = resp.text().await.unwrap_or_default();
            return Err(AppError::Internal(format!(
                "LLM API mengembalikan error {status}: {err_text}"
            )));
        }

        let payload: Value = resp
            .json()
            .await
            .map_err(|e| AppError::Internal(format!("Gagal membaca respons JSON LLM: {e}")))?;

        let content = payload["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| {
                AppError::Internal("Respons LLM tidak memiliki choices[0].message.content".to_string())
            })?;

        Ok(content.to_string())
    }
}

fn strict_po_json_schema() -> Value {
    let root = schema_for!(PurchaseOrderExtraction);
    serde_json::to_value(&root).unwrap_or_else(|_| json!({ "type": "object" }))
}

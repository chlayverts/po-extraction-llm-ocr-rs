use axum::{
    extract::{Multipart, State},
    Json,
};
use serde::Serialize;

use crate::{
    auth::AuthUser,
    error::AppError,
    ocr::{recognize_document, OcrOptions},
    AppState,
};

#[derive(Debug, Serialize)]
pub struct OcrResponse {
    pub text: String,
    pub source_type: String,
    pub engine: String,
    pub pages: usize,
    pub elapsed_ms: i32,
}

pub async fn run_ocr_endpoint(
    State(state): State<AppState>,
    _auth: AuthUser,
    mut multipart: Multipart,
) -> Result<Json<OcrResponse>, AppError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_ext = String::from("png");
    let mut preprocess = true;

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart tidak valid: {e}")))?
    {
        let name = field.name().unwrap_or_default().to_string();
        if name == "file" {
            if let Some(filename) = field.file_name() {
                if let Some(ext) = std::path::Path::new(filename).extension().and_then(|s| s.to_str()) {
                    file_ext = ext.to_ascii_lowercase();
                }
            }
            let data = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca file: {e}")))?;
            file_bytes = Some(data.to_vec());
        } else if name == "preprocess" {
            let val = field.text().await.unwrap_or_default();
            preprocess = val != "false" && val != "0";
        }
    }

    let bytes = file_bytes.ok_or_else(|| AppError::BadRequest("Field 'file' wajib diisi".to_string()))?;

    let _permit = state
        .ocr_semaphore
        .acquire()
        .await
        .map_err(|e| AppError::Internal(format!("OCR semaphore error: {e}")))?;

    let opts = OcrOptions {
        preprocess,
        ..Default::default()
    };

    let result = recognize_document(&bytes, &file_ext, &opts).await?;

    Ok(Json(OcrResponse {
        text: result.text,
        source_type: result.source_type,
        engine: result.engine,
        pages: result.pages,
        elapsed_ms: result.elapsed_ms,
    }))
}

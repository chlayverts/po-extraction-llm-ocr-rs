use std::path::PathBuf;

use image::GrayImage;
use tokio::process::Command;
use uuid::Uuid;

use crate::error::AppError;

/// Jalankan Tesseract OCR (`-l ind+eng --oem 3 --psm 6`) pada gambar grayscale.
pub async fn run_tesseract(gray: &GrayImage, lang: &str) -> Result<String, AppError> {
    let tmp_path: PathBuf = std::env::temp_dir().join(format!("ocr_{}.png", Uuid::new_v4()));

    // Simpan ke PNG sementara di blocking pool agar tidak memblokir runtime Tokio
    let gray_clone = gray.clone();
    let save_path = tmp_path.clone();
    tokio::task::spawn_blocking(move || gray_clone.save(&save_path))
        .await
        .map_err(|e| AppError::Internal(format!("Task simpan gambar OCR gagal: {e}")))?
        .map_err(|e| AppError::Internal(format!("Gagal menulis file sementara OCR: {e}")))?;

    let output = Command::new("tesseract")
        .arg(&tmp_path)
        .arg("stdout")
        .arg("-l")
        .arg(lang)
        .arg("--oem")
        .arg("3")
        .arg("--psm")
        .arg("6")
        .output()
        .await;

    let _ = tokio::fs::remove_file(&tmp_path).await;

    let output = output.map_err(|e| {
        AppError::Internal(format!("Gagal menjalankan binary tesseract: {e}"))
    })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        return Err(AppError::Internal(format!(
            "Tesseract gagal (status {}): {}",
            output.status, stderr
        )));
    }

    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

use std::time::Instant;

use image::DynamicImage;
use pdfium_render::prelude::*;

use crate::error::AppError;
use crate::ocr::{
    preprocessing::{preprocess_image, PreprocessOptions},
    tesseract::run_tesseract,
};

#[derive(Debug, Clone)]
pub struct OcrOptions {
    pub preprocess: bool,
    pub lang: String,
}

impl Default for OcrOptions {
    fn default() -> Self {
        Self {
            preprocess: true,
            lang: "ind+eng".to_string(),
        }
    }
}

#[derive(Debug, Clone)]
pub struct OcrResult {
    pub text: String,
    pub source_type: String,
    pub engine: String,
    pub pages: usize,
    pub elapsed_ms: i32,
}

/// Ekstraksi teks dari PDF (digital terlebih dahulu, fallback render 2x + Tesseract)
/// atau file gambar (PNG/JPG/JPEG).
pub async fn recognize_document(
    bytes: &[u8],
    extension: &str,
    opts: &OcrOptions,
) -> Result<OcrResult, AppError> {
    let start = Instant::now();
    let ext = extension.trim_start_matches('.').to_ascii_lowercase();

    if ext == "pdf" {
        let pdf_bytes = bytes.to_vec();
        let (digital_text, rendered_pages) = tokio::task::spawn_blocking(move || {
            extract_or_render_pdf(&pdf_bytes)
        })
        .await
        .map_err(|e| AppError::Internal(format!("PDF worker panic: {e}")))??;

        if let Some((text, page_count)) = digital_text {
            return Ok(OcrResult {
                text,
                source_type: "digital_pdf".to_string(),
                engine: "pdfium".to_string(),
                pages: page_count,
                elapsed_ms: start.elapsed().as_millis() as i32,
            });
        }

        let page_count = rendered_pages.len();
        let mut page_texts = Vec::with_capacity(page_count);
        for img in rendered_pages {
            let text = ocr_dynamic_image(&img, opts).await?;
            if !text.is_empty() {
                page_texts.push(text);
            }
        }

        return Ok(OcrResult {
            text: page_texts.join("\n\n"),
            source_type: "scanned_pdf".to_string(),
            engine: "tesseract".to_string(),
            pages: page_count,
            elapsed_ms: start.elapsed().as_millis() as i32,
        });
    }

    let img_bytes = bytes.to_vec();
    let img = tokio::task::spawn_blocking(move || image::load_from_memory(&img_bytes))
        .await
        .map_err(|e| AppError::Internal(format!("Image decode task gagal: {e}")))?
        .map_err(|e| AppError::BadRequest(format!("File gambar tidak valid: {e}")))?;

    let text = ocr_dynamic_image(&img, opts).await?;

    Ok(OcrResult {
        text,
        source_type: "image".to_string(),
        engine: "tesseract".to_string(),
        pages: 1,
        elapsed_ms: start.elapsed().as_millis() as i32,
    })
}

async fn ocr_dynamic_image(img: &DynamicImage, opts: &OcrOptions) -> Result<String, AppError> {
    let gray = if opts.preprocess {
        let img_clone = img.clone();
        tokio::task::spawn_blocking(move || {
            preprocess_image(&img_clone, &PreprocessOptions::default())
        })
        .await
        .map_err(|e| AppError::Internal(format!("Preprocessing task gagal: {e}")))?
    } else {
        img.to_luma8()
    };

    run_tesseract(&gray, &opts.lang).await
}

type PdfExtractOutput = (Option<(String, usize)>, Vec<DynamicImage>);

fn extract_or_render_pdf(pdf_bytes: &[u8]) -> Result<PdfExtractOutput, AppError> {
    let bindings = Pdfium::bind_to_system_library()
        .or_else(|_| Pdfium::bind_to_library(Pdfium::pdfium_platform_library_name_at_path("./")))
        .map_err(|e| AppError::Internal(format!("Gagal memuat library PDFium: {e}")))?;

    let pdfium = Pdfium::new(bindings);
    let doc = pdfium
        .load_pdf_from_byte_slice(pdf_bytes, None)
        .map_err(|e| AppError::BadRequest(format!("File PDF tidak valid: {e}")))?;

    let page_count = doc.pages().len() as usize;
    let mut digital_pages = Vec::with_capacity(page_count);

    for page in doc.pages().iter() {
        if let Ok(text_page) = page.text() {
            let txt = text_page.all();
            if !txt.trim().is_empty() {
                digital_pages.push(txt.trim().to_string());
            }
        }
    }

    let combined = digital_pages.join("\n\n");
    if !combined.trim().is_empty() {
        return Ok((Some((combined, page_count)), Vec::new()));
    }

    // Fallback: PDF hasil scan -> render tiap halaman dengan skala 2.0x
    let render_config = PdfRenderConfig::new().scale_page_by_factor(2.0);
    let mut images = Vec::with_capacity(page_count);
    for page in doc.pages().iter() {
        let bitmap = page
            .render_with_config(&render_config)
            .map_err(|e| AppError::Internal(format!("Gagal merender halaman PDF: {e}")))?;
        let image = bitmap
            .as_image()
            .map_err(|e| AppError::Internal(format!("Gagal konversi bitmap PDF ke image: {e}")))?;
        images.push(image);
    }

    Ok((None, images))
}

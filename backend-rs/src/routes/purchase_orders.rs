use std::path::PathBuf;

use axum::{
    extract::{Multipart, Path, Query, State},
    http::{header, StatusCode},
    response::IntoResponse,
    Json,
};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    auth::{require_roles, AuthUser},
    error::AppError,
    extraction::{
        schema::{ExtractedPOItem, ExtractedVendor, PurchaseOrderExtraction},
        validate_business_rules, POExtractor, PromptVersion,
    },
    models::{ExtractionLog, POItem, PurchaseOrder, PurchaseOrderDetail, Vendor},
    ocr::{recognize_document, OcrOptions},
    AppState,
};

const MAX_UPLOAD_BYTES: usize = 15 * 1024 * 1024;
const ALLOWED_EXTENSIONS: [&str; 4] = ["pdf", "png", "jpg", "jpeg"];

#[derive(Debug, Deserialize)]
pub struct ListPOQuery {
    pub status: Option<String>,
    pub vendor: Option<String>,
    pub tanggal_mulai: Option<NaiveDate>,
    pub tanggal_akhir: Option<NaiveDate>,
    pub limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct PatchPOItemInput {
    pub nama_barang: String,
    pub qty: Decimal,
    pub satuan: Option<String>,
    pub harga_satuan: Decimal,
    pub subtotal: Decimal,
}

#[derive(Debug, Deserialize)]
pub struct PatchPORequest {
    pub no_po: Option<String>,
    pub tanggal_po: Option<NaiveDate>,
    pub subtotal: Option<Decimal>,
    pub ppn: Option<Decimal>,
    pub total: Option<Decimal>,
    pub termin_pembayaran: Option<String>,
    pub tanggal_pengiriman: Option<NaiveDate>,
    pub items: Option<Vec<PatchPOItemInput>>,
}

pub async fn list_purchase_orders(
    State(state): State<AppState>,
    _auth: AuthUser,
    Query(q): Query<ListPOQuery>,
) -> Result<Json<Vec<PurchaseOrder>>, AppError> {
    let limit = q.limit.unwrap_or(50).clamp(1, 500);
    let vendor_pattern = q.vendor.as_deref().map(|v| format!("%{}%", v.trim()));

    let rows = sqlx::query_as::<_, PurchaseOrder>(
        r#"
        SELECT po.id, po.no_po, po.tanggal_po, po.vendor_id, po.subtotal, po.ppn, po.total,
               po.termin_pembayaran, po.tanggal_pengiriman, po.status, po.file_path,
               po.raw_ocr_text, po.extraction_json, po.created_at
        FROM purchase_orders po
        LEFT JOIN vendors v ON v.id = po.vendor_id
        WHERE ($1::text IS NULL OR po.status = $1)
          AND ($2::text IS NULL OR v.nama ILIKE $2)
          AND ($3::date IS NULL OR po.tanggal_po >= $3)
          AND ($4::date IS NULL OR po.tanggal_po <= $4)
        ORDER BY po.created_at DESC
        LIMIT $5
        "#,
    )
    .bind(q.status)
    .bind(vendor_pattern)
    .bind(q.tanggal_mulai)
    .bind(q.tanggal_akhir)
    .bind(limit)
    .fetch_all(&state.db)
    .await?;

    Ok(Json(rows))
}

pub async fn export_csv(
    State(state): State<AppState>,
    _auth: AuthUser,
) -> Result<impl IntoResponse, AppError> {
    #[derive(sqlx::FromRow)]
    struct ExportRow {
        id: Uuid,
        no_po: String,
        tanggal_po: Option<NaiveDate>,
        vendor_nama: Option<String>,
        subtotal: Option<Decimal>,
        ppn: Option<Decimal>,
        total: Option<Decimal>,
        status: String,
    }

    let rows = sqlx::query_as::<_, ExportRow>(
        r#"
        SELECT po.id, po.no_po, po.tanggal_po, v.nama AS vendor_nama,
               po.subtotal, po.ppn, po.total, po.status
        FROM purchase_orders po
        LEFT JOIN vendors v ON v.id = po.vendor_id
        ORDER BY po.created_at DESC
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    let mut wtr = csv::Writer::from_writer(vec![]);
    wtr.write_record([
        "id",
        "no_po",
        "tanggal_po",
        "vendor_nama",
        "subtotal",
        "ppn",
        "total",
        "status",
    ])
    .map_err(|e| AppError::Internal(format!("CSV header error: {e}")))?;

    for row in rows {
        wtr.write_record([
            row.id.to_string(),
            row.no_po,
            row.tanggal_po.map(|d| d.to_string()).unwrap_or_default(),
            row.vendor_nama.unwrap_or_default(),
            row.subtotal.map(|d| d.to_string()).unwrap_or_default(),
            row.ppn.map(|d| d.to_string()).unwrap_or_default(),
            row.total.map(|d| d.to_string()).unwrap_or_default(),
            row.status,
        ])
        .map_err(|e| AppError::Internal(format!("CSV write error: {e}")))?;
    }

    let data = wtr
        .into_inner()
        .map_err(|e| AppError::Internal(format!("CSV flush error: {e}")))?;

    Ok((
        [
            (header::CONTENT_TYPE, "text/csv; charset=utf-8"),
            (
                header::CONTENT_DISPOSITION,
                "attachment; filename=\"purchase_orders.csv\"",
            ),
        ],
        data,
    ))
}

pub async fn get_purchase_order(
    State(state): State<AppState>,
    _auth: AuthUser,
    Path(po_id): Path<Uuid>,
) -> Result<Json<PurchaseOrderDetail>, AppError> {
    fetch_po_detail(&state, po_id).await.map(Json)
}

pub async fn upload_purchase_order(
    State(state): State<AppState>,
    _auth: AuthUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<PurchaseOrderDetail>), AppError> {
    let mut file_bytes: Option<Vec<u8>> = None;
    let mut file_ext = String::new();

    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Multipart tidak valid: {e}")))?
    {
        if field.name() == Some("file") {
            if let Some(filename) = field.file_name() {
                if let Some(ext) = std::path::Path::new(filename)
                    .extension()
                    .and_then(|s| s.to_str())
                {
                    file_ext = ext.to_ascii_lowercase();
                }
            }
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Gagal membaca file upload: {e}")))?;
            file_bytes = Some(bytes.to_vec());
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Field 'file' wajib disertakan".to_string()))?;

    if !ALLOWED_EXTENSIONS.contains(&file_ext.as_str()) {
        return Err(AppError::BadRequest(
            "Ekstensi file harus .pdf, .png, .jpg, atau .jpeg".to_string(),
        ));
    }

    if bytes.is_empty() || bytes.len() > MAX_UPLOAD_BYTES {
        return Err(AppError::BadRequest(
            "Ukuran file harus antara 1 byte hingga 15 MB".to_string(),
        ));
    }

    // 1. Jalankan OCR (dengan batas konkurensi)
    let ocr_res = {
        let _permit = state
            .ocr_semaphore
            .acquire()
            .await
            .map_err(|e| AppError::Internal(format!("OCR semaphore error: {e}")))?;
        recognize_document(&bytes, &file_ext, &OcrOptions::default()).await?
    };

    if ocr_res.text.trim().is_empty() {
        return Err(AppError::BadRequest(
            "Teks OCR kosong; dokumen tidak terbaca".to_string(),
        ));
    }

    // 2. Jalankan LLM Extraction
    let extractor = POExtractor::new(&state.http_client, &state.config);
    let ext_out = extractor
        .extract(&ocr_res.text, PromptVersion::ZeroShot)
        .await?;

    let no_po = ext_out.data.no_po.trim().to_string();
    let vendor_nama = ext_out.data.vendor.nama.trim().to_string();
    if no_po.is_empty() || vendor_nama.is_empty() {
        return Err(AppError::BadRequest(
            "Hasil ekstraksi tidak lengkap: no_po dan vendor.nama wajib ada".to_string(),
        ));
    }

    // Cek duplikasi no_po
    let exists: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM purchase_orders WHERE no_po = $1)")
        .bind(&no_po)
        .fetch_one(&state.db)
        .await?;
    if exists {
        return Err(AppError::BadRequest(format!(
            "Nomor PO '{no_po}' sudah terdaftar"
        )));
    }

    // Simpan file ke STORAGE_DIR setelah validasi & ekstraksi berhasil
    let stored_filename = format!("{}.{}", Uuid::new_v4(), file_ext);
    let disk_path: PathBuf = PathBuf::from(&state.config.storage_dir).join(&stored_filename);
    tokio::fs::write(&disk_path, &bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Gagal menyimpan file ke storage: {e}")))?;
    let public_file_path = format!("/storage/{stored_filename}");

    let mut extraction_json = serde_json::to_value(&ext_out.data)
        .map_err(|e| AppError::Internal(format!("Gagal serialisasi extraction_json: {e}")))?;
    if let Some(obj) = extraction_json.as_object_mut() {
        obj.insert("_warnings".to_string(), json!(ext_out.warnings));
    }

    // 3. Simpan ke PostgreSQL dalam satu transaksi
    let mut tx = state.db.begin().await?;

    let vendor_id: Uuid = match sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM vendors WHERE LOWER(nama) = LOWER($1) LIMIT 1",
    )
    .bind(&vendor_nama)
    .fetch_optional(&mut *tx)
    .await?
    {
        Some(id) => id,
        None => {
            sqlx::query_scalar::<_, Uuid>(
                r#"
                INSERT INTO vendors (nama, alamat, email, telepon)
                VALUES ($1, $2, $3, $4)
                RETURNING id
                "#,
            )
            .bind(&vendor_nama)
            .bind(&ext_out.data.vendor.alamat)
            .bind(&ext_out.data.vendor.email)
            .bind(&ext_out.data.vendor.telepon)
            .fetch_one(&mut *tx)
            .await?
        }
    };

    let po_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO purchase_orders (
            no_po, tanggal_po, vendor_id, subtotal, ppn, total,
            termin_pembayaran, tanggal_pengiriman, status,
            file_path, raw_ocr_text, extraction_json
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, 'extracted', $9, $10, $11)
        RETURNING id
        "#,
    )
    .bind(&no_po)
    .bind(ext_out.data.tanggal_po)
    .bind(vendor_id)
    .bind(ext_out.data.subtotal)
    .bind(ext_out.data.ppn)
    .bind(ext_out.data.total)
    .bind(&ext_out.data.termin_pembayaran)
    .bind(ext_out.data.tanggal_pengiriman)
    .bind(&public_file_path)
    .bind(&ocr_res.text)
    .bind(&extraction_json)
    .fetch_one(&mut *tx)
    .await?;

    for item in &ext_out.data.items {
        sqlx::query(
            r#"
            INSERT INTO po_items (po_id, nama_barang, qty, satuan, harga_satuan, subtotal)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(po_id)
        .bind(&item.nama_barang)
        .bind(item.qty)
        .bind(&item.satuan)
        .bind(item.harga_satuan)
        .bind(item.subtotal)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query(
        r#"
        INSERT INTO extraction_logs (po_id, waktu_ocr_ms, waktu_llm_ms, model)
        VALUES ($1, $2, $3, $4)
        "#,
    )
    .bind(po_id)
    .bind(ocr_res.elapsed_ms)
    .bind(ext_out.elapsed_ms)
    .bind(&ext_out.model)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    let detail = fetch_po_detail(&state, po_id).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn update_purchase_order(
    State(state): State<AppState>,
    _auth: AuthUser,
    Path(po_id): Path<Uuid>,
    Json(payload): Json<PatchPORequest>,
) -> Result<Json<PurchaseOrderDetail>, AppError> {
    let existing = fetch_po_detail(&state, po_id).await?;

    let mut tx = state.db.begin().await?;

    let no_po = payload.no_po.unwrap_or(existing.po.no_po);
    let tanggal_po = payload.tanggal_po.or(existing.po.tanggal_po);
    let subtotal = payload.subtotal.or(existing.po.subtotal);
    let ppn = payload.ppn.or(existing.po.ppn);
    let total = payload.total.or(existing.po.total);
    let termin_pembayaran = payload.termin_pembayaran.or(existing.po.termin_pembayaran);
    let tanggal_pengiriman = payload.tanggal_pengiriman.or(existing.po.tanggal_pengiriman);

    let items_for_validation: Vec<ExtractedPOItem> = if let Some(new_items) = payload.items {
        sqlx::query("DELETE FROM po_items WHERE po_id = $1")
            .bind(po_id)
            .execute(&mut *tx)
            .await?;

        let mut list = Vec::with_capacity(new_items.len());
        for item in new_items {
            sqlx::query(
                r#"
                INSERT INTO po_items (po_id, nama_barang, qty, satuan, harga_satuan, subtotal)
                VALUES ($1, $2, $3, $4, $5, $6)
                "#,
            )
            .bind(po_id)
            .bind(&item.nama_barang)
            .bind(item.qty)
            .bind(&item.satuan)
            .bind(item.harga_satuan)
            .bind(item.subtotal)
            .execute(&mut *tx)
            .await?;

            list.push(ExtractedPOItem {
                nama_barang: item.nama_barang,
                qty: item.qty,
                satuan: item.satuan,
                harga_satuan: item.harga_satuan,
                subtotal: item.subtotal,
            });
        }
        list
    } else {
        existing
            .items
            .into_iter()
            .map(|i| ExtractedPOItem {
                nama_barang: i.nama_barang,
                qty: i.qty,
                satuan: i.satuan,
                harga_satuan: i.harga_satuan,
                subtotal: i.subtotal,
            })
            .collect()
    };

    let vendor_snapshot = ExtractedVendor {
        nama: existing
            .vendor
            .as_ref()
            .map(|v| v.nama.clone())
            .unwrap_or_default(),
        alamat: existing.vendor.as_ref().and_then(|v| v.alamat.clone()),
        email: existing.vendor.as_ref().and_then(|v| v.email.clone()),
        telepon: existing.vendor.as_ref().and_then(|v| v.telepon.clone()),
    };

    let po_snapshot = PurchaseOrderExtraction {
        no_po: no_po.clone(),
        tanggal_po,
        vendor: vendor_snapshot,
        items: items_for_validation,
        subtotal,
        ppn,
        total,
        termin_pembayaran: termin_pembayaran.clone(),
        tanggal_pengiriman,
    };

    let warnings = validate_business_rules(&po_snapshot);
    let mut updated_json = existing.po.extraction_json.unwrap_or_else(|| json!({}));
    if let Some(obj) = updated_json.as_object_mut() {
        obj.insert("_warnings".to_string(), json!(warnings));
    }

    sqlx::query(
        r#"
        UPDATE purchase_orders
        SET no_po = $2,
            tanggal_po = $3,
            subtotal = $4,
            ppn = $5,
            total = $6,
            termin_pembayaran = $7,
            tanggal_pengiriman = $8,
            status = 'reviewed',
            extraction_json = $9
        WHERE id = $1
        "#,
    )
    .bind(po_id)
    .bind(&no_po)
    .bind(tanggal_po)
    .bind(subtotal)
    .bind(ppn)
    .bind(total)
    .bind(&termin_pembayaran)
    .bind(tanggal_pengiriman)
    .bind(&updated_json)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;

    fetch_po_detail(&state, po_id).await.map(Json)
}

pub async fn approve_purchase_order(
    State(state): State<AppState>,
    _auth: AuthUser,
    Path(po_id): Path<Uuid>,
) -> Result<Json<PurchaseOrderDetail>, AppError> {
    let res = sqlx::query("UPDATE purchase_orders SET status = 'approved' WHERE id = $1")
        .bind(po_id)
        .execute(&state.db)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Purchase Order tidak ditemukan".to_string()));
    }

    fetch_po_detail(&state, po_id).await.map(Json)
}

pub async fn delete_purchase_order(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(po_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    require_roles(&auth_user, &["admin"])?;

    let res = sqlx::query("DELETE FROM purchase_orders WHERE id = $1")
        .bind(po_id)
        .execute(&state.db)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Purchase Order tidak ditemukan".to_string()));
    }

    Ok(StatusCode::NO_CONTENT)
}

async fn fetch_po_detail(state: &AppState, po_id: Uuid) -> Result<PurchaseOrderDetail, AppError> {
    let po = sqlx::query_as::<_, PurchaseOrder>(
        r#"
        SELECT id, no_po, tanggal_po, vendor_id, subtotal, ppn, total,
               termin_pembayaran, tanggal_pengiriman, status, file_path,
               raw_ocr_text, extraction_json, created_at
        FROM purchase_orders
        WHERE id = $1
        "#,
    )
    .bind(po_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Purchase Order tidak ditemukan".to_string()))?;

    let vendor = match po.vendor_id {
        Some(vid) => {
            sqlx::query_as::<_, Vendor>(
                "SELECT id, nama, alamat, email, telepon, created_at FROM vendors WHERE id = $1",
            )
            .bind(vid)
            .fetch_optional(&state.db)
            .await?
        }
        None => None,
    };

    let items = sqlx::query_as::<_, POItem>(
        "SELECT id, po_id, nama_barang, qty, satuan, harga_satuan, subtotal FROM po_items WHERE po_id = $1",
    )
    .bind(po_id)
    .fetch_all(&state.db)
    .await?;

    let logs = sqlx::query_as::<_, ExtractionLog>(
        "SELECT id, po_id, waktu_ocr_ms, waktu_llm_ms, model, error, created_at FROM extraction_logs WHERE po_id = $1 ORDER BY created_at DESC",
    )
    .bind(po_id)
    .fetch_all(&state.db)
    .await?;

    Ok(PurchaseOrderDetail {
        po,
        vendor,
        items,
        logs,
    })
}

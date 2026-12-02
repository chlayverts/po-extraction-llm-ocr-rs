use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct User {
    pub id: Uuid,
    pub nama: String,
    pub email: String,
    #[serde(skip_serializing)]
    pub password_hash: String,
    pub role: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct Vendor {
    pub id: Uuid,
    pub nama: String,
    pub alamat: Option<String>,
    pub email: Option<String>,
    pub telepon: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct PurchaseOrder {
    pub id: Uuid,
    pub no_po: String,
    pub tanggal_po: Option<NaiveDate>,
    pub vendor_id: Option<Uuid>,
    pub subtotal: Option<Decimal>,
    pub ppn: Option<Decimal>,
    pub total: Option<Decimal>,
    pub termin_pembayaran: Option<String>,
    pub tanggal_pengiriman: Option<NaiveDate>,
    pub status: String,
    pub file_path: String,
    pub raw_ocr_text: Option<String>,
    pub extraction_json: Option<Value>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct POItem {
    pub id: Uuid,
    pub po_id: Uuid,
    pub nama_barang: String,
    pub qty: Decimal,
    pub satuan: Option<String>,
    pub harga_satuan: Decimal,
    pub subtotal: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, FromRow)]
pub struct ExtractionLog {
    pub id: Uuid,
    pub po_id: Uuid,
    pub waktu_ocr_ms: Option<i32>,
    pub waktu_llm_ms: Option<i32>,
    pub model: Option<String>,
    pub error: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize)]
pub struct PurchaseOrderDetail {
    #[serde(flatten)]
    pub po: PurchaseOrder,
    pub vendor: Option<Vendor>,
    pub items: Vec<POItem>,
    pub logs: Vec<ExtractionLog>,
}

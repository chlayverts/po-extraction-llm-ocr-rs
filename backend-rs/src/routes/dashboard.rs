use axum::{extract::State, Json};
use rust_decimal::Decimal;
use serde::Serialize;

use crate::{auth::AuthUser, error::AppError, models::PurchaseOrder, AppState};

#[derive(Debug, Serialize)]
pub struct DashboardSummary {
    pub total_po: i64,
    pub total_vendors: i64,
    pub uploaded_count: i64,
    pub extracted_count: i64,
    pub reviewed_count: i64,
    pub approved_count: i64,
    pub total_nominal: Decimal,
    pub recent_purchase_orders: Vec<PurchaseOrder>,
}

pub async fn summary(
    State(state): State<AppState>,
    _auth: AuthUser,
) -> Result<Json<DashboardSummary>, AppError> {
    let total_po: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM purchase_orders")
        .fetch_one(&state.db)
        .await?;

    let total_vendors: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM vendors")
        .fetch_one(&state.db)
        .await?;

    let uploaded_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM purchase_orders WHERE status = 'uploaded'")
            .fetch_one(&state.db)
            .await?;

    let extracted_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM purchase_orders WHERE status = 'extracted'")
            .fetch_one(&state.db)
            .await?;

    let reviewed_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM purchase_orders WHERE status = 'reviewed'")
            .fetch_one(&state.db)
            .await?;

    let approved_count: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM purchase_orders WHERE status = 'approved'")
            .fetch_one(&state.db)
            .await?;

    let total_nominal: Decimal = sqlx::query_scalar(
        "SELECT COALESCE(SUM(total), 0) FROM purchase_orders",
    )
    .fetch_one(&state.db)
    .await?;

    let recent_purchase_orders = sqlx::query_as::<_, PurchaseOrder>(
        r#"
        SELECT id, no_po, tanggal_po, vendor_id, subtotal, ppn, total,
               termin_pembayaran, tanggal_pengiriman, status, file_path,
               raw_ocr_text, extraction_json, created_at
        FROM purchase_orders
        ORDER BY created_at DESC
        LIMIT 5
        "#,
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(DashboardSummary {
        total_po,
        total_vendors,
        uploaded_count,
        extracted_count,
        reviewed_count,
        approved_count,
        total_nominal,
        recent_purchase_orders,
    }))
}

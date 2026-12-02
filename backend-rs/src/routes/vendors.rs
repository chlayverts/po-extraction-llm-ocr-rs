use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    auth::{require_roles, AuthUser},
    error::AppError,
    models::Vendor,
    AppState,
};

#[derive(Debug, Deserialize)]
pub struct VendorInput {
    pub nama: String,
    pub alamat: Option<String>,
    pub email: Option<String>,
    pub telepon: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct VendorPatch {
    pub nama: Option<String>,
    pub alamat: Option<String>,
    pub email: Option<String>,
    pub telepon: Option<String>,
}

pub async fn list_vendors(
    State(state): State<AppState>,
    _auth: AuthUser,
) -> Result<Json<Vec<Vendor>>, AppError> {
    let vendors = sqlx::query_as::<_, Vendor>(
        "SELECT id, nama, alamat, email, telepon, created_at FROM vendors ORDER BY nama ASC",
    )
    .fetch_all(&state.db)
    .await?;

    Ok(Json(vendors))
}

pub async fn create_vendor(
    State(state): State<AppState>,
    _auth: AuthUser,
    Json(payload): Json<VendorInput>,
) -> Result<(StatusCode, Json<Vendor>), AppError> {
    let nama = payload.nama.trim();
    if nama.is_empty() {
        return Err(AppError::BadRequest("Nama vendor wajib diisi".to_string()));
    }

    let vendor = sqlx::query_as::<_, Vendor>(
        r#"
        INSERT INTO vendors (nama, alamat, email, telepon)
        VALUES ($1, $2, $3, $4)
        RETURNING id, nama, alamat, email, telepon, created_at
        "#,
    )
    .bind(nama)
    .bind(payload.alamat)
    .bind(payload.email)
    .bind(payload.telepon)
    .fetch_one(&state.db)
    .await?;

    Ok((StatusCode::CREATED, Json(vendor)))
}

pub async fn update_vendor(
    State(state): State<AppState>,
    _auth: AuthUser,
    Path(vendor_id): Path<Uuid>,
    Json(payload): Json<VendorPatch>,
) -> Result<Json<Vendor>, AppError> {
    let existing = sqlx::query_as::<_, Vendor>(
        "SELECT id, nama, alamat, email, telepon, created_at FROM vendors WHERE id = $1",
    )
    .bind(vendor_id)
    .fetch_optional(&state.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Vendor tidak ditemukan".to_string()))?;

    let nama = payload
        .nama
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or(existing.nama);

    let updated = sqlx::query_as::<_, Vendor>(
        r#"
        UPDATE vendors
        SET nama = $2, alamat = $3, email = $4, telepon = $5
        WHERE id = $1
        RETURNING id, nama, alamat, email, telepon, created_at
        "#,
    )
    .bind(vendor_id)
    .bind(nama)
    .bind(payload.alamat.or(existing.alamat))
    .bind(payload.email.or(existing.email))
    .bind(payload.telepon.or(existing.telepon))
    .fetch_one(&state.db)
    .await?;

    Ok(Json(updated))
}

pub async fn delete_vendor(
    State(state): State<AppState>,
    auth_user: AuthUser,
    Path(vendor_id): Path<Uuid>,
) -> Result<StatusCode, AppError> {
    require_roles(&auth_user, &["admin"])?;

    let referenced_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM purchase_orders WHERE vendor_id = $1",
    )
    .bind(vendor_id)
    .fetch_one(&state.db)
    .await?;

    if referenced_count > 0 {
        return Err(AppError::BadRequest(
            "Vendor tidak dapat dihapus karena masih direferensikan oleh Purchase Order"
                .to_string(),
        ));
    }

    let result = sqlx::query("DELETE FROM vendors WHERE id = $1")
        .bind(vendor_id)
        .execute(&state.db)
        .await?;

    if result.rows_affected() == 0 {
        return Err(AppError::NotFound("Vendor tidak ditemukan".to_string()));
    }

    Ok(StatusCode::NO_CONTENT)
}

pub mod auth;
pub mod dashboard;
pub mod ocr;
pub mod purchase_orders;
pub mod vendors;

use axum::{
    routing::{get, patch, post},
    Router,
};

use crate::AppState;

pub fn api_router() -> Router<AppState> {
    Router::new()
        // Auth
        .route("/api/auth/login", post(auth::login))
        .route("/api/auth/me", get(auth::me))
        // Dashboard
        .route("/api/dashboard/summary", get(dashboard::summary))
        // Vendors
        .route("/api/vendors", get(vendors::list_vendors).post(vendors::create_vendor))
        .route(
            "/api/vendors/{vendor_id}",
            patch(vendors::update_vendor).delete(vendors::delete_vendor),
        )
        // Purchase Orders
        .route("/api/purchase-orders", get(purchase_orders::list_purchase_orders))
        .route(
            "/api/purchase-orders/export.csv",
            get(purchase_orders::export_csv),
        )
        .route(
            "/api/purchase-orders/upload",
            post(purchase_orders::upload_purchase_order),
        )
        .route(
            "/api/purchase-orders/{po_id}",
            get(purchase_orders::get_purchase_order)
                .patch(purchase_orders::update_purchase_order)
                .delete(purchase_orders::delete_purchase_order),
        )
        .route(
            "/api/purchase-orders/{po_id}/approve",
            post(purchase_orders::approve_purchase_order),
        )
        // Standalone OCR
        .route("/api/ocr", post(ocr::run_ocr_endpoint))
}

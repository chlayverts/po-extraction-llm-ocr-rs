# PO Extraction LLM-OCR (Rust + Docker)

Backend Rust (`axum` + `sqlx` + `tokio`) dengan Docker untuk sistem ekstraksi Purchase Order (PO) berbasis OCR (`pdfium-render` + `imageproc` + `tesseract`) dan LLM (OpenAI-compatible `json_schema`).

## Struktur Project

```text
.
├── docker-compose.yml              # PostgreSQL 16 + backend-rs
├── .env.example                    # Template environment variables
└── backend-rs/
    ├── Cargo.toml                  # Dependensi Rust (Axum 0.8, SQLx 0.9, Tokio, dll.)
    ├── Dockerfile                  # Multi-stage build + tesseract-ocr-ind + libpdfium
    ├── migrations/
    │   └── 0001_initial.sql        # Skema tabel users, vendors, purchase_orders, po_items, extraction_logs
    └── src/
        ├── main.rs                 # Bootstrap Tokio, SQLx migrations, Axum router, CORS, /storage
        ├── config.rs               # Konfigurasi environment
        ├── error.rs                # Unified AppError -> HTTP response
        ├── models.rs               # Model DB & DTO
        ├── auth/                   # PBKDF2-HMAC-SHA256 & JWT HS256 + role guard
        ├── ocr/                    # Ekstraksi PDF digital/scan (pdfium), preprocessing (imageproc), Tesseract
        ├── extraction/             # Schema, prompts, POExtractor (retry 2x), & business rules validator
        └── routes/                 # REST API handlers
```

## Endpoint API Utama

- `GET /health` — Health check server & koneksi PostgreSQL
- `POST /api/auth/login`, `GET /api/auth/me` — Autentikasi JWT
- `GET /api/dashboard/summary` — Ringkasan metrik dashboard & PO terbaru
- `GET/POST/PATCH/DELETE /api/vendors` — Master data vendor
- `GET /api/purchase-orders`, `GET /api/purchase-orders/export.csv` — Daftar PO & ekspor CSV
- `POST /api/purchase-orders/upload` — Upload PDF/gambar PO (maks. 15 MB), OCR, ekstraksi LLM, & simpan ke DB
- `GET/PATCH/DELETE /api/purchase-orders/{po_id}`, `POST /api/purchase-orders/{po_id}/approve` — Review, koreksi, approve, & hapus PO
- `POST /api/ocr` — Endpoint OCR standalone

## Menjalankan dengan Docker

1. Salin `.env.example` menjadi `.env` dan isi `LLM_API_KEY` serta `JWT_SECRET`:
   ```bash
   cp .env.example .env
   ```
2. Jalankan PostgreSQL dan backend Rust:
   ```bash
   docker compose up --build
   ```
3. Cek health endpoint:
   ```bash
   curl http://localhost:8000/health
   ```

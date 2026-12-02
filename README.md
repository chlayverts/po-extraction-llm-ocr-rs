# PO Extraction LLM-OCR (Rust + Docker)

Starter backend Rust (`axum` + `sqlx` + `tokio`) dengan Docker untuk sistem ekstraksi Purchase Order berbasis OCR & LLM.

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

## Struktur Utama

- `backend-rs/` — Backend Rust (`axum`, `sqlx`, `pdfium-render`, `imageproc`, `reqwest`)
- `backend-rs/migrations/` — SQL migrations PostgreSQL
- `docker-compose.yml` — Orkestrasi PostgreSQL 16 + backend Rust

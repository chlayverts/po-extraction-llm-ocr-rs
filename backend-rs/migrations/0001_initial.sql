CREATE EXTENSION IF NOT EXISTS "uuid-ossp";

CREATE TABLE IF NOT EXISTS users (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    nama VARCHAR(255) NOT NULL,
    email VARCHAR(255) NOT NULL UNIQUE,
    password_hash TEXT NOT NULL,
    role VARCHAR(50) NOT NULL DEFAULT 'reviewer',
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS vendors (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    nama VARCHAR(255) NOT NULL,
    alamat TEXT,
    email VARCHAR(255),
    telepon VARCHAR(100),
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE TABLE IF NOT EXISTS purchase_orders (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    no_po VARCHAR(100) NOT NULL UNIQUE,
    tanggal_po DATE,
    vendor_id UUID REFERENCES vendors(id) ON DELETE SET NULL,
    subtotal NUMERIC(14, 2),
    ppn NUMERIC(14, 2),
    total NUMERIC(14, 2),
    termin_pembayaran VARCHAR(255),
    tanggal_pengiriman DATE,
    status VARCHAR(50) NOT NULL DEFAULT 'uploaded',
    file_path TEXT NOT NULL,
    raw_ocr_text TEXT,
    extraction_json JSONB,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_purchase_orders_status ON purchase_orders(status);
CREATE INDEX IF NOT EXISTS idx_purchase_orders_vendor_id ON purchase_orders(vendor_id);

CREATE TABLE IF NOT EXISTS po_items (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    po_id UUID NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
    nama_barang TEXT NOT NULL,
    qty NUMERIC(12, 2) NOT NULL DEFAULT 0,
    satuan VARCHAR(50),
    harga_satuan NUMERIC(14, 2) NOT NULL DEFAULT 0,
    subtotal NUMERIC(14, 2) NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_po_items_po_id ON po_items(po_id);

CREATE TABLE IF NOT EXISTS extraction_logs (
    id UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    po_id UUID NOT NULL REFERENCES purchase_orders(id) ON DELETE CASCADE,
    waktu_ocr_ms INTEGER,
    waktu_llm_ms INTEGER,
    model VARCHAR(100),
    error TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

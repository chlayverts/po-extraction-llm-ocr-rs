# ==============================================================================
# Stage 1: Builder (Cache dependencies + compile release binary)
# ==============================================================================
FROM rust:1-bookworm AS builder

WORKDIR /app

# Copy manifest terlebih dahulu untuk cache layer dependensi
COPY Cargo.toml Cargo.lock ./
# Buat dummy main.rs agar cargo bisa mengunduh & meng-compile crates
RUN mkdir -p src migrations \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

# Copy source code & SQL migrations sebenarnya
COPY src ./src
COPY migrations ./migrations

# Touch main.rs agar binary di-rebuild menggunakan cache crates yang sudah ada
RUN touch src/main.rs && cargo build --release --locked

# ==============================================================================
# Stage 2: Runtime (Slim Debian + Tesseract ind/eng + libpdfium)
# ==============================================================================
FROM debian:bookworm-slim AS runtime

ARG TARGETARCH

RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    tesseract-ocr \
    tesseract-ocr-ind \
    tesseract-ocr-eng \
    && rm -rf /var/lib/apt/lists/*

# Pasang shared library PDFium (bblanchon/pdfium-binaries) sesuai arsitektur container
RUN PDFIUM_ARCH=$([ "$TARGETARCH" = "arm64" ] && echo "arm64" || echo "x64") \
    && curl -fsSL "https://github.com/bblanchon/pdfium-binaries/releases/latest/download/pdfium-linux-${PDFIUM_ARCH}.tgz" \
    | tar -xz -C /usr/local lib/libpdfium.so \
    && ldconfig

# Non-root user untuk keamanan
RUN useradd -m -u 10001 appuser
WORKDIR /app

COPY --from=builder /app/target/release/po-extraction-backend /usr/local/bin/po-extraction-backend

RUN mkdir -p /app/storage && chown -R appuser:appuser /app
USER appuser

ENV RUST_LOG=info,po_extraction_backend=debug \
    PORT=8000 \
    STORAGE_DIR=/app/storage

EXPOSE 8000

CMD ["po-extraction-backend"]

#[derive(Debug, Clone, Copy, Default)]
pub enum PromptVersion {
    #[default]
    ZeroShot,
    FewShot,
    IndonesianRules,
}

impl PromptVersion {
    pub fn from_str_opt(s: Option<&str>) -> Self {
        match s.unwrap_or("zero_shot") {
            "few_shot" => Self::FewShot,
            "indonesian_rules" => Self::IndonesianRules,
            _ => Self::ZeroShot,
        }
    }
}

pub fn build_system_prompt(version: PromptVersion) -> String {
    let base = "Anda adalah asisten ekstraksi data Purchase Order (PO) berbahasa Indonesia dan Inggris. \
Ekstrak seluruh informasi dari teks OCR menjadi JSON sesuai skema yang diberikan. \
Semua angka nominal harus berupa angka desimal tanpa simbol mata uang atau pemisah ribuan titik/koma yang salah. \
Format tanggal gunakan YYYY-MM-DD.";

    match version {
        PromptVersion::ZeroShot => base.to_string(),
        PromptVersion::FewShot => format!(
            "{base}\n\nContoh normalisasi:\n- 'Rp 1.500.000' -> 1500000\n- '15/08/2025' -> '2025-08-15'\n- Jika field opsional tidak ada di dokumen, isi null."
        ),
        PromptVersion::IndonesianRules => format!(
            "{base}\n\nAturan khusus PO Indonesia:\n\
1. Pastikan `no_po`, `vendor.nama`, dan daftar `items` terisi akurat.\n\
2. Periksa konsistensi `qty * harga_satuan = subtotal` pada tiap item.\n\
3. PPN Indonesia umumnya 11% dari subtotal; pastikan `subtotal + ppn = total` jika tertera.\n\
4. Konversi format tanggal DD/MM/YYYY atau '12 Agu 2025' menjadi YYYY-MM-DD."
        ),
    }
}

pub fn build_user_prompt(raw_ocr_text: &str) -> String {
    format!(
        "Ekstrak data Purchase Order berikut menjadi JSON terstruktur:\n\n---\n{raw_ocr_text}\n---"
    )
}

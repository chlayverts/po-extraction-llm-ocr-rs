use chrono::NaiveDate;
use rust_decimal::Decimal;
use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtractedVendor {
    pub nama: String,
    pub alamat: Option<String>,
    pub email: Option<String>,
    pub telepon: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExtractedPOItem {
    pub nama_barang: String,
    #[schemars(with = "f64")]
    pub qty: Decimal,
    pub satuan: Option<String>,
    #[schemars(with = "f64")]
    pub harga_satuan: Decimal,
    #[schemars(with = "f64")]
    pub subtotal: Decimal,
}

#[derive(Debug, Clone, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PurchaseOrderExtraction {
    pub no_po: String,
    #[serde(default, deserialize_with = "deserialize_opt_date")]
    #[schemars(with = "Option<String>")]
    pub tanggal_po: Option<NaiveDate>,
    pub vendor: ExtractedVendor,
    pub items: Vec<ExtractedPOItem>,
    #[schemars(with = "Option<f64>")]
    pub subtotal: Option<Decimal>,
    #[schemars(with = "Option<f64>")]
    pub ppn: Option<Decimal>,
    #[schemars(with = "Option<f64>")]
    pub total: Option<Decimal>,
    pub termin_pembayaran: Option<String>,
    #[serde(default, deserialize_with = "deserialize_opt_date")]
    #[schemars(with = "Option<String>")]
    pub tanggal_pengiriman: Option<NaiveDate>,
}

/// Terima format ISO `YYYY-MM-DD`, maupun `DD/MM/YYYY` atau `DD-MM-YYYY` dari hasil OCR/LLM.
pub fn parse_flexible_date(raw: &str) -> Result<NaiveDate, String> {
    let trimmed = raw.trim();
    for fmt in ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y", "%d.%m.%Y"] {
        if let Ok(d) = NaiveDate::parse_from_str(trimmed, fmt) {
            return Ok(d);
        }
    }
    Err(format!("Format tanggal tidak dikenali: '{trimmed}'"))
}

fn deserialize_opt_date<'de, D>(deserializer: D) -> Result<Option<NaiveDate>, D::Error>
where
    D: Deserializer<'de>,
{
    let opt = Option::<String>::deserialize(deserializer)?;
    match opt {
        None => Ok(None),
        Some(s) if s.trim().is_empty() => Ok(None),
        Some(s) => parse_flexible_date(&s)
            .map(Some)
            .map_err(serde::de::Error::custom),
    }
}

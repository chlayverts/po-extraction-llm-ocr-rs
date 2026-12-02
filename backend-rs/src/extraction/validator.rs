use rust_decimal::Decimal;
use rust_decimal::prelude::FromPrimitive;

use crate::extraction::schema::PurchaseOrderExtraction;

/// Validasi aturan bisnis PO dengan toleransi pembulatan `1.00`.
/// Mengembalikan daftar warning (tidak menggagalkan proses penyimpanan).
pub fn validate_business_rules(po: &PurchaseOrderExtraction) -> Vec<String> {
    let mut warnings = Vec::new();
    let tolerance = Decimal::from_f64(1.00).unwrap_or(Decimal::ONE);

    if po.items.is_empty() {
        warnings.push("Daftar item PO kosong.".to_string());
    }

    let mut sum_items = Decimal::ZERO;
    for (idx, item) in po.items.iter().enumerate() {
        let expected_item_sub = item.qty * item.harga_satuan;
        if (expected_item_sub - item.subtotal).abs() > tolerance {
            warnings.push(format!(
                "Item #{} ('{}'): qty ({}) x harga_satuan ({}) = {}, berbeda dengan subtotal ({}).",
                idx + 1,
                item.nama_barang,
                item.qty,
                item.harga_satuan,
                expected_item_sub,
                item.subtotal
            ));
        }
        sum_items += item.subtotal;
    }

    if let Some(po_subtotal) = po.subtotal {
        if !po.items.is_empty() && (sum_items - po_subtotal).abs() > tolerance {
            warnings.push(format!(
                "Jumlah subtotal item ({}) tidak sama dengan subtotal PO ({}).",
                sum_items, po_subtotal
            ));
        }

        if let (Some(ppn), Some(total)) = (po.ppn, po.total) {
            let expected_total = po_subtotal + ppn;
            if (expected_total - total).abs() > tolerance {
                warnings.push(format!(
                    "Subtotal ({}) + PPN ({}) = {}, berbeda dengan total PO ({}).",
                    po_subtotal, ppn, expected_total, total
                ));
            }
        }
    }

    if let (Some(tgl_po), Some(tgl_kirim)) = (po.tanggal_po, po.tanggal_pengiriman) {
        if tgl_kirim < tgl_po {
            warnings.push(format!(
                "Tanggal pengiriman ({}) lebih awal daripada tanggal PO ({}).",
                tgl_kirim, tgl_po
            ));
        }
    }

    warnings
}

use pbkdf2::pbkdf2_hmac_array;
use sha2::Sha256;
use uuid::Uuid;

const PBKDF2_ITERATIONS: u32 = 120_000;

/// Hash password menggunakan PBKDF2-HMAC-SHA256 (120.000 iterasi)
/// dengan format `salt_hex$digest_hex` agar kompatibel dengan backend Python.
pub fn hash_password(password: &str) -> String {
    let salt = *Uuid::new_v4().as_bytes();
    let digest = pbkdf2_hmac_array::<Sha256, 32>(password.as_bytes(), &salt, PBKDF2_ITERATIONS);
    format!("{}${}", hex::encode(salt), hex::encode(digest))
}

/// Verifikasi password terhadap hash berformat `salt_hex$digest_hex`.
pub fn verify_password(password: &str, stored_hash: &str) -> bool {
    let Some((salt_hex, expected_hex)) = stored_hash.split_once('$') else {
        return false;
    };

    let (Ok(salt), Ok(expected)) = (hex::decode(salt_hex), hex::decode(expected_hex)) else {
        return false;
    };

    let derived = pbkdf2_hmac_array::<Sha256, 32>(password.as_bytes(), &salt, PBKDF2_ITERATIONS);
    constant_time_eq(&derived, &expected)
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

use image::{DynamicImage, GrayImage, Luma};
use imageproc::{
    contrast::adaptive_threshold,
    filter::median_filter,
    geometric_transformations::{rotate_about_center, Border, Interpolation},
};

#[derive(Debug, Clone)]
pub struct PreprocessOptions {
    pub denoise: bool,
    pub deskew: bool,
    pub threshold: bool,
}

impl Default for PreprocessOptions {
    fn default() -> Self {
        Self {
            denoise: true,
            deskew: true,
            threshold: true,
        }
    }
}

/// Preprocessing gambar sebelum OCR:
/// grayscale -> median blur (3x3) -> deskew (0.1°..12.0°) -> adaptive threshold.
pub fn preprocess_image(img: &DynamicImage, opts: &PreprocessOptions) -> GrayImage {
    let mut gray = img.to_luma8();

    if opts.denoise {
        gray = median_filter(&gray, 1, 1);
    }

    if opts.deskew {
        let angle_deg = estimate_skew_angle_deg(&gray);
        let abs_angle = angle_deg.abs();
        if (0.1..=12.0).contains(&abs_angle) {
            let rad = (-angle_deg).to_radians();
            gray = rotate_about_center(
                &gray,
                rad,
                Interpolation::Bilinear,
                Border::Constant(Luma([255u8])),
            );
        }
    }

    if opts.threshold {
        // block_radius 15 -> neighborhood 31x31 (setara block_size=31 di OpenCV)
        gray = adaptive_threshold(&gray, 15, 0);
    }

    gray
}

/// Estimasi sudut kemiringan teks menggunakan varians proyeksi horizontal
/// pada rentang -12° s/d +12° (langkah 0.5°).
fn estimate_skew_angle_deg(gray: &GrayImage) -> f32 {
    let (w, h) = gray.dimensions();
    if w == 0 || h == 0 {
        return 0.0;
    }

    // Downscale ringan agar estimasi sudut cepat
    let scale = (w.max(h) as f32 / 600.0).max(1.0);
    let sw = ((w as f32 / scale) as u32).max(1);
    let sh = ((h as f32 / scale) as u32).max(1);
    let small = image::imageops::resize(gray, sw, sh, image::imageops::FilterType::Nearest);

    let mut best_angle = 0.0f32;
    let mut best_score = f64::MIN;

    let mut angle = -12.0f32;
    while angle <= 12.0 {
        let rotated = rotate_about_center(
            &small,
            (-angle).to_radians(),
            Interpolation::Nearest,
            Border::Constant(Luma([255u8])),
        );
        let score = horizontal_projection_variance(&rotated);
        if score > best_score {
            best_score = score;
            best_angle = angle;
        }
        angle += 0.5;
    }

    best_angle
}

fn horizontal_projection_variance(img: &GrayImage) -> f64 {
    let (w, h) = img.dimensions();
    if h == 0 {
        return 0.0;
    }
    let mut row_sums = Vec::with_capacity(h as usize);
    for y in 0..h {
        let mut dark_count = 0u64;
        for x in 0..w {
            if img.get_pixel(x, y).0[0] < 180 {
                dark_count += 1;
            }
        }
        row_sums.push(dark_count as f64);
    }
    let mean = row_sums.iter().sum::<f64>() / row_sums.len() as f64;
    row_sums
        .iter()
        .map(|v| {
            let d = v - mean;
            d * d
        })
        .sum::<f64>()
        / row_sums.len() as f64
}

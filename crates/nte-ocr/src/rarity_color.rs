use nte_core::Rarity;

#[derive(Debug, Clone, Copy)]
pub struct RgbImageView<'a> {
    pub data: &'a [u8],
    pub width: u32,
    pub height: u32,
}

fn rgb_to_hsv(r: u8, g: u8, b: u8) -> (f32, f32, u8) {
    let rf = f32::from(r) / 255.0;
    let gf = f32::from(g) / 255.0;
    let bf = f32::from(b) / 255.0;
    let max_c = rf.max(gf).max(bf);
    let min_c = rf.min(gf).min(bf);
    let delta = max_c - min_c;

    let hue = if delta == 0.0 {
        0.0
    } else if (max_c - rf).abs() < f32::EPSILON {
        60.0 * (((gf - bf) / delta).rem_euclid(6.0))
    } else if (max_c - gf).abs() < f32::EPSILON {
        60.0 * (((bf - rf) / delta) + 2.0)
    } else {
        60.0 * (((rf - gf) / delta) + 4.0)
    };

    let sat = if max_c == 0.0 { 0.0 } else { delta / max_c };
    let val_u8 = r.max(g).max(b);
    (hue, sat, val_u8)
}

fn is_gold_pixel(r: u8, g: u8, b: u8) -> bool {
    let (h, s, v) = rgb_to_hsv(r, g, b);
    (25.0..=65.0).contains(&h) && s > 0.25 && v > 100 && r > g && g >= b
}

fn is_purple_pixel(r: u8, g: u8, b: u8) -> bool {
    let (h, s, v) = rgb_to_hsv(r, g, b);
    (280.0..=340.0).contains(&h) && s > 0.25 && v > 100 && r > g && b > g
}

/// Detects NTE item rarity (`S` gold / `A` purple / `B` default) from an RGB item-name cell.
pub fn detect_rarity_from_rgb(img: RgbImageView<'_>) -> Rarity {
    let total_pixels = (img.width as usize).saturating_mul(img.height as usize);
    if total_pixels == 0 || img.data.len() < total_pixels * 3 {
        return Rarity::Unknown;
    }

    let mut gold = 0usize;
    let mut purple = 0usize;
    for chunk in img.data[..total_pixels * 3].as_chunks::<3>().0 {
        if is_gold_pixel(chunk[0], chunk[1], chunk[2]) {
            gold += 1;
        } else if is_purple_pixel(chunk[0], chunk[1], chunk[2]) {
            purple += 1;
        }
    }

    // Require at least 0.5% colored pixels (minimum 12 pixels) to avoid noise false positives.
    let threshold = (total_pixels / 200).max(12);
    if gold >= threshold && gold >= purple {
        Rarity::S
    } else if purple >= threshold {
        Rarity::A
    } else {
        Rarity::B
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_gold_purple_and_neutral_cells() {
        let make = |rgb: [u8; 3]| {
            let mut buf = vec![245u8; 60 * 30 * 3];
            for px in buf.as_chunks_mut::<3>().0.iter_mut().take(120) {
                px.copy_from_slice(&rgb);
            }
            buf
        };
        let gold = make([235, 165, 35]);
        let purple = make([195, 75, 210]);
        let blue = make([70, 140, 220]);

        assert_eq!(
            detect_rarity_from_rgb(RgbImageView {
                data: &gold,
                width: 60,
                height: 30
            }),
            Rarity::S
        );
        assert_eq!(
            detect_rarity_from_rgb(RgbImageView {
                data: &purple,
                width: 60,
                height: 30
            }),
            Rarity::A
        );
        assert_eq!(
            detect_rarity_from_rgb(RgbImageView {
                data: &blue,
                width: 60,
                height: 30
            }),
            Rarity::B
        );
    }
}

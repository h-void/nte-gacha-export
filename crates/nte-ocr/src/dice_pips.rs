use std::collections::VecDeque;

use crate::rarity_color::RgbImageView;

#[derive(Debug, Clone, Copy)]
struct Component {
    area: usize,
    x0: u32,
    y0: u32,
    x1: u32,
    y1: u32,
}

impl Component {
    fn width(self) -> u32 {
        self.x1 - self.x0 + 1
    }
    fn height(self) -> u32 {
        self.y1 - self.y0 + 1
    }
}

fn find_components<F>(img: RgbImageView<'_>, predicate: F) -> Vec<Component>
where
    F: Fn(u8, u8, u8) -> bool,
{
    let w = img.width as usize;
    let h = img.height as usize;
    if w == 0 || h == 0 || img.data.len() < w * h * 3 {
        return Vec::new();
    }

    let mut mask = vec![false; w * h];
    for (idx, chunk) in img.data[..w * h * 3].as_chunks::<3>().0.iter().enumerate() {
        mask[idx] = predicate(chunk[0], chunk[1], chunk[2]);
    }

    let mut visited = vec![false; w * h];
    let mut comps = Vec::new();
    let mut queue = VecDeque::new();

    for y in 0..h {
        for x in 0..w {
            let start = y * w + x;
            if !mask[start] || visited[start] {
                continue;
            }
            visited[start] = true;
            queue.push_back((x, y));

            let mut area = 0usize;
            let mut x0 = x as u32;
            let mut y0 = y as u32;
            let mut x1 = x as u32;
            let mut y1 = y as u32;

            while let Some((cx, cy)) = queue.pop_front() {
                area += 1;
                x0 = x0.min(cx as u32);
                y0 = y0.min(cy as u32);
                x1 = x1.max(cx as u32);
                y1 = y1.max(cy as u32);

                let neighbors = [
                    (cx.wrapping_sub(1), cy),
                    (cx + 1, cy),
                    (cx, cy.wrapping_sub(1)),
                    (cx, cy + 1),
                ];
                for (nx, ny) in neighbors {
                    if nx < w && ny < h {
                        let nidx = ny * w + nx;
                        if mask[nidx] && !visited[nidx] {
                            visited[nidx] = true;
                            queue.push_back((nx, ny));
                        }
                    }
                }
            }
            comps.push(Component {
                area,
                x0,
                y0,
                x1,
                y1,
            });
        }
    }
    comps
}

/// Detects the 1–6 dice pip icon rendered in Column 1 of NTE Monopoly history rows.
///
/// Strategy:
/// 1. Locate the roughly square dark die body component inside the cell.
/// 2. Count bright pip components enclosed strictly within the die bounding box.
/// 3. Return `Some(1..=6)` if valid, else `None`.
pub fn detect_dice_pips(cell: RgbImageView<'_>) -> Option<u8> {
    let w = cell.width;
    let h = cell.height;
    if w < 16 || h < 16 {
        return None;
    }

    let dark_comps = find_components(cell, |r, g, b| r < 110 && g < 110 && b < 110);
    let min_side = (h as f32 * 0.25).max(12.0) as u32;
    let max_side = (h as f32 * 0.95) as u32;

    let die = dark_comps
        .into_iter()
        .filter(|c| {
            let cw = c.width();
            let ch = c.height();
            let aspect = cw as f32 / ch.max(1) as f32;
            cw >= min_side
                && cw <= max_side
                && ch >= min_side
                && ch <= max_side
                && (0.75..=1.33).contains(&aspect)
                && c.area >= (cw as usize * ch as usize) / 3
        })
        .max_by_key(|c| c.area)?;

    // Crop to interior of the die icon (trimmed slightly to ignore border anti-aliasing).
    let pad_x = (die.width() / 10).max(1);
    let pad_y = (die.height() / 10).max(1);
    let ix0 = die.x0.saturating_add(pad_x);
    let iy0 = die.y0.saturating_add(pad_y);
    let ix1 = die.x1.saturating_sub(pad_x);
    let iy1 = die.y1.saturating_sub(pad_y);
    if ix0 >= ix1 || iy0 >= iy1 {
        return None;
    }

    let cw = (ix1 - ix0 + 1) as usize;
    let ch = (iy1 - iy0 + 1) as usize;
    let mut sub = Vec::with_capacity(cw * ch * 3);
    for y in iy0..=iy1 {
        let row_start = (y as usize * w as usize + ix0 as usize) * 3;
        sub.extend_from_slice(&cell.data[row_start..row_start + cw * 3]);
    }

    let bright_comps = find_components(
        RgbImageView {
            data: &sub,
            width: cw as u32,
            height: ch as u32,
        },
        |r, g, b| r > 170 && g > 170 && b > 170,
    );

    let min_pip_area = ((cw * ch) / 400).max(2);
    let max_pip_area = (cw * ch) / 6;
    let pip_count = bright_comps
        .into_iter()
        .filter(|c| c.area >= min_pip_area && c.area <= max_pip_area)
        .count();

    if (1..=6).contains(&pip_count) {
        Some(pip_count as u8)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_die(pips: &[(u32, u32)]) -> (Vec<u8>, u32, u32) {
        let (w, h) = (100u32, 60u32);
        let mut buf = vec![240u8; (w * h * 3) as usize];
        // Draw dark 40x40 die at (30..70, 10..50)
        for y in 10..50 {
            for x in 30..70 {
                let i = ((y * w + x) * 3) as usize;
                buf[i..i + 3].copy_from_slice(&[40, 40, 40]);
            }
        }
        // Draw bright 4x4 pips
        for &(px, py) in pips {
            for dy in 0..4 {
                for dx in 0..4 {
                    let i = (((py + dy) * w + (px + dx)) * 3) as usize;
                    buf[i..i + 3].copy_from_slice(&[245, 245, 245]);
                }
            }
        }
        (buf, w, h)
    }

    #[test]
    fn counts_one_through_six_pips() {
        let cases: &[(&[(u32, u32)], u8)] = &[
            (&[(48, 28)], 1),
            (&[(38, 18), (58, 38)], 2),
            (&[(38, 18), (48, 28), (58, 38)], 3),
            (&[(38, 18), (58, 18), (38, 38), (58, 38)], 4),
            (&[(38, 18), (58, 18), (48, 28), (38, 38), (58, 38)], 5),
            (
                &[(38, 16), (58, 16), (38, 28), (58, 28), (38, 40), (58, 40)],
                6,
            ),
        ];

        for &(coords, expected) in cases {
            let (buf, w, h) = synthetic_die(coords);
            let got = detect_dice_pips(RgbImageView {
                data: &buf,
                width: w,
                height: h,
            });
            assert_eq!(got, Some(expected));
        }
    }
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CropBox {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl CropBox {
    pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> Self {
        Self {
            left,
            top,
            right,
            bottom,
        }
    }

    pub fn to_pixels(self, width: u32, height: u32) -> Option<(u32, u32, u32, u32)> {
        let x0 = (self.left * width as f32).round().max(0.0) as u32;
        let y0 = (self.top * height as f32).round().max(0.0) as u32;
        let x1 = (self.right * width as f32).round().min(width as f32) as u32;
        let y1 = (self.bottom * height as f32).round().min(height as f32) as u32;
        (x0 < x1 && y0 < y1).then_some((x0, y0, x1, y1))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TableLayout {
    pub name: &'static str,
    pub table_crop: CropBox,
    pub pool_crop: CropBox,
    pub row_boundaries: [f32; 6],
    pub name_col: (f32, f32),
    pub time_col: (f32, f32),
    pub roll_col: Option<(f32, f32)>,
}

/// Verified 16:9 baseline coordinates for NTE Monopoly boards (Limited / Standard).
pub const MONOPOLY_LAYOUT: TableLayout = TableLayout {
    name: "monopoly",
    table_crop: CropBox::new(0.1823, 0.4259, 0.8281, 0.7870),
    pool_crop: CropBox::new(0.2700, 0.3350, 0.8200, 0.4000),
    row_boundaries: [0.1994, 0.3660, 0.5147, 0.6647, 0.8135, 0.9853],
    name_col: (0.22, 0.50),
    time_col: (0.68, 1.00),
    roll_col: Some((0.00, 0.22)),
};

/// Verified 16:9 baseline coordinates for NTE Arc Research history.
pub const ARC_LAYOUT: TableLayout = TableLayout {
    name: "arc_research",
    table_crop: CropBox::new(0.1823, 0.4259, 0.8281, 0.7870),
    pool_crop: CropBox::new(0.2700, 0.3350, 0.8200, 0.4000),
    row_boundaries: [0.0000, 0.2195, 0.3925, 0.5650, 0.7370, 0.9000],
    name_col: (0.00, 0.40),
    time_col: (0.68, 1.00),
    roll_col: None,
};

# Offline Visual Recognition & OCR Pipeline

## 1. Screen Recording Keyframe Extraction (Frontend WebView)

- Uses native `<video>` + `<canvas>` decoding (zero bundled `ffmpeg`).
- Samples at ~4–5 fps into a downscaled grayscale buffer (`320×180`) focused on the central table region.
- Emits a full-resolution frame only when consecutive frame MAD stays below `T_stable` for >= 250 ms AND difference against the previous emitted keyframe exceeds `T_new_page`.

## 2. In-Game Table Geometry (Verified 16:9 Normalized Coordinates)

### Monopoly Boards (`limited_character` / `standard_character`)
- Table crop: `(0.1823, 0.4259, 0.8281, 0.7870)`
- Pool header crop: `(0.2700, 0.3350, 0.8200, 0.4000)`
- 5 row boundaries: `0.1994, 0.3660, 0.5147, 0.6647, 0.8135, 0.9853`
- Columns:
  - `roll_points`: `0.00..0.22` (dice pip icon 1–6 OR localized bonus text)
  - `item_name`: `0.22..0.50`
  - `quantity`: `0.50..0.68`
  - `obtained_at`: `0.68..1.00`

### Arc Research (`arc_research`)
- 5 row boundaries: `0.0000, 0.2195, 0.3925, 0.5650, 0.7370, 0.9000`
- Columns:
  - `item_name`: `0.00..0.40`
  - `research_type`: `0.40..0.68`
  - `obtained_at`: `0.68..1.00`

## 3. Automatic Language & Pool Detection (`crates/nte-dict`)

Users never have to manually pick which game language or banner pool their screenshots/recordings come from. `DictPack::detect_ocr_context` automatically classifies:

- **Locale (all 9 official NTE languages)**: Uses Unicode script priors (Hiragana/Katakana → `ja`, Hangul → `ko`, Cyrillic → `ru`, Hanzi → `zh-Hans`/`zh-Hant`) combined with exact & fuzzy scoring against all 9 official `NTE_Assets` header labels and item names (disambiguating `zh-Hans` vs `zh-Hant` and `en` / `de` / `es` / `fr`).
- **Pool Group**: Detects `limited_character`, `standard_character`, `arc_research`, or `mystery_box` directly from localized board/tab headers.
- **OCR Script Family**: Routes to the matching PP-OCR script pack (`cjk` / `korean` / `latin` / `cyrillic`).

## 4. Specialized Visual Detectors (`crates/nte-ocr`)

1. **Column 1 Dice Pip Icon Counter**: Normal Monopoly rolls display a 1–6 pip dice icon rather than ASCII digits. After checking for non-pull bonus text (`Points Gift` / `集点赠礼`, `Slumberland` / `沉眠地`, etc. across all 9 official locales), connected-component analysis detects the dark die body and counts interior bright pip blobs (`1..=6`).
2. **HSV Rarity Dual-Verification**:
   - **S-Class (Orange/Gold)**: `H ∈ [25°, 65°]`, `S > 0.25`, `V > 100/255`, `R > G >= B`
   - **A-Class (Purple)**: `H ∈ [280°, 340°]`, `S > 0.25`, `V > 100/255`, `R > G && B > G`
   - **B-Class (Blue/Default)**: fallback; cross-checked against `dict-pack` item rarity.
3. **OCR Engines**:
   - Primary cross-platform target: `oar-ocr` (`Apache-2.0`, pure Rust + ONNX Runtime) with bundled 6 MiB `PP-OCRv6 Tiny` and on-demand `PP-OCRv6 Small` (29.6 MiB) + PP-OCRv5 `korean` / `latin` / `cyrillic` script models.
   - Optional native backends: Windows WinRT `Windows.Media.Ocr` and macOS Apple Vision `VNRecognizeTextRequest`.

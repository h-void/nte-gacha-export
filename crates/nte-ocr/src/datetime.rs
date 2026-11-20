/// Parses localized NTE history timestamps into canonical `YYYY-MM-DD HH:MM:SS`.
///
/// Supported formats:
/// - CJK: `2026年5月1日 12:34:56`, `2026年05月01日12:34:56`, `2026년 5월 1일 12:34:56`
/// - ISO / slash: `2026-05-01 12:34:56`, `2026/05/01 12:34:56`
/// - European dot: `01.05.2026 12:34:56`
pub fn parse_localized_datetime(raw: &str) -> Option<String> {
    let cleaned = raw
        .trim()
        .replace(['年', '月', '日', '년', '월', '일'], " ")
        .replace(['/', '-', '.', 'T'], " ");

    // Extract integer tokens preserving order; handle HH:MM:SS separately.
    let mut time_part: Option<(u32, u32, u32)> = None;
    let mut date_nums: Vec<u32> = Vec::new();

    for token in cleaned.split_whitespace() {
        if token.contains(':') {
            let parts: Vec<&str> = token.split(':').collect();
            if parts.len() == 3
                && let (Ok(h), Ok(m), Ok(s)) = (
                    parts[0].parse::<u32>(),
                    parts[1].parse::<u32>(),
                    parts[2].parse::<u32>(),
                )
                && h < 24
                && m < 60
                && s < 60
            {
                time_part = Some((h, m, s));
                continue;
            }
        }
        // Handle fused day+hour token like `0112:34:56` when OCR omits space after 日
        if let Some(colon_pos) = token.find(':')
            && colon_pos >= 3
        {
            let prefix = &token[..colon_pos];
            let suffix = &token[colon_pos + 1..];
            let sp: Vec<&str> = suffix.split(':').collect();
            if sp.len() == 2
                && let (Ok(m), Ok(s)) = (sp[0].parse::<u32>(), sp[1].parse::<u32>())
                && m < 60
                && s < 60
            {
                let h_str = &prefix[prefix.len() - 2..];
                let d_str = &prefix[..prefix.len() - 2];
                if let (Ok(d), Ok(h)) = (d_str.parse::<u32>(), h_str.parse::<u32>())
                    && h < 24
                {
                    date_nums.push(d);
                    time_part = Some((h, m, s));
                    continue;
                }
            }
        }
        if let Ok(n) = token.parse::<u32>() {
            date_nums.push(n);
        }
    }

    let (hour, min, sec) = time_part?;
    if date_nums.len() != 3 {
        return None;
    }

    let (year, month, day) = if date_nums[0] >= 2000 {
        (date_nums[0], date_nums[1], date_nums[2])
    } else if date_nums[2] >= 2000 {
        // DD.MM.YYYY (DE/FR/ES/RU) vs MM/DD/YYYY heuristic
        if date_nums[0] > 12 {
            (date_nums[2], date_nums[1], date_nums[0])
        } else if date_nums[1] > 12 {
            (date_nums[2], date_nums[0], date_nums[1])
        } else {
            // Default DD.MM.YYYY when dot-separated in raw text
            if raw.contains('.') {
                (date_nums[2], date_nums[1], date_nums[0])
            } else {
                (date_nums[2], date_nums[0], date_nums[1])
            }
        }
    } else {
        return None;
    };

    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }

    Some(format!(
        "{year:04}-{month:02}-{day:02} {hour:02}:{min:02}:{sec:02}"
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multilingual_timestamps() {
        assert_eq!(
            parse_localized_datetime("2026年5月1日 12:34:56"),
            Some("2026-05-01 12:34:56".to_string())
        );
        assert_eq!(
            parse_localized_datetime("2026年05月01日12:34:56"),
            Some("2026-05-01 12:34:56".to_string())
        );
        assert_eq!(
            parse_localized_datetime("2026년 5월 1일 09:05:01"),
            Some("2026-05-01 09:05:01".to_string())
        );
        assert_eq!(
            parse_localized_datetime("2026-05-01 12:34:56"),
            Some("2026-05-01 12:34:56".to_string())
        );
        assert_eq!(
            parse_localized_datetime("24.08.2026 18:22:10"),
            Some("2026-08-24 18:22:10".to_string())
        );
    }
}

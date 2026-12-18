//! German-first display helpers (parity with Electron `format.ts`).

pub fn format_duration(seconds: Option<f64>) -> String {
    let Some(seconds) = seconds.filter(|s| s.is_finite() && *s >= 0.0) else {
        return String::new();
    };
    let s = seconds.round() as u64;
    if s < 60 {
        return format!("{s}s");
    }
    let m = s / 60;
    let rem = s % 60;
    if rem == 0 {
        format!("{m}m")
    } else {
        format!("{m}m {rem}s")
    }
}

pub fn format_bytes(bytes: Option<u64>) -> String {
    let Some(bytes) = bytes.filter(|b| *b > 0) else {
        return String::new();
    };
    let units = ["B", "KB", "MB", "GB", "TB"];
    let mut value = bytes as f64;
    let mut unit = 0usize;
    while value >= 1024.0 && unit + 1 < units.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{} {}", bytes, units[unit])
    } else {
        let rounded = (value * 10.0).round() / 10.0;
        if (rounded - rounded.trunc()).abs() < f64::EPSILON {
            format!("{:.0} {}", rounded, units[unit])
        } else {
            format!("{rounded:.1} {}", units[unit]).replace('.', ",")
        }
    }
}

pub fn format_resolution(width: Option<u32>, height: Option<u32>) -> String {
    let (Some(w), Some(h)) = (width, height) else {
        return String::new();
    };
    if w == 0 || h == 0 {
        return String::new();
    }
    match (w, h) {
        (7680, 4320) => "8K".into(),
        (3840, 2160) => "UHD".into(),
        (3440, 1440) => "UWQHD".into(),
        (2560, 1440) => "WQHD".into(),
        (2560, 1080) => "UWFHD".into(),
        (1920, 1080) => "FHD".into(),
        (1280, 720) => "HD".into(),
        (854, 480) => "SD".into(),
        _ => format!("{w}×{h}"),
    }
}

pub fn format_date(iso: &str) -> String {
    // Keep it simple without chrono: show truncated ISO locally formatted-ish.
    // Prefer `YYYY-MM-DD HH:MM` from the stored timestamp.
    let trimmed = iso.trim();
    if trimmed.len() >= 16 && trimmed.as_bytes().get(10) == Some(&b'T') {
        let date = &trimmed[..10];
        let time = &trimmed[11..16];
        // Convert YYYY-MM-DD → DD. Mon. style-ish short form
        if let Some((_y, rest)) = date.split_once('-') {
            if let Some((m, d)) = rest.split_once('-') {
                let month = match m {
                    "01" => "Jan.",
                    "02" => "Feb.",
                    "03" => "Mär.",
                    "04" => "Apr.",
                    "05" => "Mai",
                    "06" => "Jun.",
                    "07" => "Jul.",
                    "08" => "Aug.",
                    "09" => "Sep.",
                    "10" => "Okt.",
                    "11" => "Nov.",
                    "12" => "Dez.",
                    _ => m,
                };
                let day = d.trim_start_matches('0');
                return format!("{day}. {month}, {time}");
            }
        }
        return format!("{date} {time}");
    }
    trimmed.to_string()
}

pub fn format_preset_label(seconds: u64) -> String {
    if seconds >= 60 && seconds % 60 == 0 {
        let m = seconds / 60;
        if m == 1 {
            "1 Min.".into()
        } else {
            format!("{m} Min.")
        }
    } else {
        format!("{seconds}s")
    }
}


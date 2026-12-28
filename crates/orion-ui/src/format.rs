//! Formatting utilities.

use std::time::Duration;

use console::{Alignment, measure_text_width, pad_str};

use super::theme;

const BYTES_PER_MB: f64 = 1024.0 * 1024.0;

pub fn to_mb(bytes: u64) -> f64 {
    bytes as f64 / BYTES_PER_MB
}

pub fn format_bytes(bytes: u64) -> String {
    if bytes < 100 * 1024 {
        return format!("{} KB", bytes.div_ceil(1024));
    }
    format!("{:.1} MB", to_mb(bytes))
}

pub fn format_duration(duration: Duration) -> String {
    format!("{:.1}s", duration.as_secs_f64())
}

/// Formats milliseconds like `1d 2h 3m 4s`, skipping the zero units
pub fn format_uptime(ms: u64) -> String {
    let seconds = ms / 1000;
    let (minutes, hours, days) = (seconds / 60, seconds / 3600, seconds / 86_400);

    let parts: Vec<String> = [(days, "d"), (hours % 24, "h"), (minutes % 60, "m"), (seconds % 60, "s")]
        .into_iter()
        .filter(|(value, _)| *value > 0)
        .map(|(value, unit)| format!("{value}{unit}"))
        .collect();

    if parts.is_empty() { "0s".to_string() } else { parts.join(" ") }
}

/// Aligns name and value pairs, one per line
pub fn fields(fields: &[(&str, String)]) -> String {
    let width = fields.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    let lines: Vec<_> =
        fields.iter().map(|(name, value)| format!("{}  {value}", theme::gray(format!("{name:<width$}")))).collect();
    lines.join("\n")
}

/// Aligns rows under their headers by displayed width
pub fn table<const N: usize>(headers: [&str; N], rows: &[[String; N]]) -> String {
    let widths: [usize; N] = std::array::from_fn(|i| {
        rows.iter().map(|row| measure_text_width(&row[i])).max().unwrap_or(0).max(headers[i].len())
    });
    let line = |cells: [&str; N]| {
        let cells: Vec<_> =
            cells.iter().zip(widths).map(|(cell, width)| pad_str(cell, width, Alignment::Left, None)).collect();
        cells.join("  ").trim_end().to_string()
    };

    let mut lines = vec![theme::gray(line(headers)).to_string()];
    lines.extend(rows.iter().map(|row| line(std::array::from_fn(|i| row[i].as_str()))));
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats() {
        assert_eq!(format_duration(Duration::from_millis(1234)), "1.2s");
        assert_eq!(format_duration(Duration::ZERO), "0.0s");
        assert_eq!(format_bytes(1_572_864), "1.5 MB");
        assert_eq!(format_bytes(700), "1 KB");
    }

    #[test]
    fn uptime() {
        assert_eq!(format_uptime(0), "0s");
        assert_eq!(format_uptime(59_000), "59s");
        assert_eq!(format_uptime(3_661_000), "1h 1m 1s");
        assert_eq!(format_uptime(90_061_000), "1d 1h 1m 1s");
    }

    #[test]
    fn tables_are_aligned() {
        let rows = [["a".to_string(), "é".to_string()], ["long".to_string(), "x".to_string()]];
        let table = table(["ID", "NAME"], &rows);
        let lines: Vec<_> = table.lines().map(console::strip_ansi_codes).collect();
        assert_eq!(lines, ["ID    NAME", "a     é", "long  x"]);
    }
}

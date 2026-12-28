use console::{Alignment, measure_text_width, pad_str, pad_str_with};

const PADDING: usize = 3;

/// Draws a titled box with centered lines and borders
pub fn boxed(title: &str, lines: &[String], paint: impl Fn(&str) -> String) -> String {
    let title = if title.is_empty() { String::new() } else { format!(" {title} ") };
    let content_width = lines.iter().map(|line| measure_text_width(line)).max().unwrap_or(0);
    let width = (content_width + PADDING * 2).max(measure_text_width(&title));

    let side = paint("│");
    let row = |text: &str| format!("{side}{}{side}", pad_str(text, width, Alignment::Center, None));

    let mut rows = vec![paint(&format!("┌{}┐", pad_str_with(&title, width, Alignment::Center, None, '─'))), row("")];
    rows.extend(lines.iter().map(|line| row(line)));
    rows.extend([row(""), paint(&format!("└{}┘", "─".repeat(width)))]);
    rows.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn draws_an_aligned_box() {
        let out = boxed("Warning", &["hello".into(), "hi".into()], |s| s.to_string());
        let expected =
            ["┌─ Warning ─┐", "│           │", "│   hello   │", "│    hi     │", "│           │", "└───────────┘"];
        assert_eq!(out.lines().collect::<Vec<_>>(), expected);
    }
}

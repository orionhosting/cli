use super::theme::{self, CROSS, INFO, TICK, TRIANGLE_DOWN, WARNING};

pub fn banner(version: &str) {
    eprintln!("{}\n", theme::magenta(format!("{TRIANGLE_DOWN} Orion CLI {version}")).for_stderr());
}

pub fn success(text: &str) {
    eprintln!("{} {}", theme::green(TICK).for_stderr(), highlight(text));
}

pub fn info(text: &str) {
    eprintln!("{} {}", theme::blue(INFO).for_stderr(), highlight(text));
}

pub fn warning(text: &str) {
    eprintln!("{} {}", theme::yellow(WARNING).for_stderr(), highlight(text));
}

pub fn error(text: &str) {
    eprintln!("{} {}", theme::red(CROSS).for_stderr(), theme::red(text).bold().for_stderr());
}

/// What caused the error above
pub fn reason(text: &str) {
    eprintln!("  {}", theme::gray(text).for_stderr());
}

/// A line that comes from the server
pub fn quoted(line: &str) {
    eprintln!("  {} {line}", theme::gray("│").for_stderr());
}

pub fn detail(text: &str) {
    eprintln!("  {}", highlight(text));
}

pub fn field(name: &str, value: &str) {
    eprintln!("  {}  {}", theme::gray(format!("{name:<5}")).for_stderr(), highlight(value));
}

pub fn update_available(current: &str, latest: &str, command: &str) {
    eprintln!();
    info(&format!("Update available: {current} → {latest}"));
    detail(&format!("Run `{command}`"));
}

/// Colors the parts between backticks
fn highlight(text: &str) -> String {
    text.split('`')
        .enumerate()
        .map(|(i, part)| if i % 2 == 1 { theme::magenta(part).for_stderr().to_string() } else { part.to_string() })
        .collect()
}

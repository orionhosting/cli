use std::{
    fmt::{Display, Write},
    time::Duration,
};

use console::StyledObject;
use indicatif::{ProgressBar, ProgressDrawTarget, ProgressState, ProgressStyle};

use super::{
    format::{format_bytes, format_duration},
    theme::{self, CROSS, TICK},
};

const DOTS: &[&str] = &["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

const TICK_INTERVAL: Duration = Duration::from_millis(80);

pub struct Spinner(ProgressBar);

#[derive(Clone)]
pub struct SpinnerHandle(ProgressBar);

impl SpinnerHandle {
    /// Shows a progress bar next to the text (from the first call)
    pub fn set_progress(&self, done: u64, total: u64) {
        if self.0.length() != Some(total) {
            self.0.set_length(total);
            self.0.set_style(bar_style());
        }
        self.0.set_position(done);
    }
}

fn style(template: &str) -> ProgressStyle {
    ProgressStyle::with_template(template).expect("valid template").tick_strings(&[DOTS, &["⠋"]].concat())
}

fn bar_style() -> ProgressStyle {
    style("{spinner:.cyan} {msg} [{bar:25}] {info}").progress_chars("=> ").with_key(
        "info",
        |state: &ProgressState, out: &mut dyn Write| {
            let (done, total) = (state.pos(), state.len().unwrap_or(0));
            let mut info = format!("{} / {}", format_bytes(done), format_bytes(total));
            if done < total {
                let speed = format_bytes(state.per_sec() as u64);
                let _ = write!(info, "  {speed}/s  {}s left", state.eta().as_secs());
            }
            let _ = write!(out, "{}", theme::gray(info).for_stderr());
        },
    )
}

fn timed_style() -> ProgressStyle {
    style("{spinner:.cyan} {msg} {time}").with_key("time", |state: &ProgressState, out: &mut dyn Write| {
        let time = format!("({})", format_duration(state.elapsed()));
        let _ = write!(out, "{}", theme::gray(time).for_stderr());
    })
}

impl Spinner {
    /// Start the spinner.
    pub fn start(text: impl Into<String>) -> Self {
        Self::with_style(style("{spinner:.cyan} {msg}"), text)
    }

    /// Spinner that also shows the elapsed time
    pub fn start_timed(text: impl Into<String>) -> Self {
        Self::with_style(timed_style(), text)
    }

    fn with_style(style: ProgressStyle, text: impl Into<String>) -> Self {
        let bar = ProgressBar::with_draw_target(None, ProgressDrawTarget::stderr());
        bar.set_style(style);
        bar.set_message(text.into());
        bar.enable_steady_tick(TICK_INTERVAL);
        Self(bar)
    }

    /// Handle to report progress from elsewhere
    pub fn handle(&self) -> SpinnerHandle {
        SpinnerHandle(self.0.clone())
    }

    pub fn set_text(&self, text: impl Into<String>) {
        self.0.set_message(text.into());
    }

    /// Clears the spinner without a final line, like dropping it
    pub fn stop(self) {}

    pub fn succeed(self, text: impl Display) {
        self.finish(theme::green(TICK), text);
    }

    pub fn fail(self, text: impl Display) {
        self.finish(theme::red(CROSS), text);
    }

    /// Replaces the spinner with a final line
    fn finish(self, symbol: StyledObject<&str>, text: impl Display) {
        drop(self);
        eprintln!("{} {text}", symbol.for_stderr());
    }
}

impl Drop for Spinner {
    fn drop(&mut self) {
        self.0.finish_and_clear();
    }
}

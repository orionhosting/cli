//! The CLI theme

use std::fmt::Display;

use console::{StyledObject, style};

pub const TICK: &str = "✔";
pub const CROSS: &str = "✖";
pub const WARNING: &str = "▲";
pub const INFO: &str = "ℹ";
pub const TRIANGLE_DOWN: &str = "▼";

/// Turns the colors off globally, for `--no-color` and `NO_COLOR`.
pub fn disable_colors() {
    console::set_colors_enabled(false);
    console::set_colors_enabled_stderr(false);
    inquire::set_global_render_config(inquire::ui::RenderConfig::empty());
}

pub fn gray<D: Display>(d: D) -> StyledObject<D> {
    style(d).black().bright()
}
pub fn magenta<D: Display>(d: D) -> StyledObject<D> {
    style(d).magenta()
}
pub fn blue<D: Display>(d: D) -> StyledObject<D> {
    style(d).blue()
}
pub fn green<D: Display>(d: D) -> StyledObject<D> {
    style(d).green()
}
pub fn yellow<D: Display>(d: D) -> StyledObject<D> {
    style(d).yellow()
}
pub fn red<D: Display>(d: D) -> StyledObject<D> {
    style(d).red()
}
pub fn bold<D: Display>(d: D) -> StyledObject<D> {
    style(d).bold()
}

use serde::Serialize;

use super::{messages, output::Output};

#[derive(Serialize)]
struct Link<'a> {
    url: &'a str,
}

/// Opens the URL in the browser, and always prints it
pub fn open(output: Output, url: &str, what: &str) {
    // Dont open if --json
    if !output.is_json() {
        match open::that(url) {
            Ok(()) => messages::success(&format!("Opened {what} in your browser")),
            Err(err) => {
                tracing::debug!(%err, "failed to open the browser");
                messages::warning("Could not open your browser, use this link instead");
            }
        }
    }

    output.show(&Link { url }, || url.to_string());
}

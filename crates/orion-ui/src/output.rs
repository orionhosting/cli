use std::io::{self, Write};

use serde::Serialize;

use super::messages;

#[derive(Debug, Clone, Copy)]
pub struct Output {
    json: bool,
}

impl Output {
    pub fn new(json: bool) -> Self {
        Self { json }
    }

    pub fn is_json(self) -> bool {
        self.json
    }

    /// Prints the data as JSON, or else the text
    pub fn show(self, data: &impl Serialize, text: impl FnOnce() -> String) {
        if self.json {
            self.json(data);
        } else {
            print(&text());
        }
    }

    /// Prints the data as JSON, or else a success message
    pub fn done(self, data: &impl Serialize, message: &str) {
        if self.json {
            self.json(data);
        } else {
            messages::success(message);
        }
    }

    pub fn json(self, data: &impl Serialize) {
        print(&serde_json::to_string_pretty(data).expect("serializable output"));
    }

    /// Writes one line of a stream, returning the error if the pipe is closed
    pub fn line(self, data: &impl Serialize, text: &str) -> io::Result<()> {
        let mut stdout = io::stdout().lock();
        if self.json { writeln!(stdout, "{}", serde_json::to_string(data)?) } else { writeln!(stdout, "{text}") }
    }
}

// println! panics when the pipe is closed (orion list | head -1)
fn print(text: &str) {
    let _ = writeln!(io::stdout().lock(), "{text}");
}

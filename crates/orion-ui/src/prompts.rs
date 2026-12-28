use std::fmt::{self, Display};

use inquire::{Confirm, InquireError, Password, PasswordDisplayMode, Select, validator::Validation};

use super::theme;

const PAGE_SIZE: usize = 10;

#[derive(Debug, thiserror::Error)]
pub enum PromptError {
    #[error("canceled by the user")]
    Canceled,
    #[error("an interactive terminal is needed")]
    NotInteractive,
    #[error(transparent)]
    Other(InquireError),
}

impl From<InquireError> for PromptError {
    fn from(err: InquireError) -> Self {
        match err {
            InquireError::OperationCanceled | InquireError::OperationInterrupted => Self::Canceled,
            InquireError::NotTTY => Self::NotInteractive,
            err => Self::Other(err),
        }
    }
}

/// Asks for a secret, until `validate` accepts it
pub fn password<E: Display>(
    message: &str,
    validate: impl Fn(&str) -> Result<(), E> + Clone + 'static,
) -> Result<String, PromptError> {
    let secret = Password::new(message)
        .with_display_mode(PasswordDisplayMode::Masked)
        .without_confirmation()
        .with_validator(move |value: &str| {
            Ok(match validate(value) {
                Ok(()) => Validation::Valid,
                Err(err) => Validation::Invalid(err.to_string().into()),
            })
        })
        .prompt()?;
    Ok(secret)
}

/// A value to choose, and how to show it
pub struct Choice<T> {
    pub value: T,
    pub name: String,
    pub description: Option<String>,
}

impl<T> Display for Choice<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", theme::bold(theme::gray(&self.name)))?;
        match self.description.as_deref() {
            Some(description) if !description.is_empty() => write!(f, "  {}", theme::gray(description)),
            _ => Ok(()),
        }
    }
}

/// Asks to choose one of the values
pub fn select<T>(message: &str, choices: Vec<Choice<T>>) -> Result<T, PromptError> {
    Ok(Select::new(message, choices).with_page_size(PAGE_SIZE).prompt()?.value)
}

/// Asks a confirmation message.
pub fn confirm(message: &str) -> Result<bool, PromptError> {
    Ok(Confirm::new(message).with_default(true).prompt()?)
}

// The README is the crate documentation, so its usage example runs as a doc test.
#![doc = include_str!("../README.md")]
#![warn(missing_docs)]

use std::fmt;

mod analyze;
mod cli;
mod json;
mod money;
mod prices;
mod report;

pub use cli::{Outcome, read_file, run};

/// Why a run failed. Every variant has a stable machine-readable [`Error::code`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The command line is wrong.
    Usage(String),
    /// The plan is not valid JSON.
    Json(String),
    /// The price table is malformed.
    Prices(String),
    /// The JSON is not a Terraform plan.
    Plan(String),
    /// An input is larger than the size limit.
    TooLarge,
    /// A file could not be read.
    Io(String),
}

impl Error {
    /// Stable machine-readable code of the error.
    #[must_use]
    pub fn code(&self) -> &'static str {
        match self {
            Self::Usage(_) => "usage",
            Self::Json(_) => "json",
            Self::Prices(_) => "prices",
            Self::Plan(_) => "plan",
            Self::TooLarge => "too_large",
            Self::Io(_) => "io",
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message: &str = match self {
            Self::Usage(t) | Self::Json(t) | Self::Prices(t) | Self::Plan(t) | Self::Io(t) => t,
            Self::TooLarge => "input exceeds the size limit",
        };
        let short: String = message.chars().take(200).collect();
        f.write_str(&short)
    }
}

impl std::error::Error for Error {}

#[cfg(test)]
mod tests {
    use super::Error;

    #[test]
    fn codes_are_stable() {
        assert_eq!(Error::Usage(String::new()).code(), "usage");
        assert_eq!(Error::Json(String::new()).code(), "json");
        assert_eq!(Error::Prices(String::new()).code(), "prices");
        assert_eq!(Error::Plan(String::new()).code(), "plan");
        assert_eq!(Error::TooLarge.code(), "too_large");
        assert_eq!(Error::Io(String::new()).code(), "io");
    }

    #[test]
    fn messages_are_truncated() {
        let long = Error::Json("x".repeat(500)).to_string();
        assert_eq!(long.chars().count(), 200);
        assert_eq!(Error::TooLarge.to_string(), "input exceeds the size limit");
    }
}

//! Station's own `Error` and `Result`.
//!
//! What the kernel reports when a declaration is wrong or a file cannot be
//! read, in place of `loco_rs::{Error, Result}`. A host adapter turns it into
//! the host's own error where the host expects one: for Loco, `From<Error> for
//! loco_rs::Error` in `adapters::loco`.
//!
//! This is the error of setting the panel up (`Station::mount` and the checks
//! behind it). Errors while serving a request are
//! `adapters::http::error::Error`, which knows how to become an HTTP response;
//! the kernel knows neither.

use std::fmt;

/// Why the panel could not be set up.
#[derive(Debug)]
pub enum Error {
    /// A declaration is wrong; the text says which and why.
    Message(String),
    /// A file or folder the panel needs could not be read.
    Io(std::io::Error),
}

/// `Result` with Station's [`Error`].
pub type Result<T, E = Error> = std::result::Result<T, E>;

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Message(message) => f.write_str(message),
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Message(_) => None,
            Self::Io(error) => Some(error),
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_message_reads_as_itself() {
        let error = Error::Message("admin station: `path` must start with `/`".into());
        assert_eq!(
            error.to_string(),
            "admin station: `path` must start with `/`"
        );
    }

    #[test]
    fn an_io_error_keeps_its_cause() {
        let error = Error::from(std::io::Error::other("no such folder"));
        assert!(matches!(error, Error::Io(_)));
        assert_eq!(error.to_string(), "no such folder");
        assert!(std::error::Error::source(&error).is_some());
    }
}

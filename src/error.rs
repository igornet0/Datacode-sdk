//! Error type used by the safe SDK layer.
//!
//! The SDK never panics for user-facing failures. Functions return [`Error`],
//! and a module can convert it to a VM error with [`Error::throw`] or
//! [`Error::code`]. Panics that do escape a native callback are caught by the
//! trampoline and reported as [`DatacodeError::Panic`].

use std::ffi::CString;
use std::fmt;

use crate::abi::{AbiValue, DatacodeError, VmContext};

/// Result alias used throughout the SDK.
pub type Result<T> = std::result::Result<T, Error>;

/// An SDK-level error with a stable mapping to [`DatacodeError`].
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// A raw VM context pointer was null.
    NullContext,
    /// A string contained an interior NUL byte and cannot cross the C ABI.
    InteriorNul {
        /// Human-readable description of the affected value.
        what: &'static str,
    },
    /// A required argument was not supplied.
    MissingArgument {
        /// Zero-based argument index.
        index: usize,
        /// Expected DataCode type.
        expected: &'static str,
    },
    /// An argument had the wrong type.
    TypeMismatch {
        /// Zero-based argument index.
        index: usize,
        /// Expected DataCode type.
        expected: &'static str,
        /// Actual type name (see [`AbiValue::tag_name`]).
        actual: &'static str,
    },
    /// A string argument was not valid UTF-8.
    InvalidUtf8 {
        /// Zero-based argument index.
        index: usize,
    },
    /// A domain-level validation failure raised by module code.
    InvalidValue {
        /// Diagnostic message.
        message: String,
    },
    /// A JSON return value could not be encoded.
    InvalidJson {
        /// Diagnostic message.
        message: String,
    },
}

impl Error {
    /// VM error code that best represents this error.
    #[must_use]
    pub fn code(&self) -> DatacodeError {
        match self {
            Self::NullContext | Self::InvalidJson { .. } | Self::InvalidValue { .. } => {
                DatacodeError::ValueError
            }
            Self::InteriorNul { .. } => DatacodeError::ValueError,
            Self::MissingArgument { .. } | Self::TypeMismatch { .. } | Self::InvalidUtf8 { .. } => {
                DatacodeError::TypeError
            }
        }
    }

    /// Report this error to the VM. The message is copied by the VM.
    ///
    /// If the message itself cannot be represented as a C string (it contains
    /// an interior NUL), a generic message is reported instead.
    pub fn throw(&self, ctx: &VmContext) {
        let c = CString::new(self.to_string()).unwrap_or_else(|_| {
            CString::new("datacode_sdk: error message contained an interior NUL")
                .expect("static message has no NUL")
        });
        (ctx.throw_error)(self.code(), c.as_ptr());
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NullContext => f.write_str("null VM context"),
            Self::InteriorNul { what } => {
                write!(f, "{what} contains an interior NUL byte")
            }
            Self::MissingArgument { index, expected } => {
                write!(f, "missing argument {index}: expected {expected}")
            }
            Self::TypeMismatch {
                index,
                expected,
                actual,
            } => write!(f, "argument {index} has type {actual}, expected {expected}"),
            Self::InvalidUtf8 { index } => {
                write!(f, "argument {index} is not valid UTF-8")
            }
            Self::InvalidValue { message } => f.write_str(message),
            Self::InvalidJson { message } => write!(f, "invalid JSON: {message}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<Error> for DatacodeError {
    fn from(value: Error) -> Self {
        value.code()
    }
}

/// Return the human-readable type name of an [`AbiValue`].
#[must_use]
pub fn value_kind(value: &AbiValue) -> &'static str {
    value.tag_name()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_codes_are_predictable() {
        assert_eq!(Error::NullContext.code(), DatacodeError::ValueError);
        assert_eq!(
            Error::MissingArgument {
                index: 0,
                expected: "int"
            }
            .code(),
            DatacodeError::TypeError
        );
        assert_eq!(
            Error::InvalidValue {
                message: "bad".into()
            }
            .code(),
            DatacodeError::ValueError
        );
    }

    #[test]
    fn display_includes_index_and_types() {
        let e = Error::TypeMismatch {
            index: 2,
            expected: "str",
            actual: "Int",
        };
        assert_eq!(e.to_string(), "argument 2 has type Int, expected str");
    }
}

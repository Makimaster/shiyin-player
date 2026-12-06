use serde::ser::{Serialize, SerializeStruct, Serializer};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Invalid input: {0}")]
    InvalidInput(String),
    #[error("Not found: {0}")]
    NotFound(String),
    #[error("Permission denied: {0}")]
    PermissionDenied(String),
    #[error("I/O error: {0}")]
    Io(#[source] std::io::Error),
    #[error("Internal error: {0}")]
    Internal(String),
}

impl From<std::io::Error> for AppError {
    fn from(error: std::io::Error) -> Self {
        use std::io::ErrorKind;

        match error.kind() {
            ErrorKind::NotFound => Self::NotFound(error.to_string()),
            ErrorKind::PermissionDenied => Self::PermissionDenied(error.to_string()),
            _ => Self::Io(error),
        }
    }
}

impl AppError {
    fn code(&self) -> &'static str {
        match self {
            Self::InvalidInput(_) => "INVALID_INPUT",
            Self::NotFound(_) => "NOT_FOUND",
            Self::PermissionDenied(_) => "PERMISSION_DENIED",
            Self::Io(_) => "IO",
            Self::Internal(_) => "INTERNAL",
        }
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut error = serializer.serialize_struct("AppError", 2)?;
        error.serialize_field("code", self.code())?;
        error.serialize_field("message", &self.to_string())?;
        error.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serializes_stable_ipc_codes_and_messages() {
        let cases = [
            (AppError::InvalidInput("bad value".into()), "INVALID_INPUT"),
            (AppError::NotFound("missing file".into()), "NOT_FOUND"),
            (
                AppError::PermissionDenied("denied".into()),
                "PERMISSION_DENIED",
            ),
            (AppError::Io(std::io::Error::other("disk error")), "IO"),
            (AppError::Internal("startup failed".into()), "INTERNAL"),
        ];

        for (error, code) in cases {
            assert_eq!(
                serde_json::to_value(&error).unwrap(),
                serde_json::json!({ "code": code, "message": error.to_string() })
            );
        }
    }
}

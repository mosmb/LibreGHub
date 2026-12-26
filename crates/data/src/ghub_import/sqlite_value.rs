//! Decoded SQLite 3 record column value.

/// A typed value extracted from a SQLite 3 table record.
#[derive(Debug, Clone, PartialEq)]
pub enum SqliteValue {
    /// SQL `NULL`.
    Null,
    /// Signed 64-bit integer.
    Integer(i64),
    /// IEEE 754 64-bit floating-point number.
    Float(f64),
    /// UTF-8 text string.
    Text(String),
    /// Raw byte blob.
    Blob(Vec<u8>),
}

impl SqliteValue {
    /// Returns the text slice when this value is [`SqliteValue::Text`].
    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(s) => Some(s.as_str()),
            _ => None,
        }
    }

    /// Returns the integer value when this value is [`SqliteValue::Integer`].
    #[must_use]
    pub fn as_i64(&self) -> Option<i64> {
        match self {
            Self::Integer(v) => Some(*v),
            _ => None,
        }
    }

    /// Consumes this value into raw payload bytes when it is text or blob.
    #[must_use]
    pub fn into_payload_bytes(self) -> Option<Vec<u8>> {
        match self {
            Self::Text(s) => Some(s.into_bytes()),
            Self::Blob(b) => Some(b),
            _ => None,
        }
    }
}

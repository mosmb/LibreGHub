//! Minimal pure-Rust JSON parser for profile and backup files.

use domain::DomainError;

use crate::JsonValue;

const MAX_DEPTH: usize = 64;

/// Parses a UTF-8 JSON document into a [`JsonValue`].
pub fn parse_json(input: &str) -> Result<JsonValue, DomainError> {
    let mut parser = Parser {
        bytes: input.as_bytes(),
        pos: 0,
    };
    let value = parser.parse_value(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() {
        return Err(DomainError::Storage(format!(
            "unexpected trailing JSON content at byte {}",
            parser.pos
        )));
    }
    Ok(value)
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while let Some(&b) = self.bytes.get(self.pos) {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn expect(&mut self, expected: u8) -> Result<(), DomainError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            other => Err(DomainError::Storage(format!(
                "expected '{}' at byte {}, got {:?}",
                expected as char, self.pos, other
            ))),
        }
    }

    fn parse_value(&mut self, depth: usize) -> Result<JsonValue, DomainError> {
        if depth > MAX_DEPTH {
            return Err(DomainError::Storage("JSON nesting depth exceeded".into()));
        }
        self.skip_ws();
        match self.peek() {
            Some(b'{') => self.parse_object(depth + 1),
            Some(b'[') => self.parse_array(depth + 1),
            Some(b'"') => self.parse_string().map(JsonValue::String),
            Some(b't') => {
                self.consume_literal(b"true")?;
                Ok(JsonValue::Bool(true))
            }
            Some(b'f') => {
                self.consume_literal(b"false")?;
                Ok(JsonValue::Bool(false))
            }
            Some(b'n') => {
                self.consume_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            Some(b'-' | b'0'..=b'9') => self.parse_number(),
            other => Err(DomainError::Storage(format!(
                "unexpected JSON token {:?} at byte {}",
                other, self.pos
            ))),
        }
    }

    fn consume_literal(&mut self, lit: &[u8]) -> Result<(), DomainError> {
        let end = self.pos + lit.len();
        if self.bytes.get(self.pos..end) == Some(lit) {
            self.pos = end;
            Ok(())
        } else {
            Err(DomainError::Storage(format!(
                "invalid JSON literal at byte {}",
                self.pos
            )))
        }
    }

    fn parse_number(&mut self) -> Result<JsonValue, DomainError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        match self.peek() {
            Some(b'0') => {
                self.pos += 1;
                if matches!(self.peek(), Some(b'0'..=b'9')) {
                    return Err(DomainError::Storage(format!(
                        "leading zero in JSON number at byte {start}"
                    )));
                }
            }
            Some(b'1'..=b'9') => {
                while let Some(b'0'..=b'9') = self.peek() {
                    self.pos += 1;
                }
            }
            _ => {
                return Err(DomainError::Storage(format!(
                    "invalid number at byte {start}"
                )));
            }
        }

        let mut is_float = false;
        if self.peek() == Some(b'.') {
            is_float = true;
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == frac_start {
                return Err(DomainError::Storage(format!(
                    "missing fractional digits in number at byte {start}"
                )));
            }
        }

        if matches!(self.peek(), Some(b'e' | b'E')) {
            is_float = true;
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b'0'..=b'9') = self.peek() {
                self.pos += 1;
            }
            if self.pos == exp_start {
                return Err(DomainError::Storage(format!(
                    "missing exponent digits in number at byte {start}"
                )));
            }
        }

        let slice = std::str::from_utf8(&self.bytes[start..self.pos])
            .map_err(|_| DomainError::Storage("invalid UTF-8 in number".into()))?;
        if !is_float {
            if let Ok(int_val) = slice.parse::<i64>() {
                return Ok(JsonValue::Int(int_val));
            }
        }
        let float_val = slice
            .parse::<f64>()
            .map_err(|_| DomainError::Storage(format!("number out of range: {slice}")))?;
        if !float_val.is_finite() {
            return Err(DomainError::Storage(format!(
                "non-finite JSON number: {slice}"
            )));
        }
        Ok(JsonValue::Float(float_val))
    }

    fn parse_hex4(&mut self) -> Result<u16, DomainError> {
        let end = self.pos + 4;
        let hex_bytes = self
            .bytes
            .get(self.pos..end)
            .ok_or_else(|| DomainError::Storage("short unicode escape".into()))?;
        let hex = std::str::from_utf8(hex_bytes)
            .map_err(|_| DomainError::Storage("invalid unicode escape".into()))?;
        let code = u16::from_str_radix(hex, 16)
            .map_err(|_| DomainError::Storage("invalid unicode hex".into()))?;
        self.pos = end;
        Ok(code)
    }

    fn parse_unicode_escape(&mut self) -> Result<char, DomainError> {
        let code = self.parse_hex4()?;
        if (0xD800..=0xDBFF).contains(&code) {
            if self.bytes.get(self.pos..self.pos + 2) != Some(b"\\u") {
                return Err(DomainError::Storage(
                    "unpaired high UTF-16 surrogate in JSON string".into(),
                ));
            }
            self.pos += 2;
            let low = self.parse_hex4()?;
            if !(0xDC00..=0xDFFF).contains(&low) {
                return Err(DomainError::Storage(
                    "invalid low UTF-16 surrogate in JSON string".into(),
                ));
            }
            let scalar = 0x1_0000 + (((u32::from(code - 0xD800)) << 10) | u32::from(low - 0xDC00));
            return char::from_u32(scalar)
                .ok_or_else(|| DomainError::Storage("invalid surrogate unicode scalar".into()));
        }
        if (0xDC00..=0xDFFF).contains(&code) {
            return Err(DomainError::Storage(
                "unpaired low UTF-16 surrogate in JSON string".into(),
            ));
        }
        char::from_u32(u32::from(code))
            .ok_or_else(|| DomainError::Storage("invalid unicode scalar".into()))
    }

    fn parse_string(&mut self) -> Result<String, DomainError> {
        self.expect(b'"')?;
        let mut out = String::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self
                        .peek()
                        .ok_or_else(|| DomainError::Storage("unterminated escape".into()))?;
                    self.pos += 1;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{0008}'),
                        b'f' => out.push('\u{000C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let ch = self.parse_unicode_escape()?;
                            out.push(ch);
                        }
                        other => {
                            return Err(DomainError::Storage(format!(
                                "unsupported escape '\\{}'",
                                other as char
                            )))
                        }
                    }
                }
                other if other < 0x20 => {
                    return Err(DomainError::Storage(format!(
                        "unescaped control character 0x{other:02X} in JSON string"
                    )));
                }
                other => {
                    // Preserve multi-byte UTF-8 sequences verbatim.
                    if other < 0x80 {
                        out.push(other as char);
                    } else {
                        let start = self.pos - 1;
                        let width = if other & 0b1110_0000 == 0b1100_0000 {
                            2
                        } else if other & 0b1111_0000 == 0b1110_0000 {
                            3
                        } else if other & 0b1111_1000 == 0b1111_0000 {
                            4
                        } else {
                            return Err(DomainError::Storage("invalid UTF-8 lead byte".into()));
                        };
                        let end = start + width;
                        let slice = self.bytes.get(start..end).ok_or_else(|| {
                            DomainError::Storage("truncated UTF-8 sequence".into())
                        })?;
                        let s = std::str::from_utf8(slice)
                            .map_err(|_| DomainError::Storage("invalid UTF-8 in string".into()))?;
                        out.push_str(s);
                        self.pos = end;
                    }
                }
            }
        }
        Err(DomainError::Storage("unterminated JSON string".into()))
    }

    fn parse_array(&mut self, depth: usize) -> Result<JsonValue, DomainError> {
        self.expect(b'[')?;
        let mut items = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(JsonValue::Array(items));
        }
        loop {
            items.push(self.parse_value(depth)?);
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b']') => {
                    self.pos += 1;
                    return Ok(JsonValue::Array(items));
                }
                other => {
                    return Err(DomainError::Storage(format!(
                        "expected ',' or ']' in array at byte {}, got {:?}",
                        self.pos, other
                    )))
                }
            }
        }
    }

    fn parse_object(&mut self, depth: usize) -> Result<JsonValue, DomainError> {
        self.expect(b'{')?;
        let mut entries = Vec::new();
        self.skip_ws();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(JsonValue::Object(entries));
        }
        loop {
            self.skip_ws();
            let key = self.parse_string()?;
            self.skip_ws();
            self.expect(b':')?;
            let value = self.parse_value(depth)?;
            entries.push((key, value));
            self.skip_ws();
            match self.peek() {
                Some(b',') => self.pos += 1,
                Some(b'}') => {
                    self.pos += 1;
                    return Ok(JsonValue::Object(entries));
                }
                other => {
                    return Err(DomainError::Storage(format!(
                        "expected ',' or '}}' in object at byte {}, got {:?}",
                        self.pos, other
                    )))
                }
            }
        }
    }
}

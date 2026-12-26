//! SQLite `CREATE TABLE` column-order parser for locating target columns without hardcoding indices.

use domain::DomainError;

/// Finds the zero-based column index matching `target_column` (ASCII case-insensitive).
pub fn parse_column_index(create_sql: &str, target_column: &str) -> Result<usize, DomainError> {
    let body = extract_column_list_body(create_sql)?;
    let entries = split_top_level_commas(body);
    let mut column_index = 0usize;

    for entry in entries {
        let trimmed = strip_leading_ws_and_comments(entry);
        if trimmed.is_empty() {
            continue;
        }
        let (name, was_quoted) = read_first_identifier(trimmed)?;
        if !was_quoted && is_table_constraint_keyword(&name) {
            continue;
        }
        if name.eq_ignore_ascii_case(target_column) {
            return Ok(column_index);
        }
        column_index += 1;
    }

    Err(DomainError::Storage(format!(
        "column '{target_column}' not found in CREATE TABLE definition"
    )))
}

fn extract_column_list_body(sql: &str) -> Result<&str, DomainError> {
    let bytes = sql.as_bytes();
    let mut i = 0;
    let mut open_idx = None;
    let mut depth = 0usize;

    while i < bytes.len() {
        let b = bytes[i];
        if let Some(next) = skip_comment(bytes, i) {
            i = next;
            continue;
        }
        if let Some(next) = skip_quoted(bytes, i) {
            i = next;
            continue;
        }
        if b == b'(' {
            if depth == 0 {
                open_idx = Some(i + 1);
            }
            depth += 1;
        } else if b == b')' && depth > 0 {
            depth -= 1;
            if depth == 0 {
                let start = open_idx
                    .ok_or_else(|| DomainError::Storage("malformed CREATE TABLE SQL".into()))?;
                return Ok(&sql[start..i]);
            }
        }
        i += 1;
    }

    Err(DomainError::Storage(
        "CREATE TABLE definition missing balanced column parentheses".into(),
    ))
}

fn split_top_level_commas(body: &str) -> Vec<&str> {
    let bytes = body.as_bytes();
    let mut parts = Vec::new();
    let mut start = 0usize;
    let mut i = 0usize;
    let mut depth = 0usize;

    while i < bytes.len() {
        if let Some(next) = skip_comment(bytes, i) {
            i = next;
            continue;
        }
        if let Some(next) = skip_quoted(bytes, i) {
            i = next;
            continue;
        }
        match bytes[i] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            b',' if depth == 0 => {
                parts.push(&body[start..i]);
                start = i + 1;
            }
            _ => {}
        }
        i += 1;
    }
    if start <= body.len() {
        parts.push(&body[start..]);
    }
    parts
}

fn skip_comment(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes.get(i..i + 2) == Some(b"--") {
        let mut pos = i + 2;
        while pos < bytes.len() && bytes[pos] != b'\n' {
            pos += 1;
        }
        return Some(pos);
    }
    if bytes.get(i..i + 2) == Some(b"/*") {
        let mut pos = i + 2;
        while pos + 1 < bytes.len() {
            if bytes[pos] == b'*' && bytes[pos + 1] == b'/' {
                return Some(pos + 2);
            }
            pos += 1;
        }
        return Some(bytes.len());
    }
    None
}

fn skip_quoted(bytes: &[u8], i: usize) -> Option<usize> {
    let quote = *bytes.get(i)?;
    let close = match quote {
        b'\'' | b'"' | b'`' => quote,
        b'[' => b']',
        _ => return None,
    };
    let mut pos = i + 1;
    while pos < bytes.len() {
        if bytes[pos] == close {
            if close != b']' && bytes.get(pos + 1) == Some(&close) {
                pos += 2;
                continue;
            }
            return Some(pos + 1);
        }
        pos += 1;
    }
    Some(bytes.len())
}

fn strip_leading_ws_and_comments(mut s: &str) -> &str {
    loop {
        s = s.trim_start();
        if let Some(next) = skip_comment(s.as_bytes(), 0) {
            s = &s[next..];
        } else {
            return s;
        }
    }
}

fn read_first_identifier(s: &str) -> Result<(String, bool), DomainError> {
    let first =
        s.as_bytes().first().copied().ok_or_else(|| {
            DomainError::Storage("empty column definition in CREATE TABLE".into())
        })?;
    if matches!(first, b'"' | b'`' | b'\'' | b'[') {
        let close = if first == b'[' { b']' } else { first };
        let bytes = s.as_bytes();
        let mut out = Vec::new();
        let mut pos = 1usize;
        while pos < bytes.len() {
            if bytes[pos] == close {
                if close != b']' && bytes.get(pos + 1) == Some(&close) {
                    out.push(close);
                    pos += 2;
                    continue;
                }
                let text = String::from_utf8(out).map_err(|_| {
                    DomainError::Storage("invalid UTF-8 in quoted column name".into())
                })?;
                return Ok((text, true));
            }
            out.push(bytes[pos]);
            pos += 1;
        }
        return Err(DomainError::Storage(
            "unterminated quoted column name in CREATE TABLE".into(),
        ));
    }

    let bytes = s.as_bytes();
    let mut end = 0usize;
    while end < bytes.len() {
        let ch = bytes[end];
        if ch.is_ascii_whitespace()
            || matches!(ch, b'(' | b',')
            || matches!(bytes.get(end..end + 2), Some(b"--" | b"/*"))
        {
            break;
        }
        end += 1;
    }
    let name = &s[..end];
    if name.is_empty() {
        return Err(DomainError::Storage(
            "missing column identifier in CREATE TABLE".into(),
        ));
    }
    Ok((name.to_string(), false))
}

fn is_table_constraint_keyword(token: &str) -> bool {
    token.eq_ignore_ascii_case("CONSTRAINT")
        || token.eq_ignore_ascii_case("PRIMARY")
        || token.eq_ignore_ascii_case("UNIQUE")
        || token.eq_ignore_ascii_case("CHECK")
        || token.eq_ignore_ascii_case("FOREIGN")
}

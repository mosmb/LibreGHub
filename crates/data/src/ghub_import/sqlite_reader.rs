//! Strictly read-only pure-Rust SQLite 3 reader for extracting `DATA.FILE` blobs.

use std::collections::HashSet;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use domain::DomainError;

use crate::ghub_import::sqlite_schema::parse_column_index;
use crate::ghub_import::sqlite_value::SqliteValue;

const SQLITE_MAGIC: &[u8; 16] = b"SQLite format 3\0";
const PAGE_1_HEADER_OFFSET: usize = 100;
const TABLE_INTERIOR_PAGE: u8 = 0x05;
const TABLE_LEAF_PAGE: u8 = 0x0D;
const MAX_BTREE_DEPTH: usize = 64;
const MAX_OVERFLOW_HOPS: usize = 131_072;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;
const MAX_TOTAL_PAYLOAD_BYTES: usize = 64 * 1024 * 1024;
const MIN_USABLE_PAGE_SIZE: usize = 480;

/// Single row extracted from the SQLite `DATA` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DataRow {
    /// SQLite table rowid (used to identify the newest snapshot row).
    pub rowid: i64,
    /// Raw bytes stored in the `FILE` column (`TEXT` or `BLOB`).
    pub payload: Vec<u8>,
}

/// Opens `path` strictly read-only (`File::open`) and reads all non-null `DATA.FILE` rows.
pub fn read_data_rows(path: &Path) -> Result<Vec<DataRow>, DomainError> {
    let file = File::open(path).map_err(|err| {
        DomainError::Storage(format!(
            "failed to open SQLite file '{}': {err}",
            path.display()
        ))
    })?;
    let mut reader = SqliteFileReader::new(file)?;

    let (root_page, create_sql) = find_data_table(&mut reader)?;
    let file_col_idx = parse_column_index(&create_sql, "FILE")?;

    let mut visited = HashSet::new();
    let mut rows = Vec::new();
    traverse_table_btree(&mut reader, root_page, 0, &mut visited, |rowid, payload| {
        let cols = decode_record(&payload)?;
        if let Some(value) = cols.into_iter().nth(file_col_idx) {
            if let Some(bytes) = value.into_payload_bytes() {
                rows.push(DataRow {
                    rowid,
                    payload: bytes,
                });
            }
        }
        Ok(())
    })?;

    Ok(rows)
}

fn find_data_table(reader: &mut SqliteFileReader) -> Result<(u32, String), DomainError> {
    let mut visited = HashSet::new();
    let mut found: Option<(u32, String)> = None;

    traverse_table_btree(reader, 1, 0, &mut visited, |_rowid, payload| {
        if found.is_some() {
            return Ok(());
        }
        let cols = decode_record(&payload)?;
        if cols.len() < 5 {
            return Ok(());
        }
        let obj_type = cols[0].as_str().unwrap_or("");
        let name = cols[1].as_str().unwrap_or("");
        let tbl_name = cols[2].as_str().unwrap_or("");
        if obj_type.eq_ignore_ascii_case("table")
            && (name.eq_ignore_ascii_case("DATA") || tbl_name.eq_ignore_ascii_case("DATA"))
        {
            let root_raw = cols[3].as_i64().ok_or_else(|| {
                DomainError::Storage("DATA table schema entry has non-integer rootpage".into())
            })?;
            let root_page = u32::try_from(root_raw).map_err(|_| {
                DomainError::Storage(format!("invalid DATA rootpage value: {root_raw}"))
            })?;
            if root_page < 2 {
                return Err(DomainError::Storage(format!(
                    "DATA table has invalid rootpage {root_page} (expected >= 2)"
                )));
            }
            let sql = cols[4].as_str().ok_or_else(|| {
                DomainError::Storage("DATA table schema entry is missing SQL text".into())
            })?;
            found = Some((root_page, sql.to_string()));
        }
        Ok(())
    })?;

    found.ok_or_else(|| DomainError::Storage("table 'DATA' not found in SQLite schema".into()))
}

struct SqliteFileReader {
    file: File,
    file_len: u64,
    page_size: usize,
    usable_size: usize,
    visited_overflow: HashSet<u32>,
    total_payload_bytes: u64,
    max_total_payload_bytes: u64,
}

impl SqliteFileReader {
    fn new(mut file: File) -> Result<Self, DomainError> {
        let file_len = file
            .metadata()
            .map_err(|err| DomainError::Storage(format!("failed to stat SQLite file: {err}")))?
            .len();
        if file_len < PAGE_1_HEADER_OFFSET as u64 {
            return Err(DomainError::Storage(
                "file is too small to be a valid SQLite 3 database".into(),
            ));
        }

        let mut header = [0u8; PAGE_1_HEADER_OFFSET];
        file.seek(SeekFrom::Start(0))
            .map_err(|err| DomainError::Storage(format!("seek header failed: {err}")))?;
        file.read_exact(&mut header)
            .map_err(|err| DomainError::Storage(format!("read header failed: {err}")))?;

        if &header[0..16] != SQLITE_MAGIC {
            return Err(DomainError::Storage(
                "file does not start with SQLite 3 magic header".into(),
            ));
        }

        let raw_page_size = u16::from_be_bytes([header[16], header[17]]);
        let page_size = if raw_page_size == 1 {
            65_536usize
        } else {
            let size = usize::from(raw_page_size);
            if !(512..=32_768).contains(&size) || !size.is_power_of_two() {
                return Err(DomainError::Storage(format!(
                    "invalid SQLite page size: {size}"
                )));
            }
            size
        };

        let reserved = usize::from(header[20]);
        let usable_size = page_size.checked_sub(reserved).ok_or_else(|| {
            DomainError::Storage("SQLite reserved space exceeds page size".into())
        })?;
        if usable_size < MIN_USABLE_PAGE_SIZE {
            return Err(DomainError::Storage(format!(
                "invalid SQLite usable page size: {usable_size}"
            )));
        }

        let text_encoding = u32::from_be_bytes([header[56], header[57], header[58], header[59]]);
        if text_encoding != 0 && text_encoding != 1 {
            return Err(DomainError::Storage(format!(
                "unsupported SQLite text encoding {text_encoding} (expected UTF-8)"
            )));
        }

        if file_len < page_size as u64 {
            return Err(DomainError::Storage(
                "SQLite database file is truncated before completing page 1".into(),
            ));
        }

        let max_total_payload_bytes = (MAX_TOTAL_PAYLOAD_BYTES as u64).min(file_len);
        Ok(Self {
            file,
            file_len,
            page_size,
            usable_size,
            visited_overflow: HashSet::new(),
            total_payload_bytes: 0,
            max_total_payload_bytes,
        })
    }

    fn read_page(&mut self, page_no: u32) -> Result<Vec<u8>, DomainError> {
        if page_no == 0 {
            return Err(DomainError::Storage("invalid SQLite page number 0".into()));
        }
        let offset = u64::from(page_no - 1)
            .checked_mul(self.page_size as u64)
            .ok_or_else(|| DomainError::Storage("SQLite page offset overflow".into()))?;
        let end = offset
            .checked_add(self.page_size as u64)
            .ok_or_else(|| DomainError::Storage("SQLite page end offset overflow".into()))?;
        if end > self.file_len {
            return Err(DomainError::Storage(format!(
                "SQLite page {page_no} exceeds file length (truncated database)"
            )));
        }

        self.file
            .seek(SeekFrom::Start(offset))
            .map_err(|err| DomainError::Storage(format!("seek page {page_no} failed: {err}")))?;
        let mut buf = vec![0u8; self.page_size];
        self.file
            .read_exact(&mut buf)
            .map_err(|err| DomainError::Storage(format!("read page {page_no} failed: {err}")))?;
        Ok(buf)
    }

    fn assemble_payload(
        &mut self,
        local_bytes: &[u8],
        total_size: usize,
        mut next_overflow_page: u32,
    ) -> Result<Vec<u8>, DomainError> {
        if total_size > MAX_PAYLOAD_BYTES {
            return Err(DomainError::Storage(format!(
                "SQLite payload size {total_size} exceeds safety cap {MAX_PAYLOAD_BYTES}"
            )));
        }
        if total_size as u64 > self.file_len {
            return Err(DomainError::Storage(format!(
                "SQLite payload size {total_size} exceeds file length {}",
                self.file_len
            )));
        }
        let next_total = self
            .total_payload_bytes
            .checked_add(total_size as u64)
            .ok_or_else(|| {
                DomainError::Storage("cumulative SQLite payload size overflow".into())
            })?;
        if next_total > self.max_total_payload_bytes {
            return Err(DomainError::Storage(format!(
                "cumulative SQLite payload size {next_total} exceeds safety cap {}",
                self.max_total_payload_bytes
            )));
        }
        if local_bytes.len() > total_size {
            return Err(DomainError::Storage(
                "SQLite local payload exceeds declared payload size".into(),
            ));
        }

        self.total_payload_bytes = next_total;
        let mut payload = Vec::with_capacity(total_size);
        payload.extend_from_slice(local_bytes);

        let chunk_capacity = self.usable_size.checked_sub(4).ok_or_else(|| {
            DomainError::Storage("usable page size too small for overflow page".into())
        })?;
        let mut hops = 0usize;

        while payload.len() < total_size {
            if next_overflow_page == 0 {
                return Err(DomainError::Storage(
                    "SQLite overflow chain terminated before full payload was read".into(),
                ));
            }
            if hops >= MAX_OVERFLOW_HOPS {
                return Err(DomainError::Storage(
                    "SQLite overflow chain exceeded maximum hop limit".into(),
                ));
            }
            if !self.visited_overflow.insert(next_overflow_page) {
                return Err(DomainError::Storage(format!(
                    "cyclic or shared SQLite overflow page pointer detected at page {next_overflow_page}"
                )));
            }
            hops += 1;

            let ovf_page = self.read_page(next_overflow_page)?;
            let ovf_usable = ovf_page
                .get(..self.usable_size)
                .ok_or_else(|| DomainError::Storage("truncated SQLite overflow page".into()))?;
            let next_ptr = read_u32_be(ovf_usable, 0)?;
            let remaining = total_size - payload.len();
            let take = remaining.min(chunk_capacity);
            let data_end = 4usize
                .checked_add(take)
                .ok_or_else(|| DomainError::Storage("overflow slice bounds overflow".into()))?;
            let chunk = ovf_usable
                .get(4..data_end)
                .ok_or_else(|| DomainError::Storage("truncated SQLite overflow page".into()))?;
            payload.extend_from_slice(chunk);
            next_overflow_page = next_ptr;
        }

        Ok(payload)
    }
}

fn traverse_table_btree<F>(
    reader: &mut SqliteFileReader,
    page_no: u32,
    depth: usize,
    visited: &mut HashSet<u32>,
    mut on_row: F,
) -> Result<(), DomainError>
where
    F: FnMut(i64, Vec<u8>) -> Result<(), DomainError>,
{
    traverse_table_btree_inner(reader, page_no, depth, visited, &mut on_row)
}

fn traverse_table_btree_inner<F>(
    reader: &mut SqliteFileReader,
    page_no: u32,
    depth: usize,
    visited: &mut HashSet<u32>,
    on_row: &mut F,
) -> Result<(), DomainError>
where
    F: FnMut(i64, Vec<u8>) -> Result<(), DomainError>,
{
    if depth > MAX_BTREE_DEPTH {
        return Err(DomainError::Storage(
            "SQLite B-tree nesting depth exceeded safety limit".into(),
        ));
    }
    if !visited.insert(page_no) {
        return Err(DomainError::Storage(format!(
            "cyclic SQLite B-tree page pointer detected at page {page_no}"
        )));
    }

    let page = reader.read_page(page_no)?;
    let usable = reader.usable_size;
    let usable_slice = page
        .get(..usable)
        .ok_or_else(|| DomainError::Storage("usable page slice out of bounds".into()))?;
    let hdr_offset = if page_no == 1 {
        PAGE_1_HEADER_OFFSET
    } else {
        0
    };
    let page_type = *usable_slice
        .get(hdr_offset)
        .ok_or_else(|| DomainError::Storage("truncated B-tree page header".into()))?;
    let cell_count = usize::from(read_u16_be(usable_slice, hdr_offset + 3)?);

    match page_type {
        TABLE_INTERIOR_PAGE => {
            let right_child = read_u32_be(usable_slice, hdr_offset + 8)?;
            let ptr_array_start = hdr_offset + 12;
            let ptr_array_end = ptr_array_start
                .checked_add(cell_count.saturating_mul(2))
                .ok_or_else(|| DomainError::Storage("cell pointer array overflow".into()))?;
            if ptr_array_end > usable {
                return Err(DomainError::Storage(
                    "interior B-tree cell pointer array exceeds page bounds".into(),
                ));
            }
            let mut seen_offsets = HashSet::with_capacity(cell_count);
            for i in 0..cell_count {
                let cell_offset = usize::from(read_u16_be(usable_slice, ptr_array_start + i * 2)?);
                if cell_offset < ptr_array_end || cell_offset >= usable {
                    return Err(DomainError::Storage(
                        "interior B-tree cell offset out of usable page bounds".into(),
                    ));
                }
                if !seen_offsets.insert(cell_offset) {
                    return Err(DomainError::Storage(format!(
                        "duplicate interior B-tree cell offset {cell_offset} on page {page_no}"
                    )));
                }
                let child_page = read_u32_be(usable_slice, cell_offset)?;
                traverse_table_btree_inner(reader, child_page, depth + 1, visited, on_row)?;
            }
            traverse_table_btree_inner(reader, right_child, depth + 1, visited, on_row)?;
            Ok(())
        }
        TABLE_LEAF_PAGE => {
            let ptr_array_start = hdr_offset + 8;
            let ptr_array_end = ptr_array_start
                .checked_add(cell_count.saturating_mul(2))
                .ok_or_else(|| DomainError::Storage("cell pointer array overflow".into()))?;
            if ptr_array_end > usable {
                return Err(DomainError::Storage(
                    "leaf B-tree cell pointer array exceeds page bounds".into(),
                ));
            }
            let mut seen_offsets = HashSet::with_capacity(cell_count);
            for i in 0..cell_count {
                let cell_offset = usize::from(read_u16_be(usable_slice, ptr_array_start + i * 2)?);
                if cell_offset < ptr_array_end || cell_offset >= usable {
                    return Err(DomainError::Storage(
                        "leaf B-tree cell offset out of usable page bounds".into(),
                    ));
                }
                if !seen_offsets.insert(cell_offset) {
                    return Err(DomainError::Storage(format!(
                        "duplicate leaf B-tree cell offset {cell_offset} on page {page_no}"
                    )));
                }
                let (rowid, payload) = read_leaf_cell(reader, usable_slice, cell_offset)?;
                on_row(rowid, payload)?;
            }
            Ok(())
        }
        other => Err(DomainError::Storage(format!(
            "unsupported SQLite B-tree page type 0x{other:02X} on page {page_no}"
        ))),
    }
}

fn read_leaf_cell(
    reader: &mut SqliteFileReader,
    usable_page: &[u8],
    offset: usize,
) -> Result<(i64, Vec<u8>), DomainError> {
    let (payload_len_u64, len_size) = read_varint(usable_page, offset)?;
    let total_size = usize::try_from(payload_len_u64).map_err(|_| {
        DomainError::Storage("SQLite payload length exceeds platform address space".into())
    })?;
    if total_size > MAX_PAYLOAD_BYTES {
        return Err(DomainError::Storage(format!(
            "SQLite payload size {total_size} exceeds safety cap {MAX_PAYLOAD_BYTES}"
        )));
    }

    let rowid_offset = offset
        .checked_add(len_size)
        .ok_or_else(|| DomainError::Storage("leaf cell offset overflow".into()))?;
    let (rowid_u64, rowid_size) = read_varint(usable_page, rowid_offset)?;
    let rowid = rowid_u64 as i64;

    let payload_start = rowid_offset
        .checked_add(rowid_size)
        .ok_or_else(|| DomainError::Storage("leaf cell payload offset overflow".into()))?;

    let usable = usable_page.len();
    let max_local = usable - 35;
    let min_local = ((usable - 12) * 32 / 255) - 23;

    let (local_size, has_overflow) = if payload_len_u64 <= max_local as u64 {
        (total_size, false)
    } else {
        let m = min_local as u64;
        let k = m + ((payload_len_u64 - m) % (usable - 4) as u64);
        let local = if k <= max_local as u64 {
            k as usize
        } else {
            min_local
        };
        (local, true)
    };

    let local_end = payload_start
        .checked_add(local_size)
        .ok_or_else(|| DomainError::Storage("local payload end offset overflow".into()))?;
    let local_bytes = usable_page
        .get(payload_start..local_end)
        .ok_or_else(|| DomainError::Storage("truncated SQLite leaf cell payload".into()))?;

    let first_overflow = if has_overflow {
        read_u32_be(usable_page, local_end)?
    } else {
        0
    };

    let payload = reader.assemble_payload(local_bytes, total_size, first_overflow)?;
    Ok((rowid, payload))
}

fn decode_record(payload: &[u8]) -> Result<Vec<SqliteValue>, DomainError> {
    if payload.is_empty() {
        return Ok(Vec::new());
    }
    let (hdr_len_u64, hdr_varint_len) = read_varint(payload, 0)?;
    let header_len = usize::try_from(hdr_len_u64)
        .map_err(|_| DomainError::Storage("SQLite record header size overflow".into()))?;
    if header_len < hdr_varint_len || header_len > payload.len() {
        return Err(DomainError::Storage(
            "invalid SQLite record header length".into(),
        ));
    }

    let mut serial_types = Vec::new();
    let mut hdr_pos = hdr_varint_len;
    while hdr_pos < header_len {
        let (st, n) = read_varint(payload, hdr_pos)?;
        hdr_pos = hdr_pos
            .checked_add(n)
            .ok_or_else(|| DomainError::Storage("record header cursor overflow".into()))?;
        if hdr_pos > header_len {
            return Err(DomainError::Storage(
                "SQLite serial type varint overruns record header".into(),
            ));
        }
        serial_types.push(st);
    }

    let mut values = Vec::with_capacity(serial_types.len());
    let mut data_pos = header_len;
    for st in serial_types {
        let (value, size) = decode_serial_value(payload, data_pos, st)?;
        data_pos = data_pos
            .checked_add(size)
            .ok_or_else(|| DomainError::Storage("record body cursor overflow".into()))?;
        values.push(value);
    }
    Ok(values)
}

fn decode_serial_value(
    payload: &[u8],
    offset: usize,
    serial_type: u64,
) -> Result<(SqliteValue, usize), DomainError> {
    match serial_type {
        0 => Ok((SqliteValue::Null, 0)),
        1 => {
            let b = *payload
                .get(offset)
                .ok_or_else(|| DomainError::Storage("truncated 1-byte SQLite integer".into()))?;
            Ok((SqliteValue::Integer(i64::from(b as i8)), 1))
        }
        2 => {
            let slice = slice_checked(payload, offset, 2)?;
            Ok((
                SqliteValue::Integer(i64::from(i16::from_be_bytes([slice[0], slice[1]]))),
                2,
            ))
        }
        3 => {
            let slice = slice_checked(payload, offset, 3)?;
            let raw =
                (i64::from(slice[0]) << 16) | (i64::from(slice[1]) << 8) | i64::from(slice[2]);
            let val = if (slice[0] & 0x80) != 0 {
                raw - (1i64 << 24)
            } else {
                raw
            };
            Ok((SqliteValue::Integer(val), 3))
        }
        4 => {
            let slice = slice_checked(payload, offset, 4)?;
            let val = i32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]);
            Ok((SqliteValue::Integer(i64::from(val)), 4))
        }
        5 => {
            let slice = slice_checked(payload, offset, 6)?;
            let mut raw = 0i64;
            for &b in slice {
                raw = (raw << 8) | i64::from(b);
            }
            let val = if (slice[0] & 0x80) != 0 {
                raw - (1i64 << 48)
            } else {
                raw
            };
            Ok((SqliteValue::Integer(val), 6))
        }
        6 => {
            let slice = slice_checked(payload, offset, 8)?;
            let val = i64::from_be_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]);
            Ok((SqliteValue::Integer(val), 8))
        }
        7 => {
            let slice = slice_checked(payload, offset, 8)?;
            let val = f64::from_be_bytes([
                slice[0], slice[1], slice[2], slice[3], slice[4], slice[5], slice[6], slice[7],
            ]);
            Ok((SqliteValue::Float(val), 8))
        }
        8 => Ok((SqliteValue::Integer(0), 0)),
        9 => Ok((SqliteValue::Integer(1), 0)),
        10 | 11 => Err(DomainError::Storage(format!(
            "unsupported reserved SQLite serial type {serial_type}"
        ))),
        n if n % 2 == 0 => {
            let size = usize::try_from((n - 12) / 2)
                .map_err(|_| DomainError::Storage("SQLite BLOB length overflow".into()))?;
            let slice = slice_checked(payload, offset, size)?;
            Ok((SqliteValue::Blob(slice.to_vec()), size))
        }
        n => {
            let size = usize::try_from((n - 13) / 2)
                .map_err(|_| DomainError::Storage("SQLite TEXT length overflow".into()))?;
            let slice = slice_checked(payload, offset, size)?;
            let text = std::str::from_utf8(slice)
                .map_err(|_| DomainError::Storage("invalid UTF-8 in SQLite TEXT column".into()))?;
            Ok((SqliteValue::Text(text.to_string()), size))
        }
    }
}

fn slice_checked(buf: &[u8], offset: usize, len: usize) -> Result<&[u8], DomainError> {
    let end = offset
        .checked_add(len)
        .ok_or_else(|| DomainError::Storage("SQLite slice offset overflow".into()))?;
    buf.get(offset..end)
        .ok_or_else(|| DomainError::Storage("truncated SQLite record field".into()))
}

fn read_varint(buf: &[u8], offset: usize) -> Result<(u64, usize), DomainError> {
    let mut value = 0u64;
    for i in 0..9 {
        let idx = offset
            .checked_add(i)
            .ok_or_else(|| DomainError::Storage("varint offset overflow".into()))?;
        let byte = *buf
            .get(idx)
            .ok_or_else(|| DomainError::Storage("truncated SQLite varint".into()))?;
        if i == 8 {
            value = (value << 8) | u64::from(byte);
            return Ok((value, 9));
        }
        value = (value << 7) | u64::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return Ok((value, i + 1));
        }
    }
    Err(DomainError::Storage("invalid SQLite varint".into()))
}

fn read_u16_be(buf: &[u8], offset: usize) -> Result<u16, DomainError> {
    let slice = slice_checked(buf, offset, 2)?;
    Ok(u16::from_be_bytes([slice[0], slice[1]]))
}

fn read_u32_be(buf: &[u8], offset: usize) -> Result<u32, DomainError> {
    let slice = slice_checked(buf, offset, 4)?;
    Ok(u32::from_be_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

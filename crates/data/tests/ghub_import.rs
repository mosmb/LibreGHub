//! Integration tests for the pure-Rust read-only G HUB `settings.db` importer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use data::ghub_import::device_matcher::match_ghub_device;
use data::ghub_import::sqlite_reader::read_data_rows;
use data::ghub_import::sqlite_schema::parse_column_index;
use data::{import_settings_db, import_settings_json, parse_json, JsonValue};
use domain::{
    ButtonAction, DeviceKind, DomainError, ImportWarningCode, LightingEffect, PollingRate, RgbColor,
};

static TEST_SEQ: AtomicU64 = AtomicU64::new(0);

fn unique_temp_dir(label: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let seq = TEST_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("libreghub-ghub-import-{label}-{nanos}-{seq}"));
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn sqlite3_bin() -> &'static str {
    if Path::new("/usr/bin/sqlite3").is_file() {
        "/usr/bin/sqlite3"
    } else {
        "sqlite3"
    }
}

fn run_sqlite(db_path: &Path, sql: &str) {
    let status = Command::new(sqlite3_bin())
        .arg(db_path)
        .arg(sql)
        .status()
        .expect("failed to invoke system sqlite3");
    assert!(status.success(), "sqlite3 failed for {db_path:?}: {sql}");
}

fn to_hex(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    for b in bytes {
        out.push_str(&format!("{b:02X}"));
    }
    out
}

fn realistic_ghub_json() -> String {
    r##"{
  "version": 1.2,
  "profiles": {
    "profiles": [
      {
        "id": "p-mouse-1",
        "name": "FPS Main",
        "activeForApplication": true,
        "deviceModel": "g_pro_x_wireless",
        "assignments": [
          { "cardId": "c-ptr-1" },
          { "cardId": "c-assign-1" }
        ]
      },
      {
        "id": "p-kb-1",
        "name": "Work & Play",
        "activeForApplication": true,
        "deviceModel": "g915x_lightspeed_tkl"
      },
      {
        "id": "p-hs-1",
        "name": "Voice Chat",
        "activeForApplication": true,
        "deviceModel": "pro_x_headset",
        "assignments": [
          { "cardId": "c-bv-1" }
        ]
      }
    ]
  },
  "cards": {
    "cards": [
      {
        "id": "c-ptr-1",
        "attribute": "POINTER",
        "name": "DPI",
        "pointerSettings": {
          "dpiTable": {
            "levels": [400, 800, 1600, 3200],
            "activeDpi": 800
          },
          "reportRate": 1000.0
        }
      },
      {
        "id": "c-assign-1",
        "attribute": "ASSIGNMENTS",
        "assignments": [
          {
            "slotId": "mouse_button_4",
            "diverted": true,
            "action": { "type": "KEY_COMBO", "modifiers": 2, "usage": 6 }
          },
          {
            "slotId": "dpi_cycle",
            "action": "DPI_CYCLE"
          }
        ]
      },
      {
        "id": "c-light-1",
        "profileId": "p-kb-1",
        "attribute": "LIGHTING",
        "lightingSettings": {
          "zoneId": 1,
          "effect": "BREATHING",
          "color": { "hex": "#00B8FC" },
          "brightness": 0.75,
          "rate": 1500
        }
      },
      {
        "id": "c-bv-1",
        "attribute": "BLUE_VOICE",
        "name": "Blue VO!CE"
      },
      {
        "id": "c-dts-1",
        "attribute": "DTS",
        "name": "DTS Headphone:X 2.0"
      },
      {
        "id": "c-mystery-1",
        "attribute": "FUTURE_UNKNOWN_WIDGET",
        "name": "Unknown"
      }
    ]
  }
}"##
    .to_string()
}

#[test]
fn imports_single_page_real_sqlite3_db_with_blob_and_stays_read_only() {
    let dir = unique_temp_dir("single-page-blob");
    let db_path = dir.join("settings.db");
    let json = realistic_ghub_json();
    let sql = format!(
        "CREATE TABLE DATA (_id INTEGER PRIMARY KEY, _date_created DATETIME, FILE BLOB); \
         INSERT INTO DATA (_id, _date_created, FILE) VALUES (1, '2026-12-26', X'{}');",
        to_hex(json.as_bytes())
    );
    run_sqlite(&db_path, &sql);
    let before = fs::read(&db_path).expect("read db before import");

    let report = import_settings_db(&db_path).expect("import single-page db");
    let after = fs::read(&db_path).expect("read db after import");
    assert_eq!(before, after, "import must not modify settings.db");
    assert!(!dir.join("settings.db-wal").exists());
    assert!(!dir.join("settings.db-shm").exists());
    assert!(!dir.join("settings.db-journal").exists());

    assert!(!report.wal_detected);
    assert_eq!(report.profiles.len(), 3);
    assert_eq!(report.skipped_count, 3); // BLUE_VOICE + DTS + FUTURE_UNKNOWN_WIDGET

    let mouse = &report.profiles[0];
    assert_eq!(mouse.device_id, "g-pro-x-lightspeed");
    assert_eq!(mouse.device_kind, Some(DeviceKind::Mouse));
    assert_eq!(mouse.profile.name, "FPS Main");
    assert_eq!(mouse.profile.slot, 0);
    assert_eq!(mouse.profile.polling_rate, Some(PollingRate::Hz1000));
    let dpi = mouse.profile.dpi.as_ref().expect("mouse dpi");
    assert_eq!(dpi.active_stage, 1);
    assert_eq!(dpi.stages.len(), 4);
    assert_eq!(dpi.stages[1].x, 800);
    assert_eq!(mouse.profile.button_mappings.len(), 2);
    assert_eq!(
        mouse.profile.button_mappings[0].action,
        ButtonAction::KeyCombo {
            modifiers: 2,
            usage: 6
        }
    );
    assert_eq!(
        mouse.profile.button_mappings[1].action,
        ButtonAction::DpiCycle
    );

    let kb = &report.profiles[1];
    assert_eq!(kb.device_id, "g915-x-lightspeed-tkl");
    assert_eq!(kb.device_kind, Some(DeviceKind::Keyboard));
    assert_eq!(kb.profile.lighting.len(), 1);
    assert_eq!(kb.profile.lighting[0].brightness, 75);
    assert_eq!(
        kb.profile.lighting[0].effect,
        LightingEffect::Breathing {
            color: RgbColor::new(0, 184, 252),
            period_ms: 1500
        }
    );

    let hs = &report.profiles[2];
    assert_eq!(hs.device_id, "g-pro-x-headset");
    assert_eq!(hs.device_kind, Some(DeviceKind::Headset));

    let unsupported_warnings = report
        .warnings
        .iter()
        .filter(|w| w.code == ImportWarningCode::UnsupportedFeatureCard)
        .count();
    assert_eq!(unsupported_warnings, 3);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn imports_large_json_spanning_multiple_overflow_pages() {
    let dir = unique_temp_dir("overflow-pages");
    let db_path = dir.join("settings.db");

    // Construct a realistic > 28 KB JSON document (7+ overflow pages at 4096-byte page size).
    let mut extra_cards = String::new();
    for i in 0..220 {
        if i > 0 {
            extra_cards.push(',');
        }
        extra_cards.push_str(&format!(
            r##"{{"id":"note-{i}","attribute":"LIGHTING","lightingSettings":{{"zoneId":0,"effect":"STATIC","color":"#112233","brightness":80,"padding":"abcdefghijklmnopqrstuvwxyz0123456789"}}}}"##
        ));
    }
    let json = format!(
        r#"{{"profiles":[{{"id":"p1","name":"Overflow Test","deviceModel":"pro_x_superlight","assignments":[{{"cardId":"c-dpi"}}]}}],"cards":[{{"id":"c-dpi","attribute":"POINTER","pointerSettings":{{"dpiTable":{{"levels":[800,1600],"activeDpi":1600}},"reportRate":4000}}}},{extra_cards}]}}"#
    );
    assert!(
        json.len() > 24_000,
        "fixture JSON must exceed 24 KB to force multiple overflow pages, got {}",
        json.len()
    );

    let sql = format!(
        "PRAGMA page_size = 4096; \
         CREATE TABLE DATA (_id INTEGER PRIMARY KEY, FILE BLOB); \
         INSERT INTO DATA (_id, FILE) VALUES (1, X'{}');",
        to_hex(json.as_bytes())
    );
    run_sqlite(&db_path, &sql);

    let rows = read_data_rows(&db_path).expect("read overflow rows");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].payload, json.as_bytes());

    let report = import_settings_db(&db_path).expect("import overflow db");
    assert_eq!(report.source_bytes, json.len());
    assert_eq!(report.profiles.len(), 1);
    assert_eq!(report.profiles[0].profile.name, "Overflow Test");
    assert_eq!(
        report.profiles[0].profile.polling_rate,
        Some(PollingRate::Hz4000)
    );
    assert_eq!(
        report.profiles[0]
            .profile
            .dpi
            .as_ref()
            .unwrap()
            .active_stage,
        1
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn traverses_interior_btree_multi_row_table_and_selects_latest_rowid() {
    let dir = unique_temp_dir("interior-btree");
    let db_path = dir.join("settings.db");

    // Small 512-byte page size + 24 rows guarantees an interior (0x05) root page + multiple leaves.
    let mut sql = String::from(
        "PRAGMA page_size = 512; \
         CREATE TABLE DATA (_id INTEGER PRIMARY KEY, FILE TEXT);",
    );
    for rowid in 1..=24 {
        let padding = "x".repeat(160);
        let doc = format!(
            r#"{{"profiles":[{{"id":"p-{rowid}","name":"Snap {rowid}","deviceModel":"pro_x_lightspeed"}}],"meta":"{padding}"}}"#
        );
        let escaped = doc.replace('\'', "''");
        sql.push_str(&format!(
            "INSERT INTO DATA (_id, FILE) VALUES ({rowid}, '{escaped}');"
        ));
    }
    run_sqlite(&db_path, &sql);

    // Confirm page 2 (DATA table root) really is an interior B-tree page (0x05).
    let raw_db = fs::read(&db_path).expect("read raw db");
    assert!(raw_db.len() > 512 * 4);
    assert_eq!(
        raw_db[512], 0x05,
        "expected DATA root page 2 to be an interior table B-tree page (0x05)"
    );

    let rows = read_data_rows(&db_path).expect("read all interior btree rows");
    assert_eq!(rows.len(), 24);
    assert_eq!(rows.first().unwrap().rowid, 1);
    assert_eq!(rows.last().unwrap().rowid, 24);

    let report = import_settings_db(&db_path).expect("import multi-row db");
    assert_eq!(report.profiles.len(), 1);
    assert_eq!(report.profiles[0].profile.name, "Snap 24");
    assert_eq!(report.skipped_count, 23);
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == ImportWarningCode::SkippedInvalidEntry));

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn handles_reordered_text_file_column_and_4096_8192_page_sizes() {
    for page_size in [4096u32, 8192u32] {
        let dir = unique_temp_dir(&format!("page-size-{page_size}"));
        let db_path = dir.join("settings.db");
        let doc = r#"{"profiles":[{"id":"p1","name":"Custom Schema","deviceModel":"g915_x_tkl"}]}"#;
        let sql = format!(
            "PRAGMA page_size = {page_size}; \
             CREATE TABLE \"data\" (meta TEXT DEFAULT 'a, b', extra INTEGER, [file] TEXT, CHECK (length(file) > 0), PRIMARY KEY (extra)); \
             INSERT INTO \"data\" (meta, extra, file) VALUES ('note', 7, '{doc}');"
        );
        run_sqlite(&db_path, &sql);

        let report = import_settings_db(&db_path).expect("import reordered TEXT column db");
        assert_eq!(report.profiles.len(), 1);
        assert_eq!(report.profiles[0].device_id, "g915-x-lightspeed-tkl");
        assert_eq!(report.profiles[0].profile.name, "Custom Schema");

        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn detects_sibling_wal_file_and_warns_without_modifying_it() {
    let dir = unique_temp_dir("wal-detect");
    let db_path = dir.join("settings.db");
    let wal_path = dir.join("settings.db-wal");

    let doc = r#"{"profiles":[{"id":"p1","name":"WAL Test","deviceModel":"pro_x_headset"}]}"#;
    let sql = format!(
        "CREATE TABLE DATA (_id INTEGER PRIMARY KEY, FILE TEXT); \
         INSERT INTO DATA (_id, FILE) VALUES (1, '{doc}');"
    );
    run_sqlite(&db_path, &sql);
    let wal_sentinel = b"simulated-wal-bytes";
    fs::write(&wal_path, wal_sentinel).expect("write sibling wal");

    let report = import_settings_db(&db_path).expect("import with wal");
    assert!(report.wal_detected);
    assert_eq!(report.profiles.len(), 1);
    assert_eq!(
        report.warnings.first().map(|w| w.code),
        Some(ImportWarningCode::WalSidecarPresent)
    );
    assert_eq!(fs::read(&wal_path).expect("read wal"), wal_sentinel);

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_corrupt_truncated_missing_table_and_cyclic_overflow_files() {
    let dir = unique_temp_dir("corrupt");

    // 1. Non-SQLite file
    let non_sqlite = dir.join("not.db");
    fs::write(
        &non_sqlite,
        b"this is definitely not a sqlite database file",
    )
    .unwrap();
    assert!(matches!(
        import_settings_db(&non_sqlite),
        Err(DomainError::Storage(_))
    ));

    // 2. Truncated header (< 100 bytes)
    let short_file = dir.join("short.db");
    fs::write(&short_file, b"SQLite format 3\0short").unwrap();
    assert!(matches!(
        import_settings_db(&short_file),
        Err(DomainError::Storage(_))
    ));

    // 3. Valid SQLite DB truncated before completing declared pages
    let valid_for_trunc = dir.join("valid_trunc.db");
    run_sqlite(
        &valid_for_trunc,
        "CREATE TABLE DATA (_id INTEGER PRIMARY KEY, FILE TEXT); INSERT INTO DATA VALUES (1, '{}');",
    );
    let mut bytes = fs::read(&valid_for_trunc).unwrap();
    bytes.truncate(150);
    let truncated = dir.join("truncated.db");
    fs::write(&truncated, bytes).unwrap();
    assert!(matches!(
        import_settings_db(&truncated),
        Err(DomainError::Storage(_))
    ));

    // 4. Missing DATA table
    let missing_tbl = dir.join("missing.db");
    run_sqlite(&missing_tbl, "CREATE TABLE OTHER (id INTEGER, body TEXT);");
    let err = import_settings_db(&missing_tbl).expect_err("missing DATA must fail");
    assert!(matches!(err, DomainError::Storage(msg) if msg.contains("DATA")));

    // 5. Cyclic overflow pointer in a real sqlite3-generated database
    let cyclic = dir.join("cyclic.db");
    let big_blob = format!(r#"{{"pad":"{}"}}"#, "Z".repeat(12_000));
    run_sqlite(
        &cyclic,
        &format!(
            "PRAGMA page_size = 4096; \
             CREATE TABLE DATA (_id INTEGER PRIMARY KEY, FILE BLOB); \
             INSERT INTO DATA (_id, FILE) VALUES (1, X'{}');",
            to_hex(big_blob.as_bytes())
        ),
    );
    let mut db_bytes = fs::read(&cyclic).unwrap();
    // Point overflow page 3's next pointer directly back to page 3 to force a cycle.
    // Page numbers are 1-indexed; offset for page 3 is 2 * 4096 = 8192.
    assert!(db_bytes.len() >= 4096 * 4);
    db_bytes[8192..8196].copy_from_slice(&3u32.to_be_bytes());
    fs::write(&cyclic, db_bytes).unwrap();
    let cyc_err = import_settings_db(&cyclic).expect_err("cyclic overflow must fail cleanly");
    assert!(
        matches!(&cyc_err, DomainError::Storage(msg) if msg.contains("cyclic")),
        "expected cyclic overflow error, got {cyc_err:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn parses_json_floats_and_handles_edge_cases_in_mapper() {
    let parsed = parse_json(r#"{"a": 1.5, "b": -2.25e2, "c": 1E+3}"#).expect("parse floats");
    assert_eq!(parsed.get("a"), Some(&JsonValue::Float(1.5)));
    assert_eq!(parsed.get("b"), Some(&JsonValue::Float(-225.0)));
    assert_eq!(parsed.get("c"), Some(&JsonValue::Float(1000.0)));
    assert!(parse_json("01").is_err());
    assert!(parse_json("1.").is_err());
    assert!(parse_json("1e+").is_err());

    let report = import_settings_json(
        r#"{
            "profiles": [
                {
                    "id": "p-unk",
                    "name": "Custom",
                    "deviceModel": "G999 Prototype Mouse",
                    "pointerSettings": {
                        "levels": [400, 800, 1200, 1600, 3200, 6400],
                        "reportRate": 333
                    }
                }
            ]
        }"#,
    )
    .expect("import json");
    assert_eq!(report.profiles.len(), 1);
    assert_eq!(report.profiles[0].device_id, "g999-prototype-mouse");
    assert_eq!(
        report.profiles[0]
            .profile
            .dpi
            .as_ref()
            .unwrap()
            .stages
            .len(),
        5
    );
    assert_eq!(report.profiles[0].profile.polling_rate, None);
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == ImportWarningCode::UnknownDeviceModel));
    assert!(report
        .warnings
        .iter()
        .any(|w| w.code == ImportWarningCode::InvalidProfileField));
}

#[test]
fn sqlite_schema_column_parser_handles_constraints_quotes_and_comments() {
    let sql = r#"CREATE TABLE data (
        "primary" INTEGER,
        amount DECIMAL(10, 2), /* comma (in comment) */
        -- line comment with FILE
        CHECK (length(amount) > 0),
        [FILE] BLOB,
        PRIMARY KEY ("primary")
    )"#;
    assert_eq!(parse_column_index(sql, "file").unwrap(), 2);
    assert!(parse_column_index("CREATE TABLE data (id INTEGER)", "FILE").is_err());

    let inline_block = "CREATE TABLE data (id INTEGER, FILE/*comment*/ BLOB)";
    assert_eq!(parse_column_index(inline_block, "FILE").unwrap(), 1);
    let inline_line = "CREATE TABLE data (id INTEGER, FILE--comment\nBLOB)";
    assert_eq!(parse_column_index(inline_line, "FILE").unwrap(), 1);
}

fn encode_varint(mut value: u64) -> Vec<u8> {
    let mut rev = vec![(value & 0x7F) as u8];
    value >>= 7;
    while value > 0 {
        rev.push(((value & 0x7F) as u8) | 0x80);
        value >>= 7;
    }
    rev.reverse();
    rev
}

fn decode_varint_test(buf: &[u8], offset: usize) -> (u64, usize) {
    let mut value = 0u64;
    for i in 0..9 {
        let byte = buf[offset + i];
        if i == 8 {
            value = (value << 8) | u64::from(byte);
            return (value, 9);
        }
        value = (value << 7) | u64::from(byte & 0x7F);
        if (byte & 0x80) == 0 {
            return (value, i + 1);
        }
    }
    panic!("invalid varint in test fixture");
}

fn leaf_cell_overflow_ptr_offset(page: &[u8], usable: usize, cell_offset: usize) -> usize {
    let (payload_len, len_sz) = decode_varint_test(page, cell_offset);
    let (_rowid, rowid_sz) = decode_varint_test(page, cell_offset + len_sz);
    let payload_start = cell_offset + len_sz + rowid_sz;
    let max_local = usable - 35;
    let min_local = ((usable - 12) * 32 / 255) - 23;
    assert!(
        payload_len > max_local as u64,
        "expected cell at {cell_offset} to overflow"
    );
    let m = min_local as u64;
    let k = m + ((payload_len - m) % (usable - 4) as u64);
    let local = if k <= max_local as u64 {
        k as usize
    } else {
        min_local
    };
    payload_start + local
}

#[test]
fn rejects_crafted_tiny_db_declaring_huge_payload_before_allocation() {
    let dir = unique_temp_dir("huge-payload");
    let db_path = dir.join("huge.db");
    run_sqlite(
        &db_path,
        "PRAGMA page_size = 512; \
         CREATE TABLE DATA (FILE BLOB); \
         INSERT INTO DATA (FILE) VALUES (X'010203');",
    );
    let mut bytes = fs::read(&db_path).expect("read db");
    assert_eq!(bytes.len(), 1024);

    // Rewrite page 2 cell pointer to offset 12 with declared payload length 64 MiB.
    let page2 = &mut bytes[512..1024];
    assert_eq!(page2[0], 0x0D);
    let cell_off = 12usize;
    page2[8..10].copy_from_slice(&(cell_off as u16).to_be_bytes());
    let mut cell = encode_varint(64 * 1024 * 1024);
    cell.extend_from_slice(&encode_varint(1)); // rowid = 1
    cell.resize(cell.len() + 256 + 4, 0); // local bytes + overflow ptr
    page2[cell_off..cell_off + cell.len()].copy_from_slice(&cell);
    fs::write(&db_path, bytes).expect("write crafted db");

    let err = import_settings_db(&db_path).expect_err("huge payload must be rejected");
    assert!(
        matches!(&err, DomainError::Storage(msg) if msg.contains("exceeds file length")),
        "expected file-length rejection, got {err:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_duplicate_cell_pointers_and_shared_overflow_pages() {
    let dir = unique_temp_dir("dup-cell-and-shared-ovf");

    // 1. Duplicate cell pointers on a leaf page (0x0D).
    let dup_db = dir.join("dup.db");
    run_sqlite(
        &dup_db,
        "PRAGMA page_size = 512; \
         CREATE TABLE DATA (FILE TEXT); \
         INSERT INTO DATA (FILE) VALUES ('{}');",
    );
    let mut dup_bytes = fs::read(&dup_db).expect("read dup db");
    let page2 = &mut dup_bytes[512..1024];
    assert_eq!(page2[0], 0x0D);
    page2[3..5].copy_from_slice(&2u16.to_be_bytes());
    let first_ptr = [page2[8], page2[9]];
    page2[10..12].copy_from_slice(&first_ptr);
    fs::write(&dup_db, dup_bytes).expect("write dup db");

    let err = import_settings_db(&dup_db).expect_err("duplicate cell pointer must fail");
    assert!(
        matches!(&err, DomainError::Storage(msg) if msg.contains("duplicate")),
        "expected duplicate cell offset error, got {err:?}"
    );

    // 2. Two cells sharing the same overflow page.
    let shared_db = dir.join("shared_ovf.db");
    let payload_a = format!(r#"{{"a":"{}"}}"#, "A".repeat(600));
    let payload_b = format!(r#"{{"b":"{}"}}"#, "B".repeat(600));
    run_sqlite(
        &shared_db,
        &format!(
            "PRAGMA page_size = 512; \
             CREATE TABLE DATA (FILE BLOB); \
             INSERT INTO DATA (FILE) VALUES (X'{}'); \
             INSERT INTO DATA (FILE) VALUES (X'{}');",
            to_hex(payload_a.as_bytes()),
            to_hex(payload_b.as_bytes())
        ),
    );
    let mut shared_bytes = fs::read(&shared_db).expect("read shared db");
    let usable = 512usize - usize::from(shared_bytes[20]);
    let p2 = &mut shared_bytes[512..1024];
    assert_eq!(p2[0], 0x0D);
    assert_eq!(u16::from_be_bytes([p2[3], p2[4]]), 2);
    let cell0_off = usize::from(u16::from_be_bytes([p2[8], p2[9]]));
    let cell1_off = usize::from(u16::from_be_bytes([p2[10], p2[11]]));
    let ovf0_pos = leaf_cell_overflow_ptr_offset(p2, usable, cell0_off);
    let ovf1_pos = leaf_cell_overflow_ptr_offset(p2, usable, cell1_off);
    let ovf0_page = [
        p2[ovf0_pos],
        p2[ovf0_pos + 1],
        p2[ovf0_pos + 2],
        p2[ovf0_pos + 3],
    ];
    assert_ne!(
        ovf0_page,
        [0, 0, 0, 0],
        "cell 0 must have a non-zero overflow page pointer"
    );
    p2[ovf1_pos..ovf1_pos + 4].copy_from_slice(&ovf0_page);
    fs::write(&shared_db, shared_bytes).expect("write shared overflow db");

    let shared_err = import_settings_db(&shared_db).expect_err("shared overflow page must fail");
    assert!(
        matches!(&shared_err, DomainError::Storage(msg) if msg.contains("cyclic or shared")),
        "expected cyclic or shared overflow error, got {shared_err:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_without_rowid_data_table() {
    let dir = unique_temp_dir("without-rowid");
    let db_path = dir.join("without_rowid.db");
    run_sqlite(
        &db_path,
        "CREATE TABLE DATA (k TEXT PRIMARY KEY, FILE BLOB) WITHOUT ROWID; \
         INSERT INTO DATA (k, FILE) VALUES ('latest', X'7B7D');",
    );

    let err = import_settings_db(&db_path).expect_err("WITHOUT ROWID table must be rejected");
    assert!(
        matches!(&err, DomainError::Storage(msg) if msg.contains("unsupported SQLite B-tree page type")),
        "expected unsupported page type error, got {err:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn rejects_interior_page_cell_crossing_usable_size_with_reserved_bytes() {
    let dir = unique_temp_dir("interior-reserved");
    let db_path = dir.join("interior_reserved.db");

    let mut sql = String::from(
        "PRAGMA page_size = 512; \
         CREATE TABLE DATA (_id INTEGER PRIMARY KEY, FILE TEXT);",
    );
    for rowid in 1..=24 {
        let padding = "x".repeat(160);
        let doc = format!(
            r#"{{"profiles":[{{"id":"p-{rowid}","name":"Snap {rowid}","deviceModel":"pro_x_lightspeed"}}],"meta":"{padding}"}}"#
        );
        let escaped = doc.replace('\'', "''");
        sql.push_str(&format!(
            "INSERT INTO DATA (_id, FILE) VALUES ({rowid}, '{escaped}');"
        ));
    }
    run_sqlite(&db_path, &sql);

    let mut db_bytes = fs::read(&db_path).expect("read db");
    assert_eq!(db_bytes[512], 0x05, "expected interior page 2");
    // Reserve 32 bytes per page -> usable_size = 480.
    db_bytes[20] = 32;
    // Place interior cell pointer at 478 (< 480), so its 4-byte child page ptr crosses usable_size.
    db_bytes[512 + 12..512 + 14].copy_from_slice(&478u16.to_be_bytes());
    fs::write(&db_path, db_bytes).expect("write crafted db");

    let err = import_settings_db(&db_path)
        .expect_err("interior cell crossing usable_size must be rejected");
    assert!(
        matches!(err, DomainError::Storage(_)),
        "expected DomainError::Storage, got {err:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn mapper_deduplicates_idless_cards_and_reports_invalid_zone_and_assignments() {
    let report = import_settings_json(
        r##"{
            "profiles": [
                {
                    "id": "p1",
                    "name": "Edge Cases",
                    "deviceModel": "pro_x_superlight"
                }
            ],
            "cards": [
                {
                    "profileId": "p1",
                    "attribute": "BLUE_VOICE"
                },
                {
                    "profileId": "p1",
                    "attribute": "LIGHTING",
                    "lightingSettings": {
                        "zoneId": 300,
                        "effect": "FIXED",
                        "color": "#00B8FC"
                    }
                },
                {
                    "profileId": "p1",
                    "attribute": "ASSIGNMENTS",
                    "assignments": [
                        { "action": "DPI_CYCLE" },
                        { "slotId": "button_4", "action": { "type": "KEY_COMBO", "modifiers": 1 } },
                        { "slotId": "button_5", "action": { "type": "MOUSE_BUTTON" } },
                        { "slotId": "button_3", "action": { "type": "MACRO" } }
                    ]
                },
                {
                    "profileId": "p1",
                    "attribute": "ASSIGNMENTS",
                    "slotId": "button_2"
                }
            ]
        }"##,
    )
    .expect("import json");

    assert_eq!(report.profiles.len(), 1);
    assert!(report.profiles[0].profile.lighting.is_empty());
    assert!(report.profiles[0].profile.button_mappings.is_empty());

    // BLUE_VOICE must only be warned and skipped once (not twice).
    let unsupported_count = report
        .warnings
        .iter()
        .filter(|w| w.code == ImportWarningCode::UnsupportedFeatureCard)
        .count();
    assert_eq!(unsupported_count, 1);

    // 1 unsupported card + 4 malformed list assignments + 1 malformed single-card assignment = 6.
    assert_eq!(report.skipped_count, 6);

    let invalid_field_count = report
        .warnings
        .iter()
        .filter(|w| w.code == ImportWarningCode::InvalidProfileField)
        .count();
    // 1 out-of-range zoneId + 4 malformed list assignments + 1 malformed single-card assignment = 6.
    assert_eq!(invalid_field_count, 6);
}

#[test]
fn device_matcher_resolves_all_26_catalog_models_without_overlap() {
    let cases = [
        (
            "g_pro_x_lightspeed",
            "g-pro-x-lightspeed",
            DeviceKind::Mouse,
        ),
        (
            "pro_x_superlight_2",
            "g-pro-x-superlight-2",
            DeviceKind::Mouse,
        ),
        ("g_pro_wireless", "g-pro-wireless", DeviceKind::Mouse),
        ("G502 X PLUS", "g502-x-plus", DeviceKind::Mouse),
        ("G502 X LIGHTSPEED", "g502-x-lightspeed", DeviceKind::Mouse),
        ("G502 X", "g502-x", DeviceKind::Mouse),
        ("G502 LIGHTSPEED", "g502-lightspeed", DeviceKind::Mouse),
        ("G502 HERO", "g502-hero", DeviceKind::Mouse),
        ("G305 LIGHTSPEED", "g305-lightspeed", DeviceKind::Mouse),
        (
            "G303 Shroud Edition",
            "g303-shroud-edition",
            DeviceKind::Mouse,
        ),
        ("G703 HERO LIGHTSPEED", "g703-hero", DeviceKind::Mouse),
        ("G903 HERO LIGHTSPEED", "g903-hero", DeviceKind::Mouse),
        ("G203 LIGHTSYNC", "g203-lightsync", DeviceKind::Mouse),
        ("G403 HERO", "g403-hero", DeviceKind::Mouse),
        (
            "g915x_lightspeed_tkl",
            "g915-x-lightspeed-tkl",
            DeviceKind::Keyboard,
        ),
        (
            "g915_x_lightspeed",
            "g915-x-lightspeed",
            DeviceKind::Keyboard,
        ),
        ("g915_tkl", "g915-tkl", DeviceKind::Keyboard),
        ("g915_lightspeed", "g915-lightspeed", DeviceKind::Keyboard),
        (
            "G515 LIGHTSPEED TKL",
            "g515-lightspeed-tkl",
            DeviceKind::Keyboard,
        ),
        ("G815 RGB Mechanical", "g815-rgb", DeviceKind::Keyboard),
        ("G PRO Keyboard", "g-pro-keyboard", DeviceKind::Keyboard),
        ("pro_x_headset", "g-pro-x-headset", DeviceKind::Headset),
        ("G733 LIGHTSPEED", "g733-lightspeed", DeviceKind::Headset),
        ("G535 LIGHTSPEED", "g535-lightspeed", DeviceKind::Headset),
        ("G935 Wireless", "g935-wireless", DeviceKind::Headset),
        (
            "G PRO X 2 LIGHTSPEED",
            "g-pro-x-2-lightspeed",
            DeviceKind::Headset,
        ),
    ];

    for (raw, expected_id, expected_kind) in cases {
        let matched = match_ghub_device(Some(raw), None);
        assert!(!matched.is_unknown, "expected known match for {raw}");
        assert_eq!(matched.device_id, expected_id, "raw='{raw}'");
        assert_eq!(matched.device_kind, Some(expected_kind), "raw='{raw}'");
    }

    assert_eq!(
        match_ghub_device(Some("c09b"), None).device_id,
        "g-pro-x-superlight-2"
    );
    assert_eq!(
        match_ghub_device(Some("c53f"), None).device_id,
        "g305-lightspeed"
    );
    assert_eq!(
        match_ghub_device(Some("0af7"), None).device_id,
        "g-pro-x-2-lightspeed"
    );
    assert_eq!(
        match_ghub_device(Some("0b1f"), None).device_id,
        "g733-lightspeed"
    );
    assert_eq!(
        match_ghub_device(Some("PRO X"), Some("MOUSE")).device_id,
        "g-pro-x-lightspeed"
    );
    assert_eq!(
        match_ghub_device(Some("PRO X Wireless Gaming Headset"), Some("HEADSET")).device_id,
        "g-pro-x-headset"
    );
    assert_eq!(
        match_ghub_device(Some("PRO X 2"), Some("MOUSE")).device_id,
        "g-pro-x-superlight-2"
    );
    assert_eq!(
        match_ghub_device(Some("G502 X Wireless"), None).device_id,
        "g502-x-lightspeed"
    );
    assert_eq!(
        match_ghub_device(Some("G915 X LS TKL"), None).device_id,
        "g915-x-lightspeed-tkl"
    );
    assert_eq!(
        match_ghub_device(Some("g915_x_lightspeed_tkl_c547"), None).device_id,
        "g915-x-lightspeed-tkl"
    );
    let mismatched_rx = match_ghub_device(Some("c547"), Some("KEYBOARD"));
    assert!(mismatched_rx.is_unknown);
    assert_eq!(mismatched_rx.device_kind, Some(DeviceKind::Keyboard));
    assert!(match_ghub_device(Some("G999 Experimental"), None).is_unknown);
}

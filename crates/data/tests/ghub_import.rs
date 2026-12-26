//! Integration tests for the pure-Rust read-only G HUB `settings.db` importer.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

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
                    "deviceModel": "G502 HERO Wireless",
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
    assert_eq!(report.profiles[0].device_id, "g502-hero-wireless");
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
}

use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use csv::StringRecord;
use streaming_dedup_rust::{build_key, deduplicate_csv};

fn unique_test_folder(name: &str) -> PathBuf {
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();

    let mut folder = std::env::temp_dir();
    folder.push(format!("streaming_dedup_rust_{}_{}", name, timestamp));
    folder
}

#[test]
fn test_build_key_single_column() {
    let record = StringRecord::from(vec![" 101 ", "John"]);
    let key = build_key(&record, &[0]);

    assert_eq!(key, "101");
}

#[test]
fn test_build_key_multi_column() {
    let record = StringRecord::from(vec!["u1", "2026-05-01 10:00:00"]);
    let key = build_key(&record, &[0, 1]);

    assert_eq!(key, "u1\u{1F}2026-05-01 10:00:00");
}

#[test]
fn test_exact_deduplication() {
    let folder = unique_test_folder("exact");
    fs::create_dir_all(&folder).unwrap();

    let input_file = folder.join("customers.csv");
    let output_file = folder.join("clean.csv");
    let duplicate_file = folder.join("duplicates.csv");

    fs::write(
        &input_file,
        "customer_id,name\n101,John\n102,Ana\n101,John Again\n",
    )
    .unwrap();

    let key_columns = vec!["customer_id".to_string()];

    let summary = deduplicate_csv(
        input_file.to_str().unwrap(),
        &key_columns,
        "exact",
        Some(output_file.to_str().unwrap()),
        Some(duplicate_file.to_str().unwrap()),
        1_000_000,
        0.01,
    )
    .unwrap();

    assert_eq!(summary.total_rows, 3);
    assert_eq!(summary.unique_rows, 2);
    assert_eq!(summary.duplicate_rows, 1);

    let mut clean_reader = csv::Reader::from_path(&output_file).unwrap();
    let clean_rows = clean_reader.records().collect::<Result<Vec<_>, _>>().unwrap();

    assert_eq!(clean_rows.len(), 2);
    assert_eq!(clean_rows[0].get(0).unwrap(), "101");
    assert_eq!(clean_rows[1].get(0).unwrap(), "102");

    let mut duplicate_reader = csv::Reader::from_path(&duplicate_file).unwrap();
    let duplicate_rows = duplicate_reader.records().collect::<Result<Vec<_>, _>>().unwrap();

    assert_eq!(duplicate_rows.len(), 1);
    assert_eq!(duplicate_rows[0].get(0).unwrap(), "101");

    fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn test_missing_key_column_returns_error() {
    let folder = unique_test_folder("missing_column");
    fs::create_dir_all(&folder).unwrap();

    let input_file = folder.join("customers.csv");
    let output_file = folder.join("clean.csv");
    let duplicate_file = folder.join("duplicates.csv");

    fs::write(&input_file, "customer_id,name\n101,John\n").unwrap();

    let key_columns = vec!["missing_column".to_string()];

    let result = deduplicate_csv(
        input_file.to_str().unwrap(),
        &key_columns,
        "exact",
        Some(output_file.to_str().unwrap()),
        Some(duplicate_file.to_str().unwrap()),
        1_000_000,
        0.01,
    );

    assert!(result.is_err());

    fs::remove_dir_all(&folder).unwrap();
}
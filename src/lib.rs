use csv::StringRecord;
use std::collections::hash_map::DefaultHasher;
use std::collections::HashSet;
use std::error::Error;
use std::fs;
use std::hash::{Hash, Hasher};
use std::io;
use std::io::ErrorKind;
use std::path::Path;

#[derive(Debug, Clone)]
pub struct DedupSummary {
    pub input_file: String,
    pub output_file: String,
    pub duplicate_file: String,
    pub key_columns: Vec<String>,
    pub mode: String,
    pub total_rows: u64,
    pub unique_rows: u64,
    pub duplicate_rows: u64,
}

pub struct BloomFilter {
    size: usize,
    hash_count: usize,
    bit_array: Vec<u8>,
}

impl BloomFilter {
    pub fn new(expected_items: usize, false_positive_rate: f64) -> Result<Self, io::Error> {
        if expected_items == 0 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "expected_items must be greater than 0",
            ));
        }

        if false_positive_rate <= 0.0 || false_positive_rate >= 1.0 {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "false_positive_rate must be between 0 and 1",
            ));
        }

        let ln_2 = std::f64::consts::LN_2;

        let size = -((expected_items as f64) * false_positive_rate.ln()) / (ln_2 * ln_2);
        let size = size.ceil().max(1.0) as usize;

        let hash_count = ((size as f64 / expected_items as f64) * ln_2)
            .ceil()
            .max(1.0) as usize;

        let byte_count = (size + 7) / 8;

        Ok(Self {
            size,
            hash_count,
            bit_array: vec![0; byte_count],
        })
    }

    fn hash_index(&self, key: &str, seed: usize) -> usize {
        let mut hasher = DefaultHasher::new();
        seed.hash(&mut hasher);
        key.hash(&mut hasher);
        (hasher.finish() as usize) % self.size
    }

    pub fn add(&mut self, key: &str) {
        for seed in 0..self.hash_count {
            let index = self.hash_index(key, seed);
            let byte_index = index / 8;
            let bit_index = index % 8;

            self.bit_array[byte_index] |= 1u8 << bit_index;
        }
    }

    pub fn contains(&self, key: &str) -> bool {
        for seed in 0..self.hash_count {
            let index = self.hash_index(key, seed);
            let byte_index = index / 8;
            let bit_index = index % 8;

            if self.bit_array[byte_index] & (1u8 << bit_index) == 0 {
                return false;
            }
        }

        true
    }
}

pub fn normalize_key_value(value: Option<&str>) -> String {
    match value {
        Some(text) => text.trim().to_string(),
        None => String::new(),
    }
}

pub fn build_key(record: &StringRecord, key_indices: &[usize]) -> String {
    let separator = "\u{1F}";

    key_indices
        .iter()
        .map(|index| normalize_key_value(record.get(*index)))
        .collect::<Vec<String>>()
        .join(separator)
}

pub fn find_key_indices(
    headers: &StringRecord,
    key_columns: &[String],
) -> Result<Vec<usize>, Box<dyn Error>> {
    let mut indices = Vec::new();

    for key_column in key_columns {
        let position = headers.iter().position(|header| header == key_column);

        match position {
            Some(index) => indices.push(index),
            None => {
                let available_columns = headers.iter().collect::<Vec<&str>>().join(", ");

                let message = format!(
                    "Missing key column: {}. Available columns: {}",
                    key_column, available_columns
                );

                return Err(Box::new(io::Error::new(ErrorKind::InvalidInput, message)));
            }
        }
    }

    Ok(indices)
}

pub fn default_output_path(input_file: &str, suffix: &str) -> String {
    let path = Path::new(input_file);

    let parent = path.parent();

    let stem = path
        .file_stem()
        .and_then(|value| value.to_str())
        .unwrap_or("output");

    let extension = path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("csv");

    let file_name = format!("{}{}.{}", stem, suffix, extension);

    match parent {
        Some(parent_path) if !parent_path.as_os_str().is_empty() => {
            parent_path.join(file_name).to_string_lossy().to_string()
        }
        _ => file_name,
    }
}

fn create_parent_folder(path: &str) -> Result<(), io::Error> {
    let path = Path::new(path);

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    Ok(())
}

pub fn deduplicate_csv(
    input_file: &str,
    key_columns: &[String],
    mode: &str,
    output_file: Option<&str>,
    duplicate_file: Option<&str>,
    expected_items: usize,
    false_positive_rate: f64,
) -> Result<DedupSummary, Box<dyn Error>> {
    if key_columns.is_empty() {
        return Err(Box::new(io::Error::new(
            ErrorKind::InvalidInput,
            "At least one key column is required",
        )));
    }

    let mode = mode.to_lowercase();

    if mode != "exact" && mode != "approx" {
        return Err(Box::new(io::Error::new(
            ErrorKind::InvalidInput,
            "mode must be either exact or approx",
        )));
    }

    let output_file = match output_file {
        Some(path) => path.to_string(),
        None => default_output_path(input_file, "_deduped"),
    };

    let duplicate_file = match duplicate_file {
        Some(path) => path.to_string(),
        None => default_output_path(input_file, "_duplicates"),
    };

    create_parent_folder(&output_file)?;
    create_parent_folder(&duplicate_file)?;

    let mut reader = csv::Reader::from_path(input_file)?;
    let headers = reader.headers()?.clone();

    let key_indices = find_key_indices(&headers, key_columns)?;

    let mut unique_writer = csv::Writer::from_path(&output_file)?;
    let mut duplicate_writer = csv::Writer::from_path(&duplicate_file)?;

    unique_writer.write_record(&headers)?;
    duplicate_writer.write_record(&headers)?;

    let mut seen_keys: HashSet<String> = HashSet::new();

    let mut bloom_filter = if mode == "approx" {
        Some(BloomFilter::new(expected_items, false_positive_rate)?)
    } else {
        None
    };

    let mut total_rows = 0;
    let mut unique_rows = 0;
    let mut duplicate_rows = 0;

    for result in reader.records() {
        let record = result?;
        total_rows += 1;

        let key = build_key(&record, &key_indices);

        if mode == "exact" {
            if seen_keys.contains(&key) {
                duplicate_writer.write_record(&record)?;
                duplicate_rows += 1;
            } else {
                seen_keys.insert(key);
                unique_writer.write_record(&record)?;
                unique_rows += 1;
            }
        } else {
            let bloom = bloom_filter.as_mut().expect("Bloom Filter should exist");

            if bloom.contains(&key) {
                duplicate_writer.write_record(&record)?;
                duplicate_rows += 1;
            } else {
                bloom.add(&key);
                unique_writer.write_record(&record)?;
                unique_rows += 1;
            }
        }
    }

    unique_writer.flush()?;
    duplicate_writer.flush()?;

    Ok(DedupSummary {
        input_file: input_file.to_string(),
        output_file,
        duplicate_file,
        key_columns: key_columns.to_vec(),
        mode,
        total_rows,
        unique_rows,
        duplicate_rows,
    })
}
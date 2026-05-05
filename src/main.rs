use clap::Parser;
use std::process;

use streaming_dedup_rust::deduplicate_csv;

#[derive(Parser, Debug)]
#[command(
    name = "dedup",
    version = "1.0.0",
    about = "Remove duplicate rows from CSV files using streaming processing."
)]
struct Args {
    #[arg(short = 'f', long = "file")]
    file: String,

    #[arg(long = "key")]
    key: String,

    #[arg(long = "mode", default_value = "exact")]
    mode: String,

    #[arg(short = 'o', long = "output")]
    output: Option<String>,

    #[arg(long = "duplicates")]
    duplicates: Option<String>,

    #[arg(long = "expected-items", default_value_t = 1_000_000)]
    expected_items: usize,

    #[arg(long = "false-positive-rate", default_value_t = 0.01)]
    false_positive_rate: f64,
}

fn main() {
    let args = Args::parse();

    let key_columns: Vec<String> = args
        .key
        .split(',')
        .map(|column| column.trim().to_string())
        .filter(|column| !column.is_empty())
        .collect();

    let summary = match deduplicate_csv(
        &args.file,
        &key_columns,
        &args.mode,
        args.output.as_deref(),
        args.duplicates.as_deref(),
        args.expected_items,
        args.false_positive_rate,
    ) {
        Ok(summary) => summary,
        Err(error) => {
            eprintln!("Error: {}", error);
            process::exit(1);
        }
    };

    println!();
    println!("Deduplication completed successfully.");
    println!("==========================================");
    println!("Input file:          {}", summary.input_file);
    println!("Output file:         {}", summary.output_file);
    println!("Duplicate file:      {}", summary.duplicate_file);
    println!("Mode:                {}", summary.mode);
    println!("Key columns:         {}", summary.key_columns.join(", "));
    println!("Total rows read:     {}", summary.total_rows);
    println!("Unique rows written: {}", summary.unique_rows);
    println!("Duplicates found:    {}", summary.duplicate_rows);
    println!("==========================================");

    if summary.mode == "approx" {
        println!("Note: approximate mode uses a Bloom Filter and may produce false positives.");
    }
}
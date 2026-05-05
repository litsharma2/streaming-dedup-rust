# Streaming Deduplication Tool

## Project Overview

The Streaming Deduplication Tool is a Rust command-line data engineering project that removes duplicate rows from CSV files.

Duplicate records are common in raw data pipelines. They can happen because of repeated file deliveries, retry jobs, upstream bugs, API failures, or bad merge operations.

This tool reads the CSV file row by row instead of loading the full file into memory. This makes it useful for large files.

## Problem It Solves

Duplicate data can create wrong reports, inflated counts, incorrect dashboards, and unreliable machine learning results.

For example, if the same customer appears multiple times in a customer dataset, reports may count that customer more than once.

This tool solves that problem by detecting duplicate records based on one or more key columns.

## Features

- Streaming CSV processing
- Exact deduplication using HashSet
- Approximate deduplication using Bloom Filter
- Single-column key support
- Multi-column key support
- Duplicate records saved separately
- Summary report after processing
- Rust command-line interface

## Project Structure

```text
streaming-dedup-rust/
├── src/
│   ├── lib.rs
│   └── main.rs
├── sample_data/
│   ├── customers.csv
│   └── events.csv
├── tests/
│   └── dedup_tests.rs
├── output/
├── Cargo.toml
├── Cargo.lock
├── README.md
└── .gitignore
```

## Build

```bash
cargo build
```

## Usage

Deduplicate customers using customer_id:

```bash
cargo run -- -f sample_data/customers.csv --key customer_id
```

Deduplicate events using user_id and event_time:

```bash
cargo run -- -f sample_data/events.csv --key user_id,event_time --mode exact
```

Use approximate Bloom Filter mode:

```bash
cargo run -- -f sample_data/events.csv --key user_id,event_time --mode approx
```

Write output files manually:

```bash
cargo run -- -f sample_data/customers.csv --key customer_id --output output/clean_customers.csv --duplicates output/duplicate_customers.csv
```

## Example Output

```text
Deduplication completed successfully.
==========================================
Input file:          sample_data/customers.csv
Output file:         sample_data/customers_deduped.csv
Duplicate file:      sample_data/customers_duplicates.csv
Mode:                exact
Key columns:         customer_id
Total rows read:     8
Unique rows written: 5
Duplicates found:    3
==========================================
```

## Exact Mode

Exact mode uses Rust's HashSet. It stores every key that has already been seen.

If the key appears again, the row is treated as duplicate.

Exact mode is fully accurate, but it can use more memory for very large files.

## Approximate Mode

Approximate mode uses a Bloom Filter.

A Bloom Filter uses less memory, but it can have false positives. This means it may sometimes mark a new row as duplicate.

## Data Engineering Concepts Used

This project uses several data engineering concepts:

- Data cleaning
- Deduplication
- Hashing
- Streaming file processing
- Key-based comparison
- Memory tradeoffs
- Command-line tools
- Output audit files

## Running Tests

```bash
cargo test
```

Expected result:

```text
4 passed
```

## Future Improvements

Possible future improvements:

- Support JSONL files
- Support Parquet files
- Add case-insensitive matching
- Add logging
- Add runtime statistics
- Add support for compressed CSV files

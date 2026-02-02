# aithericon-file-metadata

Unified file metadata extraction for scientific, tabular, and media data formats. Extracts structural metadata (schemas, dimensions, format-specific details) without reading full file contents. Output types are optimized for PostgreSQL JSONB storage and querying.

## Quick start

```toml
[dependencies]
aithericon-file-metadata = { version = "0.1", features = ["csv", "json", "parquet"] }
```

```rust
use aithericon_file_metadata::extract_metadata;

let meta = extract_metadata(Path::new("data.parquet"))?;
println!("format: {:?}", meta.format);
println!("rows: {:?}", meta.num_rows);
println!("columns: {:?}", meta.column_names);
```

## Features

Each backend is behind its own feature flag. Enable only what you need:

| Feature | Backends enabled | Crate dependency |
|---------|-----------------|------------------|
| `csv` | CSV, TSV | `csv` |
| `json` | JSON, JSONL/NDJSON | _(none, uses serde_json)_ |
| `parquet` | Apache Parquet | `parquet` |
| `image` | JPEG, PNG, GIF, BMP, TIFF, WebP | `imagesize`, `kamadak-exif` |
| `audio` | MP3, FLAC, WAV, OGG, AAC | `symphonia` |
| `video` | MP4, MKV, AVI, WebM | `symphonia` |
| `zip` | ZIP archives | `zip` |
| `excel` | XLSX, XLS, XLSB, ODS | `calamine` |
| `arrow` | Arrow IPC / Feather | `arrow-ipc`, `arrow-schema` |
| `tokio` | Async wrappers | `tokio` |
| `all-backends` | All format backends (not tokio) | _(all of the above)_ |

## Supported formats

### Tabular / columnar

| Format | Extensions | Magic bytes | Feature | Extractor |
|--------|-----------|-------------|---------|-----------|
| CSV/TSV | `.csv`, `.tsv`, `.tab` | _(extension only)_ | `csv` | `CsvExtractor` |
| JSON | `.json`, `.jsonl`, `.ndjson` | _(extension only)_ | `json` | `JsonExtractor` |
| Parquet | `.parquet`, `.pq` | `PAR1` | `parquet` | `ParquetExtractor` |
| Arrow IPC | `.arrow`, `.arrows`, `.ipc`, `.feather` | `ARROW1` | `arrow` | `ArrowExtractor` |

### Spreadsheet

| Format | Extensions | Magic bytes | Feature | Extractor |
|--------|-----------|-------------|---------|-----------|
| Excel (OOXML) | `.xlsx`, `.xlsm`, `.xlsb` | ZIP + extension | `excel` | `ExcelExtractor` |
| Excel (legacy) | `.xls` | OLE2 `D0 CF 11 E0` | `excel` | `ExcelExtractor` |
| OpenDocument | `.ods` | ZIP + extension | `excel` | `ExcelExtractor` |

### Image

| Format | Extensions | Magic bytes | Feature |
|--------|-----------|-------------|---------|
| JPEG | `.jpg`, `.jpeg`, `.jpe` | `FF D8 FF` | `image` |
| PNG | `.png` | `89 50 4E 47` | `image` |
| GIF | `.gif` | `GIF8` | `image` |
| BMP | `.bmp` | `BM` | `image` |
| TIFF | `.tif`, `.tiff` | `II`/`MM` + 42 | `image` |
| WebP | `.webp` | `RIFF....WEBP` | `image` |

### Audio

| Format | Extensions | Magic bytes | Feature |
|--------|-----------|-------------|---------|
| MP3 | `.mp3` | `ID3` or MPEG sync | `audio` |
| FLAC | `.flac` | `fLaC` | `audio` |
| WAV | `.wav`, `.wave` | `RIFF....WAVE` | `audio` |
| OGG | `.ogg`, `.oga` | `OggS` | `audio` |
| AAC/M4A | `.aac`, `.m4a` | `ftyp` + extension | `audio` |

### Video

| Format | Extensions | Magic bytes | Feature |
|--------|-----------|-------------|---------|
| MP4 | `.mp4`, `.m4v` | `ftyp` box | `video` |
| Matroska | `.mkv`, `.mka` | EBML `1A 45 DF A3` | `video` |
| AVI | `.avi` | `RIFF....AVI ` | `video` |
| WebM | `.webm` | EBML + extension | `video` |

### Archive / compression (detection only unless noted)

| Format | Extensions | Magic bytes | Backend |
|--------|-----------|-------------|---------|
| ZIP | `.zip`, `.jar`, `.war`, `.ear`, `.epub`, `.apk` | `PK\x03\x04` | `zip` feature |
| Tar | `.tar` | `ustar` at offset 257 | detection only |
| Gzip | `.gz`, `.gzip`, `.tgz` | `1F 8B` | detection only |
| BZip2 | `.bz2`, `.tbz2` | `BZh` | detection only |
| XZ | `.xz`, `.txz` | `FD 37 7A 58 5A 00` | detection only |
| Zstd | `.zst`, `.zstd` | `28 B5 2F FD` | detection only |
| 7-Zip | `.7z` | `37 7A BC AF 27 1C` | detection only |
| RAR | `.rar` | `Rar!\x1A\x07` | detection only |

## Extracted schema

All backends produce a unified `FileMetadata` struct. Top-level scalar fields are promoted for efficient PostgreSQL JSONB indexing.

### `FileMetadata`

```rust
pub struct FileMetadata {
    pub format: FileFormat,             // Detected file format

    // Promoted scalars (JSONB-indexable)
    pub num_rows: Option<u64>,          // Row count (tabular/spreadsheet)
    pub num_columns: Option<u64>,       // Column/field count
    pub file_size_bytes: Option<u64>,   // File size on disk

    // Filesystem metadata
    pub file_name: Option<String>,      // File name without directory path
    pub modified_at: Option<DateTime<Utc>>,  // Last modification time
    pub created_at: Option<DateTime<Utc>>,   // Creation time (platform-dependent)
    pub readonly: bool,                 // Read-only flag
    pub unix_mode: Option<u32>,         // Unix permission bits (Unix only)

    // Queryable shortcuts
    pub column_names: Vec<String>,      // Flat list for `? 'col_name'` queries

    // Structural data
    pub dimensions: Vec<Dimension>,     // Named dimensions with sizes
    pub columns: Vec<ColumnInfo>,       // Full column schema with types

    // Extensible key-value metadata
    pub attributes: HashMap<String, AttributeValue>,

    // Format-specific details (tagged enum)
    pub format_specific: Option<FormatMetadata>,

    pub extracted_at: DateTime<Utc>,
}
```

Filesystem fields (`file_name`, `modified_at`, `created_at`, `readonly`, `unix_mode`) are populated automatically by `extract_metadata()`. When using a backend's `MetadataExtractor::extract()` directly, call `meta.populate_fs_metadata(path)` on the result.

### `ColumnInfo`

Per-column schema extracted from tabular formats (CSV, JSON, Parquet, Arrow, Excel):

```rust
pub struct ColumnInfo {
    pub name: String,
    pub data_type: DataType,
    pub nullable: bool,
    pub metadata: HashMap<String, AttributeValue>,
}
```

### `DataType`

Cross-format type system aligned with Arrow's vocabulary:

| Type | Description |
|------|-------------|
| `Boolean` | True/false |
| `Int8`..`Int64`, `UInt8`..`UInt64` | Signed/unsigned integers |
| `Float32`, `Float64` | IEEE floating point |
| `String` | UTF-8 text |
| `Binary` | Variable-length bytes |
| `Timestamp { timezone }` | Timestamp with optional timezone |
| `Date` | Calendar date |
| `Time` | Time of day |
| `Duration` | Time interval |
| `List(inner)` | Ordered list of a single element type |
| `Struct(fields)` | Named fields (nested) |
| `Dictionary { index, value }` | Dictionary-encoded |
| `Unknown(name)` | Unclassified type |

Type inference for CSV and Excel samples the first 100 rows (configurable). Widening rules: Int + Float -> Float, mixed -> String.

### `FormatMetadata` variants

The `format_specific` field carries typed metadata per format. Serialized as `{"format": "Csv", "details": {...}}` for clean JSONB queries.

#### `Csv`

```json
{
  "delimiter": ",",
  "quote_char": "\"",
  "has_header": true,
  "encoding": "utf-8",
  "comment_lines": 0
}
```

#### `Parquet`

```json
{
  "num_row_groups": 4,
  "num_rows": 1000000,
  "compression": "SNAPPY",
  "created_by": "parquet-rs version 53.0.0",
  "version": 2,
  "row_groups": [
    { "num_rows": 250000, "total_byte_size": 1048576, "columns": [...] }
  ]
}
```

#### `Arrow`

```json
{
  "num_record_batches": 3,
  "schema_fields": ["id", "name", "value"]
}
```

#### `Spreadsheet` (Excel, ODS)

Top-level `num_rows`/`num_columns`/`column_names`/`columns` are populated from the first sheet. Per-sheet details are in `format_specific`:

```json
{
  "num_sheets": 2,
  "sheets": [
    { "name": "Sheet1", "num_rows": 100, "num_columns": 5, "column_names": ["id", "name"] },
    { "name": "Sheet2", "num_rows": 50, "num_columns": 3 }
  ]
}
```

#### `Image`

```json
{
  "width": 1920,
  "height": 1080,
  "color_space": "RGB",
  "bit_depth": 8,
  "channels": 3,
  "animated": false,
  "dpi": 72.0,
  "compression": "lossy"
}
```

#### `Audio`

```json
{
  "duration_secs": 245.5,
  "sample_rate": 44100,
  "channels": 2,
  "bit_depth": 16,
  "bitrate_kbps": 320,
  "codec": "mp3"
}
```

#### `Video`

```json
{
  "width": 3840,
  "height": 2160,
  "duration_secs": 7200.0,
  "fps": 23.976,
  "video_codec": "h265",
  "audio_codec": "aac",
  "bitrate_kbps": 15000,
  "audio_tracks": 2,
  "subtitle_tracks": 3
}
```

#### `Archive` (ZIP)

```json
{
  "num_entries": 42,
  "total_uncompressed_size": 52428800,
  "total_compressed_size": 20971520,
  "compression": "deflate",
  "encrypted": false,
  "comment": null,
  "entries": [
    {
      "path": "data/report.csv",
      "uncompressed_size": 1024,
      "compressed_size": 512,
      "compression": "deflate",
      "is_dir": false,
      "format": "csv",
      "modified_at": "2024-01-15T10:30:00Z",
      "encrypted": false
    }
  ]
}
```

## Format detection

`detect_format(path)` uses a two-phase strategy:

1. **Magic bytes** -- reads the first 264 bytes and matches binary signatures. Shared containers are disambiguated by extension (ZIP vs XLSX/ODS, EBML vs MKV/WebM, ftyp vs MP4/M4A, OLE2 vs XLS).
2. **Extension fallback** -- if no magic bytes match, the file extension determines the format.

You can also call `detect_from_extension(path)` directly for extension-only detection.

## Batch extraction

`extract_all` recursively walks a directory and extracts metadata from every recognized file:

```rust
use aithericon_file_metadata::{extract_all, ExtractAllOptions};

let results = extract_all(
    Path::new("./data"),
    &ExtractAllOptions::new()
        .with_max_depth(3)
        .include_hidden(),
)?;

for file_result in &results {
    match &file_result.result {
        Ok(meta) => println!("{}: {:?}", file_result.path.display(), meta.format),
        Err(e) => eprintln!("{}: {e}", file_result.path.display()),
    }
}
```

- Hidden files (starting with `.`) are skipped by default
- Results are sorted by path for deterministic output
- Per-file errors are captured in `FileResult.result` without stopping the walk
- Unreadable directories are silently skipped

## Async API

With the `tokio` feature, async wrappers offload blocking I/O to Tokio's blocking thread pool:

```rust
use aithericon_file_metadata::{extract_metadata_async, extract_all_async, ExtractAllOptions};

let meta = extract_metadata_async(Path::new("data.csv")).await?;
let results = extract_all_async(Path::new("./data"), ExtractAllOptions::default()).await?;
```

## PostgreSQL JSONB integration

The schema is designed for direct JSONB storage. Example queries:

```sql
-- Find all CSV files with > 1000 rows
SELECT * FROM files
WHERE metadata->>'format' = 'csv'
  AND (metadata->>'num_rows')::bigint > 1000;

-- Find files containing a 'temperature' column
SELECT * FROM files
WHERE metadata->'column_names' ? 'temperature';

-- Query format-specific details
SELECT metadata->'format_specific'->'details'->>'compression'
FROM files
WHERE metadata->'format_specific'->>'format' = 'Parquet';

-- Find spreadsheets with multiple sheets
SELECT * FROM files
WHERE metadata->'format_specific'->>'format' = 'Spreadsheet'
  AND (metadata->'format_specific'->'details'->>'num_sheets')::int > 1;
```

## Architecture

```
src/
  lib.rs          -- Public API: extract_metadata, extract_all, re-exports
  async_api.rs    -- Async wrappers (tokio feature)
  types.rs        -- FileMetadata, ColumnInfo, Dimension, AttributeValue
  format.rs       -- FileFormat enum, FormatMetadata variants, format-specific structs
  data_type.rs    -- DataType enum (Arrow-aligned type system)
  detect.rs       -- Magic bytes + extension-based format detection
  error.rs        -- MetadataError (FileNotFound, Io, UnsupportedFormat, ParseError)
  extractor.rs    -- MetadataExtractor trait
  backends/
    csv.rs        -- CsvExtractor
    json.rs       -- JsonExtractor
    parquet.rs    -- ParquetExtractor
    arrow.rs      -- ArrowExtractor
    image.rs      -- ImageExtractor
    audio.rs      -- AudioExtractor
    video.rs      -- VideoExtractor
    zip.rs        -- ZipExtractor
    excel.rs      -- ExcelExtractor
```

## License

MIT

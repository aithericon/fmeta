//! Unified file metadata extraction for scientific, tabular, and media data formats.
//!
//! This crate provides:
//! - Cross-format metadata types ([`FileMetadata`], [`ColumnInfo`], [`DataType`])
//! - Format-specific typed metadata ([`FormatMetadata`] enum)
//! - Pluggable [`MetadataExtractor`] trait with feature-gated backends
//!
//! The type layout is optimized for PostgreSQL JSONB storage and querying.
//!
//! # Features
//!
//! - `csv` — CSV/TSV metadata extraction
//! - `json` — JSON/JSONL schema inference
//! - `parquet` — Parquet footer metadata extraction
//! - `image` — Image dimensions + EXIF metadata
//! - `audio` — Audio metadata (MP3, FLAC, WAV, OGG, AAC) via symphonia
//! - `video` — Video container metadata (MP4, MKV, WebM) via symphonia
//! - `all-backends` — All available backends

pub mod data_type;
pub mod detect;
pub mod error;
pub mod extractor;
pub mod format;
pub mod types;

pub mod backends;

// Re-export core types at crate root
pub use data_type::DataType;
pub use detect::{detect_format, detect_from_extension};
pub use error::MetadataError;
pub use extractor::MetadataExtractor;
pub use format::*;
pub use types::*;

#[cfg(feature = "csv")]
pub use backends::csv::CsvExtractor;

#[cfg(feature = "json")]
pub use backends::json::JsonExtractor;

#[cfg(feature = "parquet")]
pub use backends::parquet::ParquetExtractor;

#[cfg(feature = "image")]
pub use backends::image::ImageExtractor;

#[cfg(feature = "audio")]
pub use backends::audio::AudioExtractor;

#[cfg(feature = "video")]
pub use backends::video::VideoExtractor;

#[cfg(feature = "zip")]
pub use backends::zip::ZipExtractor;

#[cfg(feature = "excel")]
pub use backends::excel::ExcelExtractor;

#[cfg(feature = "arrow")]
pub use backends::arrow::ArrowExtractor;

#[cfg(feature = "tokio")]
pub mod async_api;

#[cfg(feature = "tokio")]
pub use async_api::{extract_all_async, extract_metadata_async};

// ============================================================================
// Batch extraction
// ============================================================================

/// Result for a single file in a batch extraction.
#[derive(Debug)]
pub struct FileResult {
    /// Path to the file.
    pub path: std::path::PathBuf,
    /// Extraction result.
    pub result: Result<FileMetadata, MetadataError>,
}

/// Options for batch extraction with [`extract_all`].
pub struct ExtractAllOptions {
    /// Maximum directory depth to recurse. `None` = unlimited.
    pub max_depth: Option<usize>,
    /// Whether to skip hidden files and directories (names starting with '.').
    pub skip_hidden: bool,
}

impl Default for ExtractAllOptions {
    fn default() -> Self {
        Self {
            max_depth: None,
            skip_hidden: true,
        }
    }
}

impl ExtractAllOptions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_max_depth(mut self, depth: usize) -> Self {
        self.max_depth = Some(depth);
        self
    }

    pub fn include_hidden(mut self) -> Self {
        self.skip_hidden = false;
        self
    }
}

/// Walk a directory recursively and extract metadata from all recognized files.
///
/// Returns a `Vec<FileResult>` with one entry per file attempted. Files whose
/// format cannot be detected or whose backend is not enabled will have an
/// `Err` in their result.
///
/// Hidden files/directories (starting with '.') are skipped by default.
/// Results are sorted by path for deterministic output.
pub fn extract_all(
    dir: &std::path::Path,
    options: &ExtractAllOptions,
) -> Result<Vec<FileResult>, MetadataError> {
    if !dir.exists() {
        return Err(MetadataError::FileNotFound(dir.to_path_buf()));
    }
    if !dir.is_dir() {
        return Err(MetadataError::Io {
            path: dir.to_path_buf(),
            source: std::io::Error::new(
                std::io::ErrorKind::NotADirectory,
                "path is not a directory",
            ),
        });
    }

    let mut results = Vec::new();
    walk_dir(dir, 0, options, &mut results);
    Ok(results)
}

fn walk_dir(
    dir: &std::path::Path,
    current_depth: usize,
    options: &ExtractAllOptions,
    results: &mut Vec<FileResult>,
) {
    let entries = match std::fs::read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return, // Skip unreadable directories
    };

    let mut entries: Vec<_> = entries.filter_map(|e| e.ok()).collect();
    entries.sort_by_key(|e| e.file_name()); // Deterministic ordering

    for entry in entries {
        let path = entry.path();
        let file_name = entry.file_name();
        let name = file_name.to_string_lossy();

        if options.skip_hidden && name.starts_with('.') {
            continue;
        }

        if path.is_dir() {
            if options.max_depth.is_none_or(|max| current_depth < max) {
                walk_dir(&path, current_depth + 1, options, results);
            }
        } else if path.is_file() {
            let result = extract_metadata(&path);
            results.push(FileResult { path, result });
        }
    }
}

/// Convenience function: detect format from path and extract metadata.
///
/// Returns `Err(MetadataError::UnsupportedFormat)` if no backend is available
/// for the detected format.
pub fn extract_metadata(path: &std::path::Path) -> Result<FileMetadata, MetadataError> {
    let format = detect_format(path)?;
    let mut meta = match format {
        #[cfg(feature = "csv")]
        FileFormat::Csv => CsvExtractor::new().extract(path),
        #[cfg(feature = "json")]
        FileFormat::Json => JsonExtractor::new().extract(path),
        #[cfg(feature = "parquet")]
        FileFormat::Parquet => ParquetExtractor::new().extract(path),
        #[cfg(feature = "image")]
        FileFormat::Jpeg
        | FileFormat::Png
        | FileFormat::Gif
        | FileFormat::Bmp
        | FileFormat::Tiff
        | FileFormat::WebP => ImageExtractor::new().extract(path),
        #[cfg(feature = "audio")]
        FileFormat::Mp3
        | FileFormat::Flac
        | FileFormat::Wav
        | FileFormat::Ogg
        | FileFormat::Aac => AudioExtractor::new().extract(path),
        #[cfg(feature = "video")]
        FileFormat::Mp4 | FileFormat::Mkv | FileFormat::Avi | FileFormat::WebM => {
            VideoExtractor::new().extract(path)
        }
        #[cfg(feature = "zip")]
        FileFormat::Zip => ZipExtractor::new().extract(path),
        #[cfg(feature = "excel")]
        FileFormat::Xlsx | FileFormat::Xls | FileFormat::Ods => ExcelExtractor::new().extract(path),
        #[cfg(feature = "arrow")]
        FileFormat::Arrow => ArrowExtractor::new().extract(path),
        other => Err(MetadataError::UnsupportedFormat(format!("{other:?}"))),
    }?;
    meta.populate_fs_metadata(path);
    Ok(meta)
}

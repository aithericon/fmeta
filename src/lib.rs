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

/// Convenience function: detect format from path and extract metadata.
///
/// Returns `Err(MetadataError::UnsupportedFormat)` if no backend is available
/// for the detected format.
pub fn extract_metadata(path: &std::path::Path) -> Result<FileMetadata, MetadataError> {
    let format = detect_format(path)?;
    match format {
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
        other => Err(MetadataError::UnsupportedFormat(format!("{other:?}"))),
    }
}

use std::path::Path;

use crate::error::MetadataError;
use crate::format::FileFormat;

/// Detect file format from the file extension.
///
/// Returns `None` if the extension is not recognized.
pub fn detect_from_extension(path: &Path) -> Option<FileFormat> {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| match ext.to_lowercase().as_str() {
            // Tabular / columnar
            "csv" => FileFormat::Csv,
            "tsv" | "tab" => FileFormat::Csv,
            "parquet" | "pq" => FileFormat::Parquet,
            "json" | "jsonl" | "ndjson" => FileFormat::Json,
            "arrow" | "arrows" | "ipc" | "feather" => FileFormat::Arrow,
            // Scientific
            "h5" | "hdf5" | "he5" => FileFormat::Hdf5,
            "nc" | "nc4" | "netcdf" => FileFormat::NetCdf,
            "fits" | "fit" | "fts" => FileFormat::Fits,
            // Image
            "jpg" | "jpeg" | "jpe" => FileFormat::Jpeg,
            "png" => FileFormat::Png,
            "tif" | "tiff" => FileFormat::Tiff,
            "webp" => FileFormat::WebP,
            "gif" => FileFormat::Gif,
            "bmp" => FileFormat::Bmp,
            // Audio
            "mp3" => FileFormat::Mp3,
            "flac" => FileFormat::Flac,
            "wav" | "wave" => FileFormat::Wav,
            "ogg" | "oga" => FileFormat::Ogg,
            "aac" | "m4a" => FileFormat::Aac,
            // Video
            "mp4" | "m4v" => FileFormat::Mp4,
            "mkv" | "mka" => FileFormat::Mkv,
            "avi" => FileFormat::Avi,
            "webm" => FileFormat::WebM,
            // Unknown
            other => FileFormat::Unknown(other.to_string()),
        })
}

/// Detect file format using magic bytes, falling back to extension.
///
/// Reads the first 16 bytes of the file to identify binary formats,
/// then falls back to extension-based detection.
pub fn detect_format(path: &Path) -> Result<FileFormat, MetadataError> {
    // Try magic bytes for binary formats
    if let Ok(file) = std::fs::File::open(path) {
        use std::io::Read;
        let mut buf = [0u8; 16];
        let mut reader = std::io::BufReader::new(file);
        if let Ok(n) = reader.read(&mut buf) {
            let bytes = &buf[..n];

            // Parquet: starts with "PAR1"
            if bytes.starts_with(b"PAR1") {
                return Ok(FileFormat::Parquet);
            }
            // HDF5: starts with \x89HDF\r\n\x1a\n
            if bytes.len() >= 8 && bytes[..8] == [0x89, b'H', b'D', b'F', 0x0D, 0x0A, 0x1A, 0x0A] {
                return Ok(FileFormat::Hdf5);
            }
            // NetCDF classic: starts with "CDF"
            if bytes.starts_with(b"CDF") {
                return Ok(FileFormat::NetCdf);
            }
            // FITS: starts with "SIMPLE  ="
            if bytes.starts_with(b"SIMPLE") {
                return Ok(FileFormat::Fits);
            }
            // Arrow IPC: starts with "ARROW1"
            if bytes.starts_with(b"ARROW1") {
                return Ok(FileFormat::Arrow);
            }
            // PNG: \x89PNG\r\n\x1a\n
            if bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A] {
                return Ok(FileFormat::Png);
            }
            // JPEG: starts with \xFF\xD8\xFF
            if bytes.len() >= 3 && bytes[..3] == [0xFF, 0xD8, 0xFF] {
                return Ok(FileFormat::Jpeg);
            }
            // GIF: starts with "GIF87a" or "GIF89a"
            if bytes.starts_with(b"GIF8") {
                return Ok(FileFormat::Gif);
            }
            // BMP: starts with "BM"
            if bytes.starts_with(b"BM") {
                return Ok(FileFormat::Bmp);
            }
            // TIFF: "II" (little-endian) or "MM" (big-endian) + magic 42
            if bytes.len() >= 4
                && ((bytes[0] == b'I' && bytes[1] == b'I' && bytes[2] == 42 && bytes[3] == 0)
                    || (bytes[0] == b'M' && bytes[1] == b'M' && bytes[2] == 0 && bytes[3] == 42))
            {
                return Ok(FileFormat::Tiff);
            }
            // WebP: "RIFF" + 4 bytes + "WEBP"
            if bytes.len() >= 12 && bytes[..4] == *b"RIFF" && bytes[8..12] == *b"WEBP" {
                return Ok(FileFormat::WebP);
            }
            // FLAC: starts with "fLaC"
            if bytes.starts_with(b"fLaC") {
                return Ok(FileFormat::Flac);
            }
            // WAV: "RIFF" + 4 bytes + "WAVE"
            if bytes.len() >= 12 && bytes[..4] == *b"RIFF" && bytes[8..12] == *b"WAVE" {
                return Ok(FileFormat::Wav);
            }
            // Ogg: starts with "OggS"
            if bytes.starts_with(b"OggS") {
                return Ok(FileFormat::Ogg);
            }
            // MP3: frame sync \xFF\xFB or \xFF\xF3 or \xFF\xF2, or ID3 tag
            if bytes.starts_with(b"ID3")
                || (bytes.len() >= 2 && bytes[0] == 0xFF && (bytes[1] & 0xE0) == 0xE0)
            {
                return Ok(FileFormat::Mp3);
            }
        }
    }

    // Fall back to extension
    detect_from_extension(path).ok_or_else(|| MetadataError::DetectionFailed(path.to_path_buf()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn extension_detection() {
        let cases = vec![
            ("data.csv", FileFormat::Csv),
            ("data.tsv", FileFormat::Csv),
            ("data.parquet", FileFormat::Parquet),
            ("data.pq", FileFormat::Parquet),
            ("data.h5", FileFormat::Hdf5),
            ("data.nc", FileFormat::NetCdf),
            ("data.fits", FileFormat::Fits),
            ("photo.jpg", FileFormat::Jpeg),
            ("photo.jpeg", FileFormat::Jpeg),
            ("image.png", FileFormat::Png),
            ("image.tiff", FileFormat::Tiff),
            ("image.webp", FileFormat::WebP),
            ("image.gif", FileFormat::Gif),
            ("image.bmp", FileFormat::Bmp),
            ("song.mp3", FileFormat::Mp3),
            ("music.flac", FileFormat::Flac),
            ("audio.wav", FileFormat::Wav),
            ("sound.ogg", FileFormat::Ogg),
            ("track.aac", FileFormat::Aac),
            ("track.m4a", FileFormat::Aac),
            ("video.mp4", FileFormat::Mp4),
            ("movie.mkv", FileFormat::Mkv),
            ("clip.avi", FileFormat::Avi),
            ("stream.webm", FileFormat::WebM),
        ];

        for (filename, expected) in cases {
            let path = PathBuf::from(filename);
            let detected = detect_from_extension(&path);
            assert_eq!(detected, Some(expected), "failed for extension: {filename}");
        }
    }

    #[test]
    fn unknown_extension() {
        let path = PathBuf::from("data.xyz");
        let detected = detect_from_extension(&path);
        assert_eq!(detected, Some(FileFormat::Unknown("xyz".into())));
    }

    #[test]
    fn no_extension() {
        let path = PathBuf::from("Makefile");
        let detected = detect_from_extension(&path);
        assert_eq!(detected, None);
    }
}

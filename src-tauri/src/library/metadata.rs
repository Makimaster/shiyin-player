use std::{
    borrow::Cow,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
};

use chrono::NaiveDate;
use lofty::{
    file::{AudioFile, TaggedFileExt},
    tag::Accessor,
};
use sha2::{Digest, Sha256};

pub const AUDIO_EXTS: &[&str] = &[
    ".mp3", ".m4a", ".aac", ".ogg", ".wav", ".flac", ".opus", ".wma",
];
pub const COVER_EXTS: &[&str] = &[".jpg", ".jpeg", ".png", ".webp", ".avif"];
const MAX_COVER_BYTES: u64 = 32 * 1024 * 1024;

#[derive(Default)]
pub struct ExtractedMetadata {
    pub title: String,
    pub author: String,
    pub album: String,
    pub duration: f64,
    pub bvid: String,
    pub cover_key: String,
}

pub fn extension(path: &Path) -> Option<String> {
    path.extension()?
        .to_str()
        .map(|ext| format!(".{}", ext.to_ascii_lowercase()))
}

pub fn derive_track_id(canonical_abs_path: &Path) -> String {
    short_hash(canonical_abs_path.as_os_str().as_encoded_bytes())
}

fn short_hash(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))[..16].to_owned()
}

pub fn parse_filename_fallback(filename: &str) -> ExtractedMetadata {
    let stem = Path::new(filename)
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(filename)
        .trim();
    let mut text = stem;
    let mut bvid = String::new();
    if let Some(start) = stem.len().checked_sub(12) {
        let suffix = &stem.as_bytes()[start..];
        if suffix[..2].eq_ignore_ascii_case(b"BV")
            && suffix[2..].iter().all(u8::is_ascii_alphanumeric)
        {
            bvid = format!("BV{}", &stem[start + 2..]);
            text = stem[..start].trim_end_matches(['_', ' ']);
        }
    }
    let (title, author) = text
        .split_once(" - ")
        .map(|(title, author)| (title.trim(), strip_date(author.trim())))
        .filter(|(title, author)| !title.is_empty() && !author.is_empty())
        .unwrap_or((if text.is_empty() { stem } else { text }, "未知艺术家"));
    ExtractedMetadata {
        title: title.into(),
        author: author.into(),
        bvid,
        ..Default::default()
    }
}

fn strip_date(text: &str) -> &str {
    if let Some((prefix, date)) = text
        .len()
        .checked_sub(10)
        .and_then(|index| text.split_at_checked(index))
    {
        if date.as_bytes()[4] == b'-'
            && date.as_bytes()[7] == b'-'
            && NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok()
        {
            return prefix.trim_end_matches([' ', '_', '-']);
        }
    }
    text
}

pub(crate) fn external_cover(audio: &Path) -> Option<PathBuf> {
    let directory = audio.parent()?;
    let stem = audio.file_stem()?;
    fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .filter_map(|entry| {
            let path = entry.path();
            let candidate = path.file_stem()?;
            if candidate != stem && !(cfg!(windows) && candidate.eq_ignore_ascii_case(stem)) {
                return None;
            }
            let ext = extension(&path)?;
            let priority = COVER_EXTS.iter().position(|allowed| *allowed == ext)?;
            Some((priority, path))
        })
        .min()
        .map(|(_, path)| path)
}

pub fn extract_metadata(audio_path: &Path, cover_cache_dir: &Path) -> ExtractedMetadata {
    let cover = external_cover(audio_path);
    extract_with_cover(audio_path, cover_cache_dir, cover.as_deref())
}

pub(crate) fn extract_with_cover(
    audio_path: &Path,
    cache_dir: &Path,
    external: Option<&Path>,
) -> ExtractedMetadata {
    let filename = audio_path.file_name().unwrap_or_default().to_string_lossy();
    let mut result = parse_filename_fallback(&filename);
    if let Some(path) = external {
        result.cover_key = match read_external_cover(path)
            .and_then(|data| cache_cover(cache_dir, &data))
        {
            Ok(key) => key,
            Err(error) => {
                tracing::warn!(%error, path = %path.display(), "failed to cache external cover");
                String::new()
            }
        };
    }

    match lofty::read_from_path(audio_path) {
        Ok(audio) => {
            result.duration = audio.properties().duration().as_secs_f64();
            if let Some(tag) = audio.primary_tag().or_else(|| audio.first_tag()) {
                result.title = tagged_text(tag.title()).unwrap_or(result.title);
                result.author = tagged_text(tag.artist()).unwrap_or(result.author);
                result.album = tagged_text(tag.album()).unwrap_or_default();
                if result.cover_key.is_empty() {
                    result.cover_key = tag
                        .pictures()
                        .iter()
                        .find_map(|picture| match cache_cover(cache_dir, picture.data()) {
                            Ok(key) if !key.is_empty() => Some(key),
                            Ok(_) => None,
                            Err(error) => {
                                tracing::warn!(%error, "failed to cache embedded cover");
                                None
                            }
                        })
                        .unwrap_or_default();
                }
            }
        }
        Err(error) => {
            tracing::warn!(%error, path = %audio_path.display(), "using filename metadata")
        }
    }
    result
}

fn tagged_text(text: Option<Cow<'_, str>>) -> Option<String> {
    text.map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn read_external_cover(path: &Path) -> io::Result<Vec<u8>> {
    let mut data = Vec::new();
    File::open(path)?
        .take(MAX_COVER_BYTES + 1)
        .read_to_end(&mut data)?;
    Ok(data)
}

fn cache_cover(cache_dir: &Path, data: &[u8]) -> io::Result<String> {
    let Some(ext) = image_extension(data).filter(|_| data.len() as u64 <= MAX_COVER_BYTES) else {
        return Ok(String::new());
    };
    let key = format!("{}.{}", short_hash(data), ext);
    let target = cache_dir.join(&key);
    if fs::symlink_metadata(&target).is_ok_and(|metadata| metadata.is_file()) {
        return Ok(key);
    }
    fs::create_dir_all(cache_dir)?;
    let mut temp = tempfile::NamedTempFile::new_in(cache_dir)?;
    temp.write_all(data)?;
    match temp.persist_noclobber(&target) {
        Ok(_) => Ok(key),
        Err(error)
            if error.error.kind() == io::ErrorKind::AlreadyExists
                && fs::symlink_metadata(target).is_ok_and(|metadata| metadata.is_file()) =>
        {
            Ok(key)
        }
        Err(error) => Err(error.error),
    }
}

pub(crate) fn image_extension(data: &[u8]) -> Option<&'static str> {
    if data.starts_with(b"\xff\xd8\xff") {
        return Some("jpg");
    }
    if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("png");
    }
    if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        return Some("webp");
    }
    if data.get(4..8) == Some(b"ftyp") && data.len() >= 16 {
        let len = u32::from_be_bytes(data[..4].try_into().ok()?) as usize;
        if data.get(8..12).is_some_and(is_avif_brand)
            || data.get(16..len).is_some_and(|brands| {
                brands
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .any(|brand| is_avif_brand(brand))
            })
        {
            return Some("avif");
        }
    }
    None
}

fn is_avif_brand(brand: &[u8]) -> bool {
    matches!(brand, b"avif" | b"avis")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_fallback_removes_date_and_extracts_bvid() {
        let result = parse_filename_fallback("标题 - 作者 2024-06-01_bv1234567890.mp3");
        assert_eq!(result.title, "标题");
        assert_eq!(result.author, "作者");
        assert_eq!(result.bvid, "BV1234567890");
        let result = parse_filename_fallback("标题.wav");
        assert_eq!(result.title, "标题");
        assert_eq!(result.author, "未知艺术家");
        assert!(result.bvid.is_empty());
    }
}

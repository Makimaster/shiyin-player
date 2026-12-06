pub mod metadata;
pub mod watcher;

use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard, RwLock},
    time::SystemTime,
};

use chrono::Utc;
use serde::Serialize;
use walkdir::WalkDir;

use crate::{
    db::{Database, TrackRecord},
    error::AppError,
};
use metadata::{derive_track_id, extension, extract_with_cover, AUDIO_EXTS, COVER_EXTS};

pub struct LibraryService {
    db: Database,
    cover_cache_dir: PathBuf,
    music_root: Arc<RwLock<PathBuf>>,
    extra_roots: RwLock<Vec<PathBuf>>,
    scan_lock: Mutex<()>,
}

fn checked_index_path(track: &TrackRecord) -> Result<PathBuf, AppError> {
    let expected = Path::new(&track.abs_path);
    let path = checked_file(expected)?;
    if path != expected || derive_track_id(&path) != track.id {
        return Err(AppError::PermissionDenied(
            "track no longer matches its indexed path".into(),
        ));
    }
    Ok(path)
}

fn containing_root<'a>(roots: &'a [PathBuf], path: &Path) -> Option<&'a Path> {
    roots
        .iter()
        .find(|root| path.starts_with(root))
        .map(PathBuf::as_path)
}

fn audio_extension(path: &Path) -> Option<String> {
    extension(path).filter(|ext| AUDIO_EXTS.contains(&ext.as_str()))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportTracksResult {
    pub added: usize,
    pub skipped: usize,
    pub total: u64,
    pub tracks: Vec<TrackRecord>,
}

#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LibraryUpdate {
    pub total: u64,
    pub added: usize,
    pub updated: usize,
    pub removed: usize,
}

impl LibraryUpdate {
    pub fn changed(self) -> bool {
        self.added + self.updated + self.removed > 0
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    #[serde(flatten)]
    pub counts: LibraryUpdate,
    pub tracks: Vec<TrackRecord>,
}

impl LibraryService {
    pub fn new(
        db: Database,
        cover_cache_dir: PathBuf,
        music_root: PathBuf,
        extra_roots: Vec<PathBuf>,
    ) -> Result<Self, AppError> {
        fs::create_dir_all(&music_root)?;
        fs::create_dir_all(&cover_cache_dir)?;
        Ok(Self {
            db,
            cover_cache_dir: cover_cache_dir.canonicalize()?,
            music_root: Arc::new(RwLock::new(music_root.canonicalize()?)),
            extra_roots: RwLock::new(
                extra_roots
                    .iter()
                    .map(fs::canonicalize)
                    .collect::<io::Result<_>>()?,
            ),
            scan_lock: Mutex::new(()),
        })
    }

    pub fn music_root(&self) -> Result<PathBuf, AppError> {
        self.music_root
            .read()
            .map(|root| root.clone())
            .map_err(|_| AppError::Internal("music root lock poisoned".into()))
    }

    pub(crate) fn set_music_root(&self, canonical_root: PathBuf) -> Result<(), AppError> {
        let _scan = self.lock_scan()?;
        *self
            .music_root
            .write()
            .map_err(|_| AppError::Internal("music root lock poisoned".into()))? = canonical_root;
        Ok(())
    }

    pub async fn scan_incremental(self: &Arc<Self>) -> Result<ScanResult, AppError> {
        let library = Arc::clone(self);
        blocking(move || library.scan(true)).await
    }

    pub async fn scan_for_update(self: &Arc<Self>) -> Result<LibraryUpdate, AppError> {
        let library = Arc::clone(self);
        blocking(move || library.scan(false).map(|result| result.counts)).await
    }

    pub(crate) fn scan_published(&self) -> Result<LibraryUpdate, AppError> {
        self.scan(false).map(|result| result.counts)
    }

    pub(crate) fn set_download_root(&self, root: PathBuf) -> Result<(), AppError> {
        fs::create_dir_all(&root)?;
        let root = root.canonicalize()?;
        let _scan = self.lock_scan()?;
        *self
            .extra_roots
            .write()
            .map_err(|_| AppError::Internal("library roots unavailable".into()))? = vec![root];
        Ok(())
    }

    fn roots(&self) -> Result<Vec<PathBuf>, AppError> {
        let mut roots = vec![self.music_root()?];
        for root in self
            .extra_roots
            .read()
            .map_err(|_| AppError::Internal("library roots unavailable".into()))?
            .iter()
        {
            if !roots.contains(root) {
                roots.push(root.clone());
            }
        }
        Ok(roots)
    }

    pub async fn import_tracks(
        self: &Arc<Self>,
        paths: Vec<String>,
    ) -> Result<ImportTracksResult, AppError> {
        let library = Arc::clone(self);
        blocking(move || library.import(paths)).await
    }

    pub async fn remove_track_from_library(
        self: &Arc<Self>,
        track_id: &str,
    ) -> Result<Option<LibraryUpdate>, AppError> {
        let library = Arc::clone(self);
        let track_id = track_id.to_owned();
        blocking(move || {
            let _scan = library.lock_scan()?;
            let Some(track) = library.indexed_track(&track_id)? else {
                return Ok(None);
            };
            let roots = library.roots()?;
            let hidden_at = containing_root(&roots, Path::new(&track.abs_path))
                .map(|_| Utc::now().to_rfc3339());
            library
                .forget_track(&track, hidden_at.as_deref(), || Ok(()))
                .map(Some)
        })
        .await
    }

    pub async fn delete_track_to_trash(
        self: &Arc<Self>,
        track_id: &str,
    ) -> Result<Option<LibraryUpdate>, AppError> {
        let library = Arc::clone(self);
        let track_id = track_id.to_owned();
        blocking(move || {
            library.recycle(&track_id, |path| {
                trash::delete(path).map_err(|error| {
                    AppError::Internal(format!("无法将曲目移至系统回收站：{error}"))
                })
            })
        })
        .await
    }

    pub async fn restore_hidden_tracks(
        self: &Arc<Self>,
    ) -> Result<(LibraryUpdate, usize), AppError> {
        let library = Arc::clone(self);
        blocking(move || {
            let _scan = library.lock_scan()?;
            library
                .scan_locked(false, true)
                .map(|(result, restored)| (result.counts, restored))
        })
        .await
    }

    fn import(&self, paths: Vec<String>) -> Result<ImportTracksResult, AppError> {
        let _scan = self.lock_scan()?;
        let roots = self.roots()?;
        let previous = self.db.get_fingerprints()?;
        let imported = self.db.imported_paths()?;
        let mut seen = HashSet::new();
        let mut records = Vec::new();
        let mut skipped = 0;
        let mut added = 0;
        let added_at = Utc::now().to_rfc3339();
        let mut accept = |path: &Path, directory: Option<&Path>| -> bool {
            let Ok(Some((canonical, metadata))) = regular_file(path) else {
                return false;
            };
            let Some(ext) = audio_extension(&canonical) else {
                return false;
            };
            let Some(abs_path) = canonical.to_str() else {
                return false;
            };
            if directory.is_some_and(|directory| !canonical.starts_with(directory))
                || !seen.insert(canonical.clone())
            {
                return false;
            }
            let root = containing_root(&roots, &canonical);
            let exists = previous.contains_key(abs_path);
            if exists && (root.is_some() || imported.contains(abs_path)) {
                return false;
            }
            let Ok(mtime_ms) = modified_ms(&metadata) else {
                return false;
            };
            records.push((
                self.record(
                    &canonical,
                    root,
                    ext,
                    (metadata.len(), mtime_ms),
                    &added_at,
                    None,
                ),
                root.is_none(),
            ));
            added += usize::from(!exists);
            !exists
        };
        for path in paths {
            let path = Path::new(&path);
            if let Ok(metadata) = fs::symlink_metadata(path) {
                if metadata.is_dir() {
                    let Ok(directory) = path.canonicalize() else {
                        skipped += 1;
                        continue;
                    };
                    for entry in WalkDir::new(&directory)
                        .follow_root_links(false)
                        .follow_links(false)
                    {
                        match entry {
                            Ok(entry)
                                if (entry.file_type().is_file()
                                    || entry.file_type().is_symlink())
                                    && audio_extension(entry.path()).is_some() =>
                            {
                                skipped += usize::from(!accept(entry.path(), Some(&directory)));
                            }
                            Ok(_) => {}
                            Err(_) => skipped += 1,
                        }
                    }
                    continue;
                }
                if metadata.is_file() && audio_extension(path).is_some() && accept(path, None) {
                    continue;
                }
            }
            skipped += 1;
        }
        if !records.is_empty() {
            self.db.commit_import(&records)?;
        }
        let tracks = self.db.list_all()?;
        Ok(ImportTracksResult {
            added,
            skipped,
            total: tracks.len() as u64,
            tracks,
        })
    }

    fn forget_track(
        &self,
        track: &TrackRecord,
        hidden_at: Option<&str>,
        before_commit: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<LibraryUpdate, AppError> {
        let total = self
            .db
            .forget_track(&track.abs_path, hidden_at, before_commit)?;
        Ok(LibraryUpdate {
            total,
            added: 0,
            updated: 0,
            removed: 1,
        })
    }

    fn recycle(
        &self,
        track_id: &str,
        send_to_trash: impl FnOnce(&Path) -> Result<(), AppError>,
    ) -> Result<Option<LibraryUpdate>, AppError> {
        let _scan = self.lock_scan()?;
        let Some(track) = self.indexed_track(track_id)? else {
            return Ok(None);
        };
        self.forget_track(&track, None, || send_to_trash(&checked_index_path(&track)?))
            .map(Some)
    }

    fn lock_scan(&self) -> Result<MutexGuard<'_, ()>, AppError> {
        self.scan_lock
            .lock()
            .map_err(|_| AppError::Internal("scan lock poisoned".into()))
    }

    fn scan(&self, include_tracks: bool) -> Result<ScanResult, AppError> {
        let _scan = self.lock_scan()?;
        self.scan_locked(include_tracks, false)
            .map(|(result, _)| result)
    }

    fn scan_locked(
        &self,
        include_tracks: bool,
        restore_hidden: bool,
    ) -> Result<(ScanResult, usize), AppError> {
        let roots = self.roots()?;
        let imported = self.db.imported_paths()?;
        let hidden = self.db.hidden_paths()?;
        let mut previous = self.db.get_fingerprints()?;
        let mut files = Vec::new();
        let mut covers = HashMap::new();
        let mut unreadable = Vec::new();
        let mut seen = HashSet::new();
        for root in &roots {
            for entry in WalkDir::new(root)
                .follow_root_links(false)
                .follow_links(false)
            {
                let entry = match entry {
                    Ok(entry) => entry,
                    Err(error) => {
                        let path = error.path().unwrap_or(root);
                        if path == root && root == &roots[0] {
                            return Err(AppError::Internal(format!(
                                "cannot scan music directory: {error}"
                            )));
                        }
                        tracing::warn!(%error, "skipping unreadable library entry");
                        unreadable.push(path.to_owned());
                        continue;
                    }
                };
                if !entry.file_type().is_file() {
                    continue;
                }
                let path = entry.into_path();
                if !seen.insert(path.clone()) {
                    continue;
                }
                let Some(ext) = extension(&path) else {
                    continue;
                };
                if AUDIO_EXTS.contains(&ext.as_str()) {
                    files.push((path, ext));
                } else if let Some(priority) = COVER_EXTS.iter().position(|allowed| *allowed == ext)
                {
                    let candidate = (priority, path.clone());
                    let current = covers
                        .entry(cover_slot(&path))
                        .or_insert_with(|| candidate.clone());
                    if candidate < *current {
                        *current = candidate;
                    }
                }
            }
        }
        for path in &imported {
            let path = PathBuf::from(path);
            if seen.insert(path.clone()) {
                if let Some(ext) = audio_extension(&path) {
                    files.push((path, ext));
                }
            }
        }

        let mut counts = LibraryUpdate {
            total: 0,
            added: 0,
            updated: 0,
            removed: 0,
        };
        let mut changes = Vec::new();
        let mut sidecars = Vec::new();
        let mut restored = 0;
        let mut indexed = HashSet::new();
        let added_at = Utc::now().to_rfc3339();
        for (path, ext) in files {
            let (canonical, meta) = match regular_file(&path) {
                Ok(Some(result)) => result,
                Ok(None) => continue,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    tracing::warn!(%error, path = %path.display(), "skipping unreadable audio file");
                    unreadable.push(path);
                    continue;
                }
            };
            let Some(abs_path) = canonical.to_str() else {
                continue;
            };
            let root = containing_root(&roots, &canonical);
            let is_hidden = hidden.contains(abs_path);
            if (root.is_none() && (canonical != path || !imported.contains(abs_path)))
                || (!restore_hidden && is_hidden)
                || extension(&canonical).as_deref() != Some(&ext)
                || !indexed.insert(abs_path.to_owned())
            {
                continue;
            }
            let mtime_ms = match modified_ms(&meta) {
                Ok(time) => time,
                Err(error) => {
                    tracing::warn!(%error, path = %canonical.display(), "cannot read audio modification time");
                    unreadable.push(canonical);
                    continue;
                }
            };
            let old = previous.remove(abs_path);
            let size = meta.len();
            let cover = (|| {
                let root = root?;
                let (_, candidate) = covers.get(&cover_slot(&path))?;
                let (canonical, meta) = regular_file(candidate).ok()??;
                let modified = meta.modified().ok()?;
                (canonical.starts_with(root)
                    && extension(&canonical).is_some_and(|ext| COVER_EXTS.contains(&ext.as_str())))
                .then_some((canonical, modified, meta.len()))
            })();
            let fingerprint = cover
                .as_ref()
                .map_or_else(String::new, |(path, modified, size)| {
                    format!("{}:{modified:?}:{size}", path.display())
                });
            if let Some(old) = &old {
                if old.mtime_ms == mtime_ms
                    && old.size == size
                    && old.sidecar == fingerprint
                    && (old.cover_key.is_empty() || self.resolve_cover_file(&old.cover_key).is_ok())
                {
                    continue;
                }
                counts.updated += 1;
            } else {
                counts.added += 1;
                restored += usize::from(is_hidden);
            }
            changes.push(self.record(
                &canonical,
                root,
                ext,
                (size, mtime_ms),
                &added_at,
                cover.as_ref().map(|(path, _, _)| path.as_path()),
            ));
            sidecars.push((abs_path.to_owned(), fingerprint));
        }
        let removed: Vec<_> = previous
            .into_keys()
            .filter(|path| {
                !unreadable
                    .iter()
                    .any(|parent| Path::new(path).starts_with(parent))
            })
            .collect();
        if !changes.is_empty() || !removed.is_empty() || restore_hidden {
            counts.removed = self
                .db
                .commit_scan(&changes, &sidecars, &removed, restore_hidden)?;
        }
        let tracks = if include_tracks {
            self.db.list_all()?
        } else {
            Vec::new()
        };
        counts.total = if include_tracks {
            tracks.len() as u64
        } else {
            self.db.count()?
        };
        Ok((ScanResult { counts, tracks }, restored))
    }

    fn record(
        &self,
        canonical: &Path,
        root: Option<&Path>,
        ext: String,
        (size, mtime_ms): (u64, i64),
        added_at: &str,
        cover: Option<&Path>,
    ) -> TrackRecord {
        let relative = root
            .and_then(|root| canonical.strip_prefix(root).ok())
            .or_else(|| canonical.file_name().map(Path::new))
            .unwrap_or(canonical);
        let rel_path = relative
            .components()
            .map(|part| part.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let subdir = rel_path.rsplit_once('/').map_or("", |(parent, _)| parent);
        let metadata = extract_with_cover(canonical, &self.cover_cache_dir, cover);
        TrackRecord {
            id: derive_track_id(canonical),
            abs_path: canonical.to_string_lossy().into_owned(),
            subdir: subdir.into(),
            rel_path,
            title: metadata.title,
            author: metadata.author,
            album: metadata.album,
            duration: metadata.duration,
            ext,
            size,
            mtime_ms,
            bvid: metadata.bvid,
            source: "local".into(),
            cover_key: metadata.cover_key,
            added_at: added_at.into(),
        }
    }

    pub fn resolve_playable_track(
        &self,
        track_id: &str,
    ) -> Result<(PathBuf, &'static str), AppError> {
        let track = self
            .indexed_track(track_id)?
            .ok_or_else(|| AppError::NotFound("track".into()))?;
        let path = checked_index_path(&track)?;
        let mime = match extension(&path).as_deref() {
            Some(".mp3") => "audio/mpeg",
            Some(".m4a") => "audio/mp4",
            Some(".aac") => "audio/aac",
            Some(".ogg" | ".opus") => "audio/ogg",
            Some(".wav") => "audio/wav",
            Some(".flac") => "audio/flac",
            Some(".wma") => "audio/x-ms-wma",
            _ => {
                return Err(AppError::PermissionDenied(
                    "unsupported audio extension".into(),
                ))
            }
        };
        Ok((path, mime))
    }

    fn indexed_track(&self, track_id: &str) -> Result<Option<TrackRecord>, AppError> {
        if !is_hash_key(track_id) {
            return Err(AppError::InvalidInput("invalid track ID".into()));
        }
        let Some(track) = self.db.get_by_id(track_id)? else {
            return Ok(None);
        };
        let path = Path::new(&track.abs_path);
        if !path.is_absolute()
            || audio_extension(path).is_none()
            || derive_track_id(path) != track_id
        {
            return Err(AppError::PermissionDenied(
                "invalid indexed audio path".into(),
            ));
        }
        if containing_root(&self.roots()?, path).is_none()
            && !self.db.is_imported(&track.abs_path)?
        {
            return Err(AppError::PermissionDenied(
                "track is outside the music directories".into(),
            ));
        }
        Ok(Some(track))
    }

    pub fn resolve_cover_file(&self, cover_key: &str) -> Result<(PathBuf, &'static str), AppError> {
        let (hash, ext) = cover_key
            .split_once('.')
            .filter(|(hash, _)| is_hash_key(hash))
            .ok_or_else(|| AppError::InvalidInput("invalid cover key".into()))?;
        let _ = hash;
        let mime = match ext {
            "jpg" => "image/jpeg",
            "png" => "image/png",
            "webp" => "image/webp",
            "avif" => "image/avif",
            _ => return Err(AppError::InvalidInput("invalid cover extension".into())),
        };
        let expected = self.cover_cache_dir.join(cover_key);
        let path = checked_file(&expected)?;
        if path != expected {
            return Err(AppError::PermissionDenied(
                "cover is outside its cache entry".into(),
            ));
        }
        Ok((path, mime))
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    task: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tokio::task::spawn_blocking(task)
        .await
        .map_err(|error| AppError::Internal(format!("library worker: {error}")))?
}

fn cover_slot(path: &Path) -> (PathBuf, String) {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    let stem = if cfg!(windows) {
        stem.to_ascii_lowercase()
    } else {
        stem.into_owned()
    };
    (path.parent().unwrap_or(Path::new("")).to_owned(), stem)
}

fn modified_ms(metadata: &fs::Metadata) -> io::Result<i64> {
    let millis = match metadata.modified()?.duration_since(SystemTime::UNIX_EPOCH) {
        Ok(duration) => duration.as_millis() as i128,
        Err(error) => -(error.duration().as_millis() as i128),
    };
    i64::try_from(millis).map_err(io::Error::other)
}

fn is_hash_key(key: &str) -> bool {
    key.len() == 16
        && key
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

fn checked_file(path: &Path) -> Result<PathBuf, AppError> {
    regular_file(path)?
        .map(|(path, _)| path)
        .ok_or_else(|| AppError::PermissionDenied("not a regular file".into()))
}

fn regular_file(path: &Path) -> io::Result<Option<(PathBuf, fs::Metadata)>> {
    if !fs::symlink_metadata(path)?.is_file() {
        return Ok(None);
    }
    let canonical = path.canonicalize()?;
    let metadata = fs::symlink_metadata(&canonical)?;
    Ok(metadata.is_file().then_some((canonical, metadata)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recycling_checks_path_before_deleting_and_cleans_the_import_index_after_success() {
        let dir = tempfile::tempdir().unwrap();
        let db = Database::open_in_memory().unwrap();
        let root = dir.path().join("music");
        let library =
            LibraryService::new(db.clone(), dir.path().join("covers"), root.clone(), vec![])
                .unwrap();
        fs::write(root.join("scanned.mp3"), b"audio").unwrap();
        let external = dir.path().join("imported.mp3");
        fs::write(&external, b"audio").unwrap();
        let result = library
            .import(vec![external.to_str().unwrap().into()])
            .unwrap();
        let imported = result.tracks[0].clone();
        let not_imported = dir.path().join("private.mp3");
        fs::write(&not_imported, b"private").unwrap();
        let not_imported = not_imported.canonicalize().unwrap();
        let mut forged = imported.clone();
        forged.id = derive_track_id(&not_imported);
        forged.abs_path = not_imported.to_str().unwrap().into();
        db.upsert_batch(&[forged.clone()]).unwrap();

        assert!(matches!(
            library.recycle("../bad", |_| panic!("invalid ID reached recycler")),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            library.recycle(&forged.id, |_| panic!("unauthorized path reached recycler")),
            Err(AppError::PermissionDenied(_))
        ));
        let unsupported = library.music_root().unwrap().join("private.txt");
        fs::write(&unsupported, b"private").unwrap();
        let unsupported = unsupported.canonicalize().unwrap();
        forged.id = derive_track_id(&unsupported);
        forged.abs_path = unsupported.to_str().unwrap().into();
        db.upsert_batch(&[forged.clone()]).unwrap();
        assert!(matches!(
            library.recycle(&forged.id, |_| panic!("unsupported file reached recycler")),
            Err(AppError::PermissionDenied(_))
        ));
        assert!(library
            .recycle(&imported.id, |_| Err(AppError::Internal(
                "simulated failure".into()
            )))
            .is_err());
        assert!(library.resolve_playable_track(&imported.id).is_ok());

        let recycled = dir.path().join("recycled");
        let update = library
            .recycle(&imported.id, |path| {
                assert_eq!(path, external.canonicalize().unwrap());
                fs::rename(path, &recycled)?;
                Ok(())
            })
            .unwrap()
            .unwrap();
        assert_eq!(update.removed, 1);
        assert_eq!(fs::read(recycled).unwrap(), b"audio");
        assert!(db.get_by_id(&imported.id).unwrap().is_none());
        fs::write(external, b"new audio").unwrap();
        let result = library.scan(true).unwrap();
        assert_eq!(result.tracks.len(), 1);
        assert_eq!(result.tracks[0].rel_path, "scanned.mp3");

        let scanned = &result.tracks[0];
        let moved_scanned = dir.path().join("recycled-scanned");
        assert!(library
            .recycle(&scanned.id, |path| Ok(fs::rename(path, &moved_scanned)?))
            .unwrap()
            .is_some());
        assert_eq!(library.scan(true).unwrap().counts.total, 0);
        fs::rename(moved_scanned, root.join("scanned.mp3")).unwrap();
        assert_eq!(library.scan(true).unwrap().tracks[0].id, scanned.id);
    }
}

use std::collections::{HashMap, HashSet};

use rusqlite::{params, Connection, OptionalExtension, Row, Transaction};
use serde::Serialize;

use super::Database;
use crate::error::AppError;

#[derive(Debug, Clone, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TrackRecord {
    pub id: String,
    #[serde(skip)]
    pub abs_path: String,
    pub rel_path: String,
    pub subdir: String,
    pub title: String,
    pub author: String,
    pub album: String,
    pub duration: f64,
    pub ext: String,
    pub size: u64,
    pub mtime_ms: i64,
    pub bvid: String,
    pub source: String,
    pub cover_key: String,
    pub added_at: String,
}

fn list_rows(
    connection: &Connection,
    offset: u32,
    limit: Option<u32>,
) -> rusqlite::Result<Vec<TrackRecord>> {
    let mut statement = connection.prepare(&format!(
        "SELECT {COLUMNS} FROM tracks {ORDER} LIMIT ?1 OFFSET ?2"
    ))?;
    let rows = statement.query_map(params![limit.map_or(-1, i64::from), offset], track_row)?;
    rows.collect()
}

pub struct TrackFingerprint {
    pub mtime_ms: i64,
    pub size: u64,
    pub cover_key: String,
    pub(crate) sidecar: String,
}

const COLUMNS: &str = "id, abs_path, rel_path, subdir, title, author, album, duration,
    ext, size, mtime_ms, bvid, source, cover_key, added_at";
const ORDER: &str = "ORDER BY subdir ASC, lower(title) ASC, id ASC";

fn track_row(row: &Row<'_>) -> rusqlite::Result<TrackRecord> {
    Ok(TrackRecord {
        id: row.get(0)?,
        abs_path: row.get(1)?,
        rel_path: row.get(2)?,
        subdir: row.get(3)?,
        title: row.get(4)?,
        author: row.get(5)?,
        album: row.get(6)?,
        duration: row.get(7)?,
        ext: row.get(8)?,
        size: row.get(9)?,
        mtime_ms: row.get(10)?,
        bvid: row.get(11)?,
        source: row.get(12)?,
        cover_key: row.get(13)?,
        added_at: row.get(14)?,
    })
}

fn like_pattern(value: &str) -> String {
    let mut escaped = String::from("%");
    for ch in value.trim().to_lowercase().chars() {
        if matches!(ch, '%' | '_' | '\\') {
            escaped.push('\\');
        }
        escaped.push(ch);
    }
    escaped.push('%');
    escaped
}

impl Database {
    pub(crate) fn find_exact_track(
        &self,
        title: &str,
        author: &str,
    ) -> Result<Option<TrackRecord>, AppError> {
        Ok(self.connection()?.query_row(
            &format!("SELECT {COLUMNS} FROM tracks WHERE unicode_lower(title) = ?1 AND unicode_lower(author) = ?2 {ORDER} LIMIT 1"),
            params![title.trim().to_lowercase(), author.trim().to_lowercase()],
            track_row,
        ).optional()?)
    }
    pub fn get_fingerprints(&self) -> Result<HashMap<String, TrackFingerprint>, AppError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare("SELECT t.abs_path, mtime_ms, size, cover_key,
            coalesce(fingerprint, '') FROM tracks t LEFT JOIN track_sidecars s ON t.abs_path = s.abs_path")?;
        let rows = statement.query_map([], |row| {
            Ok((
                row.get(0)?,
                TrackFingerprint {
                    mtime_ms: row.get(1)?,
                    size: row.get(2)?,
                    cover_key: row.get(3)?,
                    sidecar: row.get(4)?,
                },
            ))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn upsert_batch(&self, tracks: &[TrackRecord]) -> Result<(), AppError> {
        self.commit_scan(tracks, &[], &[], false).map(|_| ())
    }

    pub fn delete_by_abs_paths(&self, paths: &[String]) -> Result<usize, AppError> {
        self.commit_scan(&[], &[], paths, false)
    }

    pub(crate) fn commit_scan(
        &self,
        tracks: &[TrackRecord],
        sidecars: &[(String, String)],
        removed: &[String],
        restore_hidden: bool,
    ) -> Result<usize, AppError> {
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        if restore_hidden {
            tx.execute("DELETE FROM hidden_tracks", [])?;
        }
        let removed = {
            let mut delete = tx.prepare("DELETE FROM tracks WHERE abs_path = ?1")?;
            removed.iter().try_fold(0, |sum, path| {
                delete.execute([path]).map(|count| sum + count)
            })?
        };
        upsert(&tx, tracks)?;
        {
            let mut statement = tx.prepare(
                "INSERT INTO track_sidecars VALUES (?1, ?2)
                ON CONFLICT(abs_path) DO UPDATE SET fingerprint = excluded.fingerprint",
            )?;
            for (path, fingerprint) in sidecars {
                statement.execute(params![path, fingerprint])?;
            }
        }
        tx.commit()?;
        Ok(removed)
    }

    pub(crate) fn imported_paths(&self) -> Result<HashSet<String>, AppError> {
        self.read_paths("SELECT abs_path FROM imported_tracks")
    }

    pub(crate) fn hidden_paths(&self) -> Result<HashSet<String>, AppError> {
        self.read_paths("SELECT abs_path FROM hidden_tracks")
    }

    fn read_paths(&self, sql: &str) -> Result<HashSet<String>, AppError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(sql)?;
        let rows = statement.query_map([], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub(crate) fn is_imported(&self, path: &str) -> Result<bool, AppError> {
        Ok(self.connection()?.query_row(
            "SELECT EXISTS(SELECT 1 FROM imported_tracks WHERE abs_path = ?1)",
            [path],
            |row| row.get(0),
        )?)
    }

    pub(crate) fn commit_import(&self, tracks: &[(TrackRecord, bool)]) -> Result<(), AppError> {
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        {
            let mut unhide = tx.prepare("DELETE FROM hidden_tracks WHERE abs_path = ?1")?;
            for (track, _) in tracks {
                unhide.execute([&track.abs_path])?;
            }
            let mut register = tx.prepare(
                "INSERT INTO imported_tracks(abs_path, added_at) VALUES (?1, ?2)
                 ON CONFLICT(abs_path) DO NOTHING",
            )?;
            for (track, outside_roots) in tracks {
                if *outside_roots {
                    register.execute(params![track.abs_path, track.added_at])?;
                }
            }
        }
        upsert(&tx, tracks.iter().map(|(track, _)| track))?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn forget_track(
        &self,
        path: &str,
        hidden_at: Option<&str>,
        before_commit: impl FnOnce() -> Result<(), AppError>,
    ) -> Result<u64, AppError> {
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        tx.execute("DELETE FROM imported_tracks WHERE abs_path = ?1", [path])?;
        if let Some(hidden_at) = hidden_at {
            tx.execute(
                "INSERT INTO hidden_tracks(abs_path, hidden_at) VALUES (?1, ?2)
                 ON CONFLICT(abs_path) DO UPDATE SET hidden_at = excluded.hidden_at",
                params![path, hidden_at],
            )?;
        } else {
            tx.execute("DELETE FROM hidden_tracks WHERE abs_path = ?1", [path])?;
        }
        tx.execute("DELETE FROM tracks WHERE abs_path = ?1", [path])?;
        let total = tx.query_row("SELECT count(*) FROM tracks", [], |row| row.get(0))?;
        before_commit()?;
        tx.commit()?;
        Ok(total)
    }

    pub fn get_by_id(&self, id: &str) -> Result<Option<TrackRecord>, AppError> {
        Ok(self
            .connection()?
            .query_row(
                &format!("SELECT {COLUMNS} FROM tracks WHERE id = ?1"),
                [id],
                track_row,
            )
            .optional()?)
    }

    pub fn count(&self) -> Result<u64, AppError> {
        Ok(self
            .connection()?
            .query_row("SELECT count(*) FROM tracks", [], |row| row.get(0))?)
    }

    pub fn list(&self, offset: u32, limit: u32) -> Result<Vec<TrackRecord>, AppError> {
        self.list_with_limit(offset, Some(limit.min(2000)))
    }

    pub(crate) fn list_all(&self) -> Result<Vec<TrackRecord>, AppError> {
        self.list_with_limit(0, None)
    }

    fn list_with_limit(
        &self,
        offset: u32,
        limit: Option<u32>,
    ) -> Result<Vec<TrackRecord>, AppError> {
        let connection = self.connection()?;
        Ok(list_rows(&connection, offset, limit)?)
    }

    pub(crate) fn page(
        &self,
        offset: u32,
        limit: u32,
    ) -> Result<(u64, Vec<TrackRecord>), AppError> {
        let connection = self.connection()?;
        let total = connection.query_row("SELECT count(*) FROM tracks", [], |row| row.get(0))?;
        Ok((
            total,
            list_rows(&connection, offset, Some(limit.min(2000)))?,
        ))
    }

    pub fn search(
        &self,
        query: &str,
        title: &str,
        author: &str,
        subdir: &str,
        limit: u32,
    ) -> Result<Vec<TrackRecord>, AppError> {
        let connection = self.connection()?;
        let mut statement = connection.prepare(&format!("SELECT {COLUMNS} FROM tracks WHERE
            (unicode_lower(title) LIKE ?1 ESCAPE '\\' OR unicode_lower(author) LIKE ?1 ESCAPE '\\'
                OR unicode_lower(album) LIKE ?1 ESCAPE '\\' OR unicode_lower(rel_path) LIKE ?1 ESCAPE '\\')
            AND unicode_lower(title) LIKE ?2 ESCAPE '\\' AND unicode_lower(author) LIKE ?3 ESCAPE '\\'
            AND unicode_lower(subdir) LIKE ?4 ESCAPE '\\' {ORDER} LIMIT ?5"))?;
        let rows = statement.query_map(
            params![
                like_pattern(query),
                like_pattern(title),
                like_pattern(author),
                like_pattern(subdir),
                limit.min(2000)
            ],
            track_row,
        )?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}

fn upsert<'a>(
    tx: &Transaction<'_>,
    tracks: impl IntoIterator<Item = &'a TrackRecord>,
) -> rusqlite::Result<()> {
    let mut statement = tx.prepare(&format!("INSERT INTO tracks ({COLUMNS})
        VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)
        ON CONFLICT(abs_path) DO UPDATE SET rel_path=excluded.rel_path, subdir=excluded.subdir,
        title=excluded.title, author=excluded.author, album=excluded.album, duration=excluded.duration,
        ext=excluded.ext, size=excluded.size, mtime_ms=excluded.mtime_ms, bvid=excluded.bvid,
        source=excluded.source, cover_key=excluded.cover_key"))?;
    for t in tracks {
        statement.execute(params![
            t.id,
            t.abs_path,
            t.rel_path,
            t.subdir,
            t.title,
            t.author,
            t.album,
            t.duration,
            t.ext,
            t.size,
            t.mtime_ms,
            t.bvid,
            t.source,
            t.cover_key,
            t.added_at
        ])?;
    }
    Ok(())
}

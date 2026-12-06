CREATE TABLE tracks (
    id TEXT PRIMARY KEY,
    abs_path TEXT UNIQUE NOT NULL,
    rel_path TEXT NOT NULL,
    subdir TEXT NOT NULL,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    album TEXT NOT NULL,
    duration REAL NOT NULL,
    ext TEXT NOT NULL,
    size INTEGER NOT NULL,
    mtime_ms INTEGER NOT NULL,
    bvid TEXT NOT NULL DEFAULT '',
    source TEXT NOT NULL,
    cover_key TEXT NOT NULL,
    added_at TEXT NOT NULL
);
CREATE INDEX idx_tracks_subdir ON tracks(subdir);
CREATE INDEX idx_tracks_title ON tracks(title);
CREATE INDEX idx_tracks_author ON tracks(author);

CREATE TABLE track_sidecars (
    abs_path TEXT PRIMARY KEY REFERENCES tracks(abs_path) ON DELETE CASCADE,
    fingerprint TEXT NOT NULL
);

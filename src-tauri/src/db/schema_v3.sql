CREATE TABLE imported_tracks (
    abs_path TEXT PRIMARY KEY,
    added_at TEXT NOT NULL
);

CREATE TABLE hidden_tracks (
    abs_path TEXT PRIMARY KEY,
    hidden_at TEXT NOT NULL
);

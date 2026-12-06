CREATE TABLE download_jobs (
    id TEXT PRIMARY KEY,
    bvid TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('queued','downloading','transcoding','completed','failed','cancelled')),
    progress REAL NOT NULL CHECK (progress BETWEEN 0 AND 100),
    track_json TEXT,
    error TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);
CREATE INDEX idx_download_jobs_status ON download_jobs(status, created_at);

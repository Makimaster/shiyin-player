use chrono::Utc;
use rusqlite::{params, Row};
use serde::Serialize;

use super::{Database, TrackRecord};
use crate::{bili::validate_bvid, error::AppError};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum JobStatus {
    Queued,
    Downloading,
    Transcoding,
    Completed,
    Failed,
    Cancelled,
}

impl JobStatus {
    fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Downloading => "downloading",
            Self::Transcoding => "transcoding",
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Cancelled => "cancelled",
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadJobDto {
    pub id: String,
    pub bvid: String,
    pub status: JobStatus,
    pub progress: f64,
    pub track: Option<TrackRecord>,
    pub error: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn read(row: &Row<'_>) -> rusqlite::Result<DownloadJobDto> {
    let status: String = row.get(2)?;
    let status = match status.as_str() {
        "queued" => JobStatus::Queued,
        "downloading" => JobStatus::Downloading,
        "transcoding" => JobStatus::Transcoding,
        "completed" => JobStatus::Completed,
        "failed" => JobStatus::Failed,
        "cancelled" => JobStatus::Cancelled,
        _ => return Err(rusqlite::Error::InvalidQuery),
    };
    let track: Option<String> = row.get(4)?;
    let track = track
        .map(|json| serde_json::from_str(&json))
        .transpose()
        .map_err(|error| {
            rusqlite::Error::FromSqlConversionFailure(
                4,
                rusqlite::types::Type::Text,
                Box::new(error),
            )
        })?;
    Ok(DownloadJobDto {
        id: row.get(0)?,
        bvid: row.get(1)?,
        status,
        progress: row.get(3)?,
        track,
        error: row.get(5)?,
        created_at: row.get(6)?,
        updated_at: row.get(7)?,
    })
}

const SELECT: &str =
    "SELECT id,bvid,status,progress,track_json,error,created_at,updated_at FROM download_jobs";

impl Database {
    pub fn enqueue_jobs(&self, bvids: &[String]) -> Result<Vec<DownloadJobDto>, AppError> {
        if !(1..=20).contains(&bvids.len()) {
            return Err(AppError::InvalidInput("每次提交 1 至 20 个 BVID".into()));
        }
        let ids = bvids
            .iter()
            .map(|id| validate_bvid(id))
            .collect::<Result<Vec<_>, _>>()?;
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        let mut jobs = Vec::new();
        for bvid in ids {
            let now = Utc::now().to_rfc3339();
            let id = uuid::Uuid::new_v4().to_string();
            tx.execute(
                "INSERT INTO download_jobs VALUES (?1,?2,'queued',0,NULL,NULL,?3,?3)",
                params![id, bvid, now],
            )?;
            jobs.push(DownloadJobDto {
                id,
                bvid,
                status: JobStatus::Queued,
                progress: 0.0,
                track: None,
                error: None,
                created_at: now.clone(),
                updated_at: now,
            });
        }
        prune(&tx)?;
        tx.commit()?;
        Ok(jobs)
    }

    pub fn list_jobs(&self) -> Result<Vec<DownloadJobDto>, AppError> {
        let connection = self.connection()?;
        let mut statement =
            connection.prepare(&format!("{SELECT} ORDER BY created_at DESC, rowid DESC"))?;
        let rows = statement
            .query_map([], read)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn get_job(&self, id: &str) -> Result<DownloadJobDto, AppError> {
        match self
            .connection()?
            .query_row(&format!("{SELECT} WHERE id=?1"), [id], read)
        {
            Err(rusqlite::Error::QueryReturnedNoRows) => Err(AppError::NotFound("下载任务".into())),
            result => Ok(result?),
        }
    }

    pub fn recover_jobs(&self) -> Result<(), AppError> {
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        tx.execute("UPDATE download_jobs SET status='failed', error='上次运行中断，可以重试', updated_at=?1 WHERE status IN ('queued','downloading','transcoding')", [Utc::now().to_rfc3339()])?;
        prune(&tx)?;
        tx.commit()?;
        Ok(())
    }

    pub(crate) fn update_job(&self, job: &DownloadJobDto) -> Result<(), AppError> {
        let mut connection = self.connection()?;
        let tx = connection.transaction()?;
        let track = job
            .track
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|_| AppError::Internal("下载曲目序列化失败".into()))?;
        let count = tx.execute("UPDATE download_jobs SET status=?2,progress=?3,track_json=?4,error=?5,updated_at=?6 WHERE id=?1",
            params![job.id,job.status.as_str(),job.progress,track,job.error,job.updated_at])?;
        if count == 0 {
            return Err(AppError::NotFound("下载任务".into()));
        }
        prune(&tx)?;
        tx.commit()?;
        Ok(())
    }
}

fn prune(connection: &rusqlite::Connection) -> rusqlite::Result<()> {
    connection.execute(
        "DELETE FROM download_jobs WHERE status IN ('completed','failed','cancelled') AND id NOT IN
        (SELECT id FROM download_jobs ORDER BY created_at DESC,rowid DESC LIMIT 200)",
        [],
    )?;
    Ok(())
}

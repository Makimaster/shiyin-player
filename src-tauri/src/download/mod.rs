mod transfer;

use std::{
    collections::HashMap,
    path::PathBuf,
    sync::{Arc, Mutex},
    time::Duration,
};

use chrono::Utc;
use tokio::sync::Notify;
use tokio_util::sync::CancellationToken;

use crate::{
    bili::BiliClient,
    config::ConfigService,
    db::{Database, DownloadJobDto, JobStatus},
    error::AppError,
    library::{blocking, LibraryService, LibraryUpdate},
};

pub struct DownloadManager {
    db: Database,
    bili: Arc<BiliClient>,
    library: Arc<LibraryService>,
    config: Arc<ConfigService>,
    queue: Mutex<Queue>,
    idle: Notify,
    on_job: Box<dyn Fn(DownloadJobDto) + Send + Sync>,
    on_library: Box<dyn Fn(LibraryUpdate) + Send + Sync>,
}

#[derive(Default)]
struct Queue {
    active: HashMap<String, CancellationToken>,
    stopped: bool,
    root: Option<PathBuf>,
    concurrency: u8,
}

impl DownloadManager {
    pub fn new(
        db: Database,
        bili: Arc<BiliClient>,
        library: Arc<LibraryService>,
        config: Arc<ConfigService>,
        on_job: impl Fn(DownloadJobDto) + Send + Sync + 'static,
        on_library: impl Fn(LibraryUpdate) + Send + Sync + 'static,
    ) -> Result<Arc<Self>, AppError> {
        let (dir, concurrency, _) = config.download_settings()?;
        std::fs::create_dir_all(&dir)?;
        let dir = dir.canonicalize()?;
        library.set_download_root(dir.clone())?;
        db.recover_jobs()?;
        Ok(Arc::new(Self {
            db,
            bili,
            library,
            config,
            queue: Mutex::new(Queue {
                root: Some(dir),
                concurrency,
                ..Default::default()
            }),
            idle: Notify::new(),
            on_job: Box::new(on_job),
            on_library: Box::new(on_library),
        }))
    }

    pub fn list(&self) -> Result<Vec<DownloadJobDto>, AppError> {
        self.db.list_jobs()
    }

    pub async fn enqueue(
        self: &Arc<Self>,
        bvids: Vec<String>,
    ) -> Result<Vec<DownloadJobDto>, AppError> {
        let this = self.clone();
        let jobs = blocking(move || {
            let queue = this.queue.lock().map_err(|_| unavailable())?;
            ensure_running(&queue)?;
            let jobs = this.db.enqueue_jobs(&bvids)?;
            for job in &jobs {
                (this.on_job)(job.clone());
            }
            Ok(jobs)
        })
        .await?;
        self.pump().await?;
        Ok(jobs)
    }

    pub async fn retry(self: &Arc<Self>, id: String) -> Result<DownloadJobDto, AppError> {
        let this = self.clone();
        let job = blocking(move || {
            let queue = this.queue.lock().map_err(|_| unavailable())?;
            ensure_running(&queue)?;
            let mut job = this.db.get_job(&id)?;
            if !matches!(job.status, JobStatus::Failed | JobStatus::Cancelled)
                || queue.active.contains_key(&id)
            {
                return Err(AppError::InvalidInput("仅可重试失败或已取消的下载".into()));
            }
            job.track = None;
            this.update(&mut job, JobStatus::Queued, 0.0, None)?;
            Ok(job)
        })
        .await?;
        self.pump().await?;
        Ok(job)
    }

    pub fn cancel(&self, id: &str) -> Result<bool, AppError> {
        let queue = self.queue.lock().map_err(|_| unavailable())?;
        let mut job = self.db.get_job(id)?;
        if let Some(token) = queue.active.get(id) {
            if matches!(job.status, JobStatus::Downloading | JobStatus::Transcoding) {
                token.cancel();
                return Ok(true);
            }
        } else if job.status == JobStatus::Queued {
            self.update(&mut job, JobStatus::Cancelled, 0.0, Some("下载已取消"))?;
            return Ok(true);
        }
        Ok(false)
    }

    pub fn apply_settings(&self, dir: PathBuf, concurrency: u8) -> Result<bool, AppError> {
        std::fs::create_dir_all(&dir)?;
        let dir = dir.canonicalize()?;
        let mut queue = self.queue.lock().map_err(|_| unavailable())?;
        ensure_running(&queue)?;
        let changed = queue.root.as_ref() != Some(&dir);
        if changed {
            self.library.set_download_root(dir.clone())?;
            queue.root = Some(dir);
        }
        queue.concurrency = concurrency.clamp(1, 8);
        Ok(changed)
    }

    pub async fn settings_changed(self: &Arc<Self>, rescan: bool) {
        if rescan {
            self.notify_library().await;
        }
        if self.pump().await.is_err() {
            tracing::warn!("could not schedule queued downloads");
        }
    }

    pub fn shutdown(&self) {
        if let Ok(mut queue) = self.queue.lock() {
            queue.stopped = true;
            for token in queue.active.values() {
                token.cancel();
            }
        }
    }

    pub async fn wait_idle(&self) {
        loop {
            let idle = self.idle.notified();
            if self.queue.lock().is_ok_and(|queue| queue.active.is_empty()) {
                break;
            }
            idle.await;
        }
    }

    // Starts one dispatcher per scheduling request. Claiming jobs is serialized with cancel and retry.
    async fn pump(self: &Arc<Self>) -> Result<(), AppError> {
        let this = self.clone();
        let runtime = tokio::runtime::Handle::current();
        blocking(move || {
            let mut queue = this.queue.lock().map_err(|_| unavailable())?;
            if queue.stopped {
                return Ok(());
            }
            let slots = usize::from(queue.concurrency).saturating_sub(queue.active.len());
            if slots == 0 {
                return Ok(());
            }
            let jobs = this.db.list_jobs()?;
            for mut job in jobs
                .into_iter()
                .rev()
                .filter(|job| job.status == JobStatus::Queued)
                .take(slots)
            {
                let root = queue.root.clone().ok_or_else(unavailable)?;
                let token = CancellationToken::new();
                this.update(&mut job, JobStatus::Downloading, 0.0, None)?;
                queue.active.insert(job.id.clone(), token.clone());
                let manager = this.clone();
                runtime.spawn(async move {
                    manager.run(job, root, token).await;
                });
            }
            Ok(())
        })
        .await
    }

    async fn run(
        self: Arc<Self>,
        mut job: DownloadJobDto,
        root: PathBuf,
        token: CancellationToken,
    ) {
        let id = job.id.clone();
        let transfer = tokio::select! {
            biased;
            _ = token.cancelled() => None,
            result = tokio::time::timeout(Duration::from_secs(30 * 60), self.transfer(&mut job, &root)) => {
                Some(result.unwrap_or_else(|_| Err(AppError::Internal("下载超时".into()))))
            }
        };
        let manager = self.clone();
        let completed = blocking(move || {
            let mut queue = manager.queue.lock().map_err(|_| unavailable())?;
            let result = if let Some(transfer) = transfer.filter(|_| !token.is_cancelled()) {
                match transfer {
                    Ok(files) if queue.root.as_ref() == Some(&root) => {
                        match files.publish(&manager.library, &manager.db, &mut job, &manager) {
                            Ok(()) => Ok(()),
                            Err(_) => {
                                let progress = job.progress;
                                manager.update(
                                    &mut job,
                                    JobStatus::Failed,
                                    progress,
                                    Some("无法保存或索引下载文件，可以重试"),
                                )
                            }
                        }
                    }
                    result => {
                        let message = if result.is_ok() {
                            "下载目录已变更，可以重试"
                        } else {
                            "下载失败或超时，可以重试"
                        };
                        let progress = job.progress;
                        manager.update(&mut job, JobStatus::Failed, progress, Some(message))
                    }
                }
            } else {
                let progress = job.progress;
                manager.update(&mut job, JobStatus::Cancelled, progress, Some("下载已取消"))
            };
            queue.active.remove(&id);
            manager.idle.notify_one();
            result
        })
        .await;
        if completed.is_err() {
            tracing::warn!("could not update download status");
        }
        // Avoid recursive opaque futures between the dispatcher and each worker.
        self.schedule();
    }

    fn schedule(self: &Arc<Self>) {
        let this = self.clone();
        tokio::spawn(async move {
            if this.pump().await.is_err() {
                tracing::warn!("could not schedule queued downloads");
            }
        });
    }

    async fn notify_library(&self) {
        match self.library.scan_for_update().await {
            Ok(update) if update.changed() => (self.on_library)(update),
            Ok(_) => {}
            Err(_) => tracing::warn!("could not refresh library after download change"),
        }
    }

    fn update(
        &self,
        job: &mut DownloadJobDto,
        status: JobStatus,
        progress: f64,
        error: Option<&str>,
    ) -> Result<(), AppError> {
        job.status = status;
        job.progress = progress.clamp(0.0, 100.0);
        job.error = error.map(str::to_owned);
        job.updated_at = Utc::now().to_rfc3339();
        self.db.update_job(job)?;
        (self.on_job)(job.clone());
        Ok(())
    }
}

fn ensure_running(queue: &Queue) -> Result<(), AppError> {
    if queue.stopped {
        Err(unavailable())
    } else {
        Ok(())
    }
}
fn unavailable() -> AppError {
    AppError::Internal("下载队列不可用".into())
}

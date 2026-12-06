use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use chrono::Local;
use tokio::{fs, io::AsyncWriteExt, process::Command};

use super::DownloadManager;
use crate::{
    bili::BiliVideoInfo,
    db::{Database, DownloadJobDto, JobStatus},
    error::AppError,
    library::{
        metadata::{derive_track_id, image_extension},
        LibraryService,
    },
};

pub(super) struct Files {
    audio: tempfile::TempPath,
    cover: Option<(tempfile::TempPath, &'static str)>,
    destination: PathBuf,
    info: BiliVideoInfo,
}

impl DownloadManager {
    pub(super) async fn transfer(
        &self,
        job: &mut DownloadJobDto,
        root: &Path,
    ) -> Result<Files, AppError> {
        let info = self.bili.get_video_info(&job.bvid).await?;
        let mut response = self.bili.open_for_video(&info, None).await?.response;
        if response.status() != reqwest::StatusCode::OK {
            return Err(failed());
        }
        let total = response.content_length();
        let date_dir = root.join(Local::now().format("%Y-%m-%d").to_string());
        fs::create_dir_all(&date_dir).await?;
        let date_dir = fs::canonicalize(&date_dir).await?;
        if !date_dir.starts_with(root) {
            return Err(failed());
        }

        let (file, audio) = tempfile::Builder::new()
            .prefix(".shiyin-")
            .suffix(".part")
            .tempfile_in(&date_dir)?
            .into_parts();
        let mut file = fs::File::from_std(file);
        let mut written = 0_u64;
        let mut last = Instant::now();
        while let Some(bytes) = response.chunk().await.map_err(|_| failed())? {
            file.write_all(&bytes).await?;
            written += bytes.len() as u64;
            if let Some(total) = total.filter(|&total| total > 0) {
                let progress = (90.0 * written as f64 / total as f64).min(90.0);
                if progress > job.progress
                    && (last.elapsed() >= Duration::from_millis(200)
                        || progress - job.progress >= 5.0)
                {
                    self.update(job, JobStatus::Downloading, progress, None)?;
                    last = Instant::now();
                }
            }
        }
        if written == 0 || total.is_some_and(|total| total != written) {
            return Err(failed());
        }
        file.sync_all().await?;
        drop(file);
        self.update(job, JobStatus::Downloading, 90.0, None)?;

        let ffmpeg = self.config.download_settings()?.2;
        let (audio, ext) = if let Some(bin) = ffmpeg {
            self.update(job, JobStatus::Transcoding, 92.0, None)?;
            let converted = tempfile::Builder::new()
                .prefix(".shiyin-mp3-")
                .suffix(".part")
                .tempfile_in(&date_dir)?
                .into_temp_path();
            if transcode(&bin, &audio, &converted, &info).await {
                (converted, "mp3")
            } else {
                (audio, "m4a")
            }
        } else {
            (audio, "m4a")
        };

        let cover = if info.cover.is_empty() {
            None
        } else {
            match self.bili.cover_bytes(&info.cover).await {
                Ok(bytes) => {
                    if let Some(ext) = image_extension(&bytes) {
                        let (file, path) = tempfile::Builder::new()
                            .prefix(".shiyin-cover-")
                            .suffix(".part")
                            .tempfile_in(&date_dir)?
                            .into_parts();
                        let mut file = fs::File::from_std(file);
                        file.write_all(&bytes).await?;
                        file.sync_all().await?;
                        Some((path, ext))
                    } else {
                        None
                    }
                }
                Err(_) => None,
            }
        };
        let stem = format!(
            "{} - {}_{}",
            safe_component(&info.title),
            safe_component(&info.author),
            info.bvid
        );
        Ok(Files {
            audio,
            cover,
            destination: date_dir.join(format!("{stem}.{ext}")),
            info,
        })
    }
}

impl Files {
    pub(super) fn publish(
        self,
        library: &LibraryService,
        db: &Database,
        job: &mut DownloadJobDto,
        manager: &DownloadManager,
    ) -> Result<(), AppError> {
        let Self {
            audio,
            cover,
            destination,
            info,
        } = self;
        let parent = destination.parent().ok_or_else(failed)?;
        if parent.canonicalize()? != parent {
            return Err(failed());
        }
        let ext = destination
            .extension()
            .and_then(|ext| ext.to_str())
            .ok_or_else(failed)?;
        let stem = destination
            .file_stem()
            .and_then(|stem| stem.to_str())
            .ok_or_else(failed)?;
        let mut output = destination.clone();
        let mut index = 2;
        while output.exists() {
            let (title, _) = stem.rsplit_once('_').ok_or_else(failed)?;
            output = parent.join(format!("{title} ({index})_{}.{ext}", info.bvid));
            index += 1;
        }
        let mut published_cover = None;
        if let Some((cover, ext)) = cover {
            let target = output.with_extension(ext);
            cover.persist_noclobber(&target).map_err(|_| failed())?;
            published_cover = Some(target);
        }
        if audio.persist_noclobber(&output).is_err() {
            if let Some(path) = published_cover {
                let _ = std::fs::remove_file(path);
            }
            return Err(failed());
        }
        let published = (|| {
            let update = library.scan_published()?;
            let id = derive_track_id(&output.canonicalize()?);
            let mut track = db.get_by_id(&id)?.ok_or_else(failed)?;
            track.bvid = info.bvid;
            track.title = info.title;
            track.author = info.author;
            if track.duration == 0.0 {
                track.duration = info.duration as f64;
            }
            db.upsert_batch(std::slice::from_ref(&track))?;
            job.track = Some(track);
            manager.update(job, JobStatus::Completed, 100.0, None)?;
            if update.changed() {
                (manager.on_library)(update);
            }
            Ok(())
        })();
        if published.is_err() {
            job.track = None;
            let _ = std::fs::remove_file(output);
            if let Some(path) = published_cover {
                let _ = std::fs::remove_file(path);
            }
            let _ = library.scan_published();
        }
        published
    }
}

async fn transcode(bin: &str, input: &Path, output: &Path, info: &BiliVideoInfo) -> bool {
    use std::process::Stdio;
    let mut command = Command::new(bin);
    #[cfg(windows)]
    command.creation_flags(0x0800_0000);
    command
        .kill_on_drop(true)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    command
        .args(["-nostdin", "-y", "-i"])
        .arg(input)
        .args(["-vn", "-codec:a", "libmp3lame", "-b:a", "320k", "-metadata"])
        .arg(format!("title={}", info.title))
        .arg("-metadata")
        .arg(format!("artist={}", info.author))
        .args(["-f", "mp3"])
        .arg(output);
    matches!(tokio::time::timeout(Duration::from_secs(180), command.status()).await, Ok(Ok(status)) if status.success())
        && fs::metadata(output)
            .await
            .is_ok_and(|metadata| metadata.len() > 0)
}

fn safe_component(text: &str) -> String {
    let mut result = String::new();
    for ch in text.chars() {
        if result.len() + ch.len_utf8() > 90 {
            break;
        }
        result.push(if ch.is_control() || "<>:\"/\\|?*".contains(ch) {
            '_'
        } else {
            ch
        });
    }
    let result = result.trim_matches([' ', '.']);
    let device = result
        .split('.')
        .next()
        .unwrap_or_default()
        .to_ascii_uppercase();
    if result.is_empty() {
        "未知".into()
    } else if matches!(device.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.as_bytes()[3].is_ascii_digit())
    {
        format!("_{result}")
    } else {
        result.into()
    }
}

fn failed() -> AppError {
    AppError::Internal("下载文件处理失败".into())
}

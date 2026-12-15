use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, mpsc};
use std::time::{SystemTime, UNIX_EPOCH};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BatchStatus {
    Queued,
    Running,
    Done,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BatchDownloadItem {
    pub id: u64,
    pub url: String,
    pub author: String,
    pub mode: String,
    pub status: BatchStatus,
    pub message: String,
    pub output_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct BatchDownloadSnapshot {
    pub total: usize,
    pub queued: usize,
    pub running: usize,
    pub done: usize,
    pub failed: usize,
    pub items: Vec<BatchDownloadItem>,
}

struct JobRequest {
    id: u64,
    url: String,
    mode: String,
    out_dir: PathBuf,
}

struct SharedState {
    next_id: u64,
    items: Vec<BatchDownloadItem>,
    seen_keys: HashSet<String>,
}

#[derive(Clone)]
pub struct BatchDownloadManager {
    state: Arc<Mutex<SharedState>>,
    tx: mpsc::Sender<JobRequest>,
}

fn is_safe_url(url: &str) -> bool {
    crate::win32_native::is_valid_https_tiktok_or_cdn_url(url)
}

fn canonical_clean_dir(dir: &PathBuf) -> PathBuf {
    let abs = std::fs::canonicalize(dir).unwrap_or_else(|_| dir.clone());
    let raw = abs.to_string_lossy();
    if let Some(stripped) = raw.strip_prefix(r"\\?\") {
        PathBuf::from(stripped)
    } else {
        abs
    }
}

impl BatchDownloadManager {
    pub fn start<F>(workers: usize, on_update: F) -> Self
    where
        F: Fn(String) + Send + Sync + 'static,
    {
        let (tx, rx) = mpsc::channel::<JobRequest>();
        let rx = Arc::new(Mutex::new(rx));
        let state = Arc::new(Mutex::new(SharedState {
            next_id: 1,
            items: Vec::new(),
            seen_keys: HashSet::new(),
        }));
        let cb = Arc::new(on_update);

        let worker_count = workers.clamp(1, 3);
        for _ in 0..worker_count {
            let rx_c = Arc::clone(&rx);
            let st_c = Arc::clone(&state);
            let cb_c = Arc::clone(&cb);
            std::thread::spawn(move || loop {
                let job = {
                    let Ok(guard) = rx_c.lock() else { break };
                    guard.recv()
                };
                let Ok(job) = job else { break };
                Self::set_item_status(&st_c, job.id, BatchStatus::Running, "Baixando...", "");
                cb_c(String::new());

                let res = Self::run_ytdlp(&job.url, &job.mode, &job.out_dir);
                match res {
                    Ok(path) => {
                        Self::set_item_status(
                            &st_c,
                            job.id,
                            BatchStatus::Done,
                            "Concluido",
                            &path.display().to_string(),
                        );
                        cb_c(format!("Batch #{} concluido", job.id));
                    }
                    Err(err) => {
                        Self::set_item_status(&st_c, job.id, BatchStatus::Failed, &err, "");
                        cb_c(format!("Batch #{} falhou: {}", job.id, err));
                    }
                }
            });
        }

        Self { state, tx }
    }

    fn set_item_status(
        state: &Arc<Mutex<SharedState>>,
        id: u64,
        status: BatchStatus,
        msg: &str,
        out_path: &str,
    ) {
        if let Ok(mut st) = state.lock()
            && let Some(item) = st.items.iter_mut().find(|i| i.id == id)
        {
            item.status = status;
            item.message = msg.chars().take(160).collect();
            if !out_path.is_empty() {
                item.output_path = out_path.to_string();
            }
        }
    }

    fn run_ytdlp(url: &str, mode: &str, out_dir: &PathBuf) -> Result<PathBuf, String> {
        if !is_safe_url(url) {
            return Err("URL do TikTok invalida".into());
        }
        std::fs::create_dir_all(out_dir).map_err(|e| format!("mkdir: {e}"))?;
        let safe_out = canonical_clean_dir(out_dir);
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let archive = safe_out.join(".batch_archive.txt");
        let tpl = safe_out.join(format!("tiktok_%(uploader)s_%(id)s_{stamp}.%(ext)s"));

        let mut cmd = Command::new("yt-dlp.exe");
        cmd.creation_flags(CREATE_NO_WINDOW)
            .arg("--no-playlist")
            .arg("--download-archive")
            .arg(&archive);

        if mode == "audio_mp3" || mode == "audio_wav" {
            let fmt = if mode == "audio_wav" { "wav" } else { "mp3" };
            cmd.args([
                "-x",
                "--audio-format",
                fmt,
                "--embed-metadata",
                "-o",
                &tpl.display().to_string(),
                "--",
                url,
            ]);
        } else {
            cmd.args([
                "-f",
                "mp4/bestvideo+bestaudio/best",
                "--merge-output-format",
                "mp4",
                "--embed-metadata",
                "--embed-thumbnail",
                "-o",
                &tpl.display().to_string(),
                "--",
                url,
            ]);
        }

        let output = cmd.output().map_err(|e| format!("yt-dlp.exe: {e}"))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(stderr.chars().take(150).collect());
        }
        Ok(safe_out)
    }

    pub fn enqueue_many(
        &self,
        entries: &[(String, String)],
        mode: &str,
        out_dir: PathBuf,
    ) -> usize {
        let mut added = 0usize;
        let Ok(mut st) = self.state.lock() else {
            return 0;
        };
        for (url, author) in entries {
            if !is_safe_url(url) {
                continue;
            }
            let dedup_key = format!("{}::{}", url.trim(), mode);
            if st.seen_keys.contains(&dedup_key) {
                continue;
            }
            st.seen_keys.insert(dedup_key);
            let id = st.next_id;
            st.next_id += 1;
            st.items.push(BatchDownloadItem {
                id,
                url: url.clone(),
                author: author.clone(),
                mode: mode.to_string(),
                status: BatchStatus::Queued,
                message: "Na fila".into(),
                output_path: String::new(),
            });
            if st.items.len() > 200 {
                let drop_n = st.items.len() - 200;
                st.items.drain(0..drop_n);
            }
            let _ = self.tx.send(JobRequest {
                id,
                url: url.clone(),
                mode: mode.to_string(),
                out_dir: out_dir.clone(),
            });
            added += 1;
        }
        added
    }

    pub fn clear_finished(&self) {
        if let Ok(mut st) = self.state.lock() {
            st.items
                .retain(|i| matches!(i.status, BatchStatus::Queued | BatchStatus::Running));
            let keys: HashSet<String> = st
                .items
                .iter()
                .map(|item| format!("{}::{}", item.url.trim(), item.mode))
                .collect();
            st.seen_keys = keys;
        }
    }

    pub fn snapshot(&self) -> BatchDownloadSnapshot {
        let Ok(st) = self.state.lock() else {
            return BatchDownloadSnapshot {
                total: 0,
                queued: 0,
                running: 0,
                done: 0,
                failed: 0,
                items: Vec::new(),
            };
        };
        let queued = st.items.iter().filter(|i| i.status == BatchStatus::Queued).count();
        let running = st.items.iter().filter(|i| i.status == BatchStatus::Running).count();
        let done = st.items.iter().filter(|i| i.status == BatchStatus::Done).count();
        let failed = st.items.iter().filter(|i| i.status == BatchStatus::Failed).count();
        BatchDownloadSnapshot {
            total: st.items.len(),
            queued,
            running,
            done,
            failed,
            items: st.items.iter().rev().take(40).cloned().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn batch_manager_rejects_non_tiktok_and_deduplicates() {
        let mgr = BatchDownloadManager::start(1, |_| {});
        let entries = vec![
            ("https://evil.com/x".to_string(), "@bad".to_string()),
            ("https://evil.com/tiktok.com/video/123".to_string(), "@spoof".to_string()),
            ("https://www.tiktok.com:443@evil.com/video/123".to_string(), "@userinfo".to_string()),
            ("--exec=calc.exe".to_string(), "@flag".to_string()),
            ("javascript:alert(1)".to_string(), "@xss".to_string()),
        ];
        let added = mgr.enqueue_many(&entries, "video", std::env::temp_dir());
        assert_eq!(added, 0);
        assert_eq!(mgr.snapshot().total, 0);
    }
}

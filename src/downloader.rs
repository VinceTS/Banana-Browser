use crate::installer::resolve_downloads_dir;
use crate::updater::{parse_sha256_manifest_for, sha256_hex};
#[cfg(target_os = "windows")]
use crate::updater::verify_windows_pe_executable;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
#[cfg(target_os = "windows")]
use std::ffi::c_void;
use std::fs::{self, File};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, ToSocketAddrs};
#[cfg(target_os = "windows")]
use std::os::windows::process::CommandExt;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use url::Url;
#[cfg(target_os = "windows")]
use windows::core::{HSTRING, PCWSTR};
#[cfg(target_os = "windows")]
use windows::Win32::Networking::WinHttp::{
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryDataAvailable,
    WinHttpQueryHeaders, WinHttpReadData, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetOption, WinHttpSetTimeouts, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
    WINHTTP_ACCESS_TYPE_NAMED_PROXY, WINHTTP_FLAG_SECURE, WINHTTP_OPEN_REQUEST_FLAGS,
    WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_NEVER,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_CONTENT_RANGE, WINHTTP_QUERY_FLAG_NUMBER,
    WINHTTP_QUERY_LOCATION, WINHTTP_QUERY_STATUS_CODE,
};

#[cfg(target_os = "windows")]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
#[cfg(target_os = "windows")]
const OFFICIAL_YTDLP_RELEASE_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe";
#[cfg(target_os = "windows")]
const OFFICIAL_YTDLP_ASSET_NAME: &str = "yt-dlp.exe";
#[cfg(not(target_os = "windows"))]
const OFFICIAL_YTDLP_RELEASE_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp";
#[cfg(not(target_os = "windows"))]
const OFFICIAL_YTDLP_ASSET_NAME: &str = "yt-dlp";
const OFFICIAL_YTDLP_SHA256_URL: &str =
    "https://github.com/yt-dlp/yt-dlp/releases/latest/download/SHA2-256SUMS";

#[cfg(target_os = "windows")]
struct WinHttpHandle(*mut c_void);

#[cfg(target_os = "windows")]
impl Drop for WinHttpHandle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe {
                let _ = WinHttpCloseHandle(self.0);
            }
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct DetectedMediaItem {
    pub id: u64,
    pub tab_id: u64,
    pub url: String,
    pub page_permalink: String,
    /// `"video"` | `"audio"` | `"hls"`
    pub kind: String,
    /// `"MP4"` | `"TIKTOK MP4"` | `"TIKTOK HD"` | `"YOUTUBE"` | `"MP3"` | `"HLS"` ...
    pub format: String,
    pub title: String,
    pub resolution: String,
    /// True for cookie-bound CDN streams (e.g. TikTok `v16-webapp-prime`) that download best via authenticated browser `fetch()`
    pub in_page_fetch: bool,
    /// True for MSE/social video permalinks (YouTube Watch/Shorts, TikTok Permalink, Reels) extracted via `yt-dlp`
    pub use_ytdlp: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct DownloadJobSnapshot {
    pub id: u64,
    pub filename: String,
    pub save_path: String,
    pub mode_label: String,
    /// `"downloading"` | `"completed"` | `"cancelled"` | `"error"`
    pub status: String,
    pub downloaded_mb: f64,
    pub total_mb: f64,
    pub speed_mbps: f64,
    pub eta_secs: Option<u64>,
    pub progress_pct: u8,
    pub threads: u8,
    pub finished_at: u64,
    pub file_exists: bool,
    pub is_executable_risk: bool,
    pub error: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
pub struct MediaDownloaderSnapshot {
    pub active_tab_media: Vec<DetectedMediaItem>,
    pub jobs: Vec<DownloadJobSnapshot>,
    pub active_downloads_count: usize,
    pub total_history_count: usize,
    pub ytdlp_available: bool,
    pub downloads_dir: String,
    pub is_custom_downloads_dir: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct PersistedDownloadRecord {
    id: u64,
    filename: String,
    save_path: String,
    mode_label: String,
    status: String,
    size_bytes: u64,
    #[serde(default)]
    finished_at: u64,
    #[serde(default)]
    error: Option<String>,
}

const DOWNLOAD_HISTORY_FILE: &str = "downloads_history.json";
const MAX_DOWNLOAD_HISTORY: usize = 150;

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

struct DownloadJobInternal {
    id: u64,
    filename: String,
    save_path: PathBuf,
    mode_label: String,
    status: String,
    downloaded_bytes: Arc<AtomicU64>,
    total_bytes: Arc<AtomicU64>,
    started_at: Instant,
    cancel_flag: Arc<AtomicBool>,
    progress_override: Option<u8>,
    threads: u8,
    finished_at: u64,
    error: Option<String>,
}

fn persist_download_jobs(data_dir: &Path, jobs: &Mutex<Vec<DownloadJobInternal>>) {
    let records: Vec<PersistedDownloadRecord> = match jobs.lock() {
        Ok(list) => {
            let start = list.len().saturating_sub(MAX_DOWNLOAD_HISTORY);
            list[start..]
                .iter()
                .filter(|j| j.status != "downloading")
                .map(|j| {
                    let dl = j.downloaded_bytes.load(Ordering::Relaxed);
                    let tot = j.total_bytes.load(Ordering::Relaxed);
                    PersistedDownloadRecord {
                        id: j.id,
                        filename: j.filename.clone(),
                        save_path: j.save_path.to_string_lossy().into_owned(),
                        mode_label: j.mode_label.clone(),
                        status: j.status.clone(),
                        size_bytes: dl.max(tot),
                        finished_at: j.finished_at,
                        error: j.error.clone(),
                    }
                })
                .collect()
        }
        Err(_) => return,
    };

    let _ = fs::create_dir_all(data_dir);
    let hist_path = data_dir.join(DOWNLOAD_HISTORY_FILE);
    let tmp_path = data_dir.join("downloads_history.tmp");
    if let Ok(json) = serde_json::to_string_pretty(&records) {
        if fs::write(&tmp_path, &json).is_ok() {
            let _ = fs::remove_file(&hist_path);
            let _ = fs::rename(&tmp_path, &hist_path);
        } else {
            let _ = fs::write(&hist_path, json);
        }
    }
}

pub struct MediaDownloadManager {
    data_dir: PathBuf,
    custom_downloads_dir: Mutex<Option<PathBuf>>,
    next_media_id: AtomicU64,
    next_job_id: AtomicU64,
    /// Map `tab_id -> Vec<DetectedMediaItem>` (capped at 15 per tab, < 30 KB RAM)
    detected_by_tab: Mutex<HashMap<u64, Vec<DetectedMediaItem>>>,
    jobs: Arc<Mutex<Vec<DownloadJobInternal>>>,
}

impl MediaDownloadManager {
    pub fn new(data_dir: PathBuf) -> Arc<Self> {
        Self::new_with_custom_dir(data_dir, "")
    }

    pub fn new_with_custom_dir(data_dir: PathBuf, initial_custom_dir: &str) -> Arc<Self> {
        let mut loaded_jobs = Vec::new();
        let mut max_id = 0u64;
        let hist_path = data_dir.join(DOWNLOAD_HISTORY_FILE);
        if let Ok(raw) = fs::read_to_string(&hist_path) {
            if let Ok(records) = serde_json::from_str::<Vec<PersistedDownloadRecord>>(&raw) {
                let start = records.len().saturating_sub(MAX_DOWNLOAD_HISTORY);
                for rec in records.into_iter().skip(start) {
                    if rec.id > max_id {
                        max_id = rec.id;
                    }
                    let status = if rec.status == "downloading" {
                        "error".to_string()
                    } else {
                        rec.status
                    };
                    let pct = if status == "completed" { Some(100) } else { Some(0) };
                    loaded_jobs.push(DownloadJobInternal {
                        id: rec.id,
                        filename: rec.filename,
                        save_path: PathBuf::from(rec.save_path),
                        mode_label: rec.mode_label,
                        status,
                        downloaded_bytes: Arc::new(AtomicU64::new(rec.size_bytes)),
                        total_bytes: Arc::new(AtomicU64::new(rec.size_bytes)),
                        started_at: Instant::now(),
                        cancel_flag: Arc::new(AtomicBool::new(false)),
                        progress_override: pct,
                        threads: 1,
                        finished_at: rec.finished_at,
                        error: rec.error,
                    });
                }
            }
        }

        let init_custom = normalize_custom_download_path(initial_custom_dir)
            .filter(|p| fs::create_dir_all(p).is_ok() && p.is_dir());

        Arc::new(Self {
            data_dir,
            custom_downloads_dir: Mutex::new(init_custom),
            next_media_id: AtomicU64::new(1),
            next_job_id: AtomicU64::new(max_id + 1),
            detected_by_tab: Mutex::new(HashMap::new()),
            jobs: Arc::new(Mutex::new(loaded_jobs)),
        })
    }

    pub fn downloads_folder() -> PathBuf {
        resolve_downloads_dir()
    }

    pub fn active_downloads_folder(&self) -> PathBuf {
        if let Ok(guard) = self.custom_downloads_dir.lock() {
            if let Some(ref custom) = *guard {
                if custom.is_dir() || fs::create_dir_all(custom).is_ok() {
                    return custom.clone();
                }
            }
        }
        resolve_downloads_dir()
    }

    pub fn is_using_custom_downloads_folder(&self) -> bool {
        self.custom_downloads_dir
            .lock()
            .map(|g| g.is_some())
            .unwrap_or(false)
    }

    /// Configures or resets (`""`) the default download folder at runtime.
    pub fn set_custom_downloads_dir(&self, raw_path: &str) -> Result<Option<PathBuf>, String> {
        let trimmed = raw_path.trim().trim_matches('"');
        if trimmed.is_empty() {
            if let Ok(mut guard) = self.custom_downloads_dir.lock() {
                *guard = None;
            }
            return Ok(None);
        }
        let Some(candidate) = normalize_custom_download_path(trimmed) else {
            return Err("Invalid download directory path.".to_string());
        };
        if let Err(e) = fs::create_dir_all(&candidate) {
            return Err(format!(
                "Cannot create or write to folder '{}': {e}",
                candidate.display()
            ));
        }
        if !candidate.is_dir() {
            return Err(format!("Path '{}' is not a directory.", candidate.display()));
        }
        // Verify write permission with a zero-byte probe file
        let probe = candidate.join(".banana_write_probe.tmp");
        match File::create(&probe) {
            Ok(_) => {
                let _ = fs::remove_file(&probe);
            }
            Err(e) => {
                return Err(format!(
                    "No write permission in folder '{}': {e}",
                    candidate.display()
                ));
            }
        }
        if let Ok(mut guard) = self.custom_downloads_dir.lock() {
            *guard = Some(candidate.clone());
        }
        Ok(Some(candidate))
    }

    pub fn remove_history_item(&self, job_id: u64) -> bool {
        let mut removed = false;
        if let Ok(mut list) = self.jobs.lock() {
            let before = list.len();
            list.retain(|j| !(j.id == job_id && j.status != "downloading"));
            removed = list.len() < before;
        }
        if removed {
            persist_download_jobs(&self.data_dir, &self.jobs);
        }
        removed
    }

    pub fn clear_completed_history(&self) -> usize {
        let mut cleared = 0usize;
        if let Ok(mut list) = self.jobs.lock() {
            let before = list.len();
            list.retain(|j| j.status == "downloading");
            cleared = before.saturating_sub(list.len());
        }
        if cleared > 0 {
            persist_download_jobs(&self.data_dir, &self.jobs);
        }
        cleared
    }

    pub fn tools_ytdlp_path(&self) -> PathBuf {
        #[cfg(target_os = "windows")]
        {
            self.data_dir.join("tools").join("yt-dlp.exe")
        }
        #[cfg(not(target_os = "windows"))]
        {
            self.data_dir.join("tools").join("yt-dlp")
        }
    }

    pub fn locate_ytdlp(&self) -> Option<PathBuf> {
        // Always use Banana Browser's own up-to-date standalone yt-dlp.exe binary in %LOCALAPPDATA%\BananaBrowser\tools\
        // rather than falling back to potentially outdated global Python pip script wrappers on PATH!
        let local = self.tools_ytdlp_path();
        if local.exists() {
            return Some(local);
        }
        None
    }

    /// Prunes stale SPA page-permalink entries when navigating to a new video within an SPA,
    /// while preserving direct CDN media streams captured milliseconds earlier.
    pub fn prune_stale_spa_permalinks(&self, tab_id: u64, active_page_url: &str) {
        let norm = normalize_social_video_url(active_page_url);
        if let Ok(mut map) = self.detected_by_tab.lock() {
            if let Some(list) = map.get_mut(&tab_id) {
                list.retain(|item| !item.use_ytdlp || item.url == norm || item.url.contains("/video/"));
            }
        }
    }

    pub fn clear_tab_media(&self, tab_id: u64) {
        if let Ok(mut map) = self.detected_by_tab.lock() {
            map.remove(&tab_id);
        }
    }

    /// Records a detected open HTML5 video/audio/HLS stream or SPA video permalink (`< 0.001 ms`).
    #[allow(clippy::too_many_arguments)]
    pub fn record_rich_media_candidate(
        &self,
        tab_id: u64,
        raw_url: &str,
        page_permalink: &str,
        hint_title: &str,
        hint_res: &str,
        format_override: &str,
        in_page_fetch: bool,
        use_ytdlp: bool,
        is_media_ctx: bool,
    ) -> bool {
        if !(raw_url.starts_with("http://") || raw_url.starts_with("https://")) {
            return false;
        }

        let is_tt_cdn = is_tiktok_cdn_video_url(raw_url);
        let final_in_page = in_page_fetch || is_tt_cdn;

        let (kind, mut format) = if use_ytdlp {
            let fmt = if !format_override.trim().is_empty() {
                format_override.trim().to_string()
            } else {
                "VIDEO HD".to_string()
            };
            ("video".to_string(), fmt)
        } else if let Some((k, f)) = classify_open_media_url(raw_url, is_media_ctx) {
            (k, f)
        } else {
            return false;
        };

        if !format_override.trim().is_empty() {
            format = format_override.trim().to_string();
        }

        let Ok(mut map) = self.detected_by_tab.lock() else {
            return false;
        };
        let list = map.entry(tab_id).or_default();
        if let Some(existing) = list.iter_mut().find(|item| item.url == raw_url) {
            let mut updated = false;
            let clean_hint = hint_title.trim();
            if !clean_hint.is_empty()
                && clean_hint != "YouTube"
                && clean_hint != "TikTok"
                && existing.title != clean_hint
            {
                existing.title = clean_hint.to_string();
                updated = true;
            }
            if !hint_res.is_empty() && hint_res != "HD" && existing.resolution != hint_res {
                existing.resolution = hint_res.to_string();
                updated = true;
            }
            if !format_override.trim().is_empty() && existing.format != format_override.trim() {
                existing.format = format_override.trim().to_string();
                updated = true;
            }
            return updated;
        }
        if list.len() >= 18 {
            list.remove(0);
        }

        let title = if !hint_title.trim().is_empty() {
            hint_title.trim().to_string()
        } else if is_tt_cdn {
            "TikTok Video Stream (Direct CDN)".to_string()
        } else {
            derive_display_name_from_url(raw_url, &format)
        };

        let id = self.next_media_id.fetch_add(1, Ordering::Relaxed);
        list.push(DetectedMediaItem {
            id,
            tab_id,
            url: raw_url.to_string(),
            page_permalink: if page_permalink.trim().is_empty() {
                raw_url.to_string()
            } else {
                page_permalink.trim().to_string()
            },
            kind,
            format,
            title,
            resolution: hint_res.to_string(),
            in_page_fetch: final_in_page,
            use_ytdlp,
        });
        true
    }

    /// Records a completed browser-session native download (e.g. authenticated TikTok Blob save) into the Download Queue & persistent history.
    pub fn record_completed_browser_download(&self, save_path: PathBuf, filename: String) {
        if crate::dns::current_smartscreen_guard() {
            apply_mark_of_the_web(&save_path, "about:internet");
        }
        let size_bytes = fs::metadata(&save_path).map(|m| m.len()).unwrap_or(0);
        let job_id = self.next_job_id.fetch_add(1, Ordering::Relaxed);
        if let Ok(mut list) = self.jobs.lock() {
            list.push(DownloadJobInternal {
                id: job_id,
                filename,
                save_path,
                mode_label: "Browser Direct".to_string(),
                status: "completed".to_string(),
                downloaded_bytes: Arc::new(AtomicU64::new(size_bytes)),
                total_bytes: Arc::new(AtomicU64::new(size_bytes)),
                started_at: Instant::now(),
                cancel_flag: Arc::new(AtomicBool::new(false)),
                progress_override: Some(100),
                threads: 1,
                finished_at: now_unix_secs(),
                error: None,
            });
        }
        persist_download_jobs(&self.data_dir, &self.jobs);
    }

    /// Cancels an in-flight download job cleanly (stopping worker threads / yt-dlp and cleaning temp files).
    pub fn cancel_job(&self, job_id: u64) -> bool {
        let mut cancelled = false;
        if let Ok(mut list) = self.jobs.lock() {
            if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                if j.status == "downloading" {
                    j.cancel_flag.store(true, Ordering::Release);
                    j.status = "cancelled".to_string();
                    j.finished_at = now_unix_secs();
                    j.error = Some("Cancelled by user".to_string());
                    cancelled = true;
                }
            }
        }
        if cancelled {
            persist_download_jobs(&self.data_dir, &self.jobs);
        }
        cancelled
    }

    pub fn snapshot(&self, active_tab_id: u64) -> MediaDownloaderSnapshot {
        let mut active_tab_media = self
            .detected_by_tab
            .lock()
            .ok()
            .and_then(|m| m.get(&active_tab_id).cloned())
            .unwrap_or_default();
        // Show most recently detected video/audio stream at the very top!
        active_tab_media.reverse();

        let mut active_downloads_count = 0usize;
        let mut total_history_count = 0usize;
        let jobs_snap: Vec<DownloadJobSnapshot> = self
            .jobs
            .lock()
            .map(|list| {
                total_history_count = list.len();
                for item in list.iter() {
                    if item.status == "downloading" {
                        active_downloads_count += 1;
                    }
                }
                list.iter()
                    .rev()
                    .take(80)
                    .map(|j| {
                        let dl = j.downloaded_bytes.load(Ordering::Relaxed);
                        let tot = j.total_bytes.load(Ordering::Relaxed);
                        let pct = if let Some(ov) = j.progress_override {
                            ov
                        } else if j.status == "completed" {
                            100
                        } else if tot > 0 {
                            ((dl as f64 * 100.0 / tot as f64).round() as u64).min(99) as u8
                        } else if dl > 0 {
                            50
                        } else {
                            0
                        };
                        let (speed_mbps, eta_secs) = if j.status == "downloading" && dl > 0 {
                            let elapsed = j.started_at.elapsed().as_secs_f64().max(0.25);
                            let bps = (dl as f64) / elapsed;
                            let mbps = round2(bps / (1024.0 * 1024.0));
                            let eta = if tot > dl && bps > 1024.0 {
                                Some(((tot - dl) as f64 / bps).ceil() as u64)
                            } else {
                                None
                            };
                            (mbps, eta)
                        } else {
                            (0.0, None)
                        };
                        let file_exists = j.status == "downloading" || j.save_path.exists();
                        let is_executable_risk = is_high_risk_executable_path(&j.save_path);
                        DownloadJobSnapshot {
                            id: j.id,
                            filename: j.filename.clone(),
                            save_path: j.save_path.to_string_lossy().into_owned(),
                            mode_label: j.mode_label.clone(),
                            status: j.status.clone(),
                            downloaded_mb: round2(dl as f64 / (1024.0 * 1024.0)),
                            total_mb: round2(tot as f64 / (1024.0 * 1024.0)),
                            speed_mbps,
                            eta_secs,
                            progress_pct: pct,
                            threads: j.threads,
                            finished_at: j.finished_at,
                            file_exists,
                            is_executable_risk,
                            error: j.error.clone(),
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();

        MediaDownloaderSnapshot {
            active_tab_media,
            jobs: jobs_snap,
            active_downloads_count,
            total_history_count,
            ytdlp_available: self.locate_ytdlp().is_some(),
            downloads_dir: self.active_downloads_folder().to_string_lossy().into_owned(),
            is_custom_downloads_dir: self.is_using_custom_downloads_folder(),
        }
    }

    /// Starts a 4-Thread Parallel `WinHTTP` Turbo Download (or open HLS `.m3u8` segment merger)
    /// and notifies `on_notify` whenever major milestones complete.
    pub fn start_turbo_download<F>(
        self: &Arc<Self>,
        raw_url: String,
        suggested_title: Option<String>,
        relay_port: Option<u16>,
        on_notify: F,
    ) -> u64
    where
        F: Fn() + Send + Sync + 'static,
    {
        let is_hls = raw_url.to_ascii_lowercase().contains(".m3u8");
        let default_ext = if is_hls { "ts" } else { guess_extension(&raw_url) };
        let filename = build_safe_output_filename(
            suggested_title.as_deref(),
            &raw_url,
            default_ext,
        );

        let dl_dir = self.active_downloads_folder();
        let _ = fs::create_dir_all(&dl_dir);
        let save_path = unique_destination_path(&dl_dir, &filename);
        let final_name = save_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or(&filename)
            .to_string();

        let job_id = self.next_job_id.fetch_add(1, Ordering::Relaxed);
        let dl_counter = Arc::new(AtomicU64::new(0));
        let tot_counter = Arc::new(AtomicU64::new(0));
        let cancel_flag = Arc::new(AtomicBool::new(false));

        if let Ok(mut list) = self.jobs.lock() {
            list.push(DownloadJobInternal {
                id: job_id,
                filename: final_name,
                save_path: save_path.clone(),
                mode_label: if is_hls {
                    "HLS Stream Merger".to_string()
                } else {
                    "Probing Range...".to_string()
                },
                status: "downloading".to_string(),
                downloaded_bytes: dl_counter.clone(),
                total_bytes: tot_counter.clone(),
                started_at: Instant::now(),
                cancel_flag: cancel_flag.clone(),
                progress_override: None,
                threads: 1,
                finished_at: now_unix_secs(),
                error: None,
            });
        }
        on_notify();

        let jobs_ref = self.jobs.clone();
        let data_dir_ref = self.data_dir.clone();
        std::thread::spawn(move || {
            let outcome = if is_hls {
                download_open_hls_playlist(
                    &raw_url,
                    &save_path,
                    &dl_counter,
                    &jobs_ref,
                    job_id,
                    relay_port,
                    &cancel_flag,
                )
            } else {
                execute_4thread_or_stream_download(
                    &raw_url,
                    &save_path,
                    &dl_counter,
                    &tot_counter,
                    &jobs_ref,
                    job_id,
                    relay_port,
                    &cancel_flag,
                )
            };

            if let Ok(mut list) = jobs_ref.lock() {
                if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                    j.finished_at = now_unix_secs();
                    if cancel_flag.load(Ordering::Acquire) {
                        let _ = fs::remove_file(&j.save_path);
                        j.status = "cancelled".to_string();
                        j.error = Some("Cancelled by user".to_string());
                    } else {
                        match outcome {
                            Ok(()) => {
                                if crate::dns::current_smartscreen_guard() {
                                    apply_mark_of_the_web(&j.save_path, &raw_url);
                                }
                                let final_len = fs::metadata(&j.save_path).map(|m| m.len()).unwrap_or(0);
                                j.downloaded_bytes.store(final_len, Ordering::Relaxed);
                                if j.total_bytes.load(Ordering::Relaxed) == 0 {
                                    j.total_bytes.store(final_len, Ordering::Relaxed);
                                }
                                j.status = "completed".to_string();
                                j.progress_override = Some(100);
                            }
                            Err(err) => {
                                j.status = "error".to_string();
                                j.error = Some(err);
                            }
                        }
                    }
                }
            }
            persist_download_jobs(&data_dir_ref, &jobs_ref);
            on_notify();
        });

        job_id
    }

    /// Resolves a completed download job's canonical file path strictly by `job_id`
    /// so UI actions can never open arbitrary filesystem paths outside recorded downloads.
    pub fn resolve_completed_job_path_by_id(&self, job_id: u64) -> Option<PathBuf> {
        let recorded = self.jobs.lock().ok().and_then(|list| {
            list.iter()
                .find(|j| j.id == job_id && j.status == "completed")
                .map(|j| j.save_path.clone())
        })?;
        let canonical = recorded.canonicalize().ok()?;
        if !canonical.is_file() {
            return None;
        }
        Some(canonical)
    }

    /// Downloads official open-source `yt-dlp.exe` from GitHub Releases on explicit user consent
    /// via strict GitHub HTTPS host allowlist (`ALLOWED_UPDATE_HOSTS`) and verifies BOTH binary
    /// structure AND official `SHA2-256SUMS` cryptographic digest in memory (zero TOCTOU).
    pub fn install_external_ytdlp<F>(self: &Arc<Self>, on_done: F)
    where
        F: Fn(Result<(), String>) + Send + 'static,
    {
        let target = self.tools_ytdlp_path();
        std::thread::spawn(move || {
            if let Some(parent) = target.parent() {
                let _ = fs::create_dir_all(parent);
            }
            // 1. Fetch official SHA2-256SUMS manifest strictly from allowlisted GitHub HTTPS hosts
            let (sum_status, sum_bytes) =
                match crate::updater::http_get_bytes(OFFICIAL_YTDLP_SHA256_URL, 512 * 1024) {
                    Ok(res) => res,
                    Err(e) => {
                        on_done(Err(format!(
                            "Could not fetch official yt-dlp SHA2-256SUMS: {e}"
                        )));
                        return;
                    }
                };
            if sum_status != 200 {
                on_done(Err(format!(
                    "Official yt-dlp SHA2-256SUMS returned HTTP {sum_status}"
                )));
                return;
            }
            let manifest_txt = String::from_utf8_lossy(&sum_bytes);
            let Some(expected_hash) =
                parse_sha256_manifest_for(&manifest_txt, OFFICIAL_YTDLP_ASSET_NAME)
            else {
                on_done(Err(
                    "Official yt-dlp SHA2-256SUMS did not contain expected binary digest."
                        .to_string(),
                ));
                return;
            };

            // 2. Fetch yt-dlp binary strictly from allowlisted GitHub HTTPS hosts & verify in memory
            let (dl_status, bytes) =
                match crate::updater::http_get_bytes(OFFICIAL_YTDLP_RELEASE_URL, 60 * 1024 * 1024)
                {
                    Ok(res) => res,
                    Err(e) => {
                        on_done(Err(e));
                        return;
                    }
                };
            if dl_status != 200 {
                on_done(Err(format!("Official yt-dlp release returned HTTP {dl_status}")));
                return;
            }
            let struct_ok = {
                #[cfg(target_os = "windows")]
                {
                    verify_windows_pe_executable(&bytes)
                }
                #[cfg(not(target_os = "windows"))]
                {
                    bytes.len() >= 1_000_000
                        && (bytes.starts_with(b"\x7FELF")
                            || bytes.starts_with(b"#!/")
                            || bytes.starts_with(b"PK\x03\x04"))
                }
            };
            let actual_hash = sha256_hex(&bytes);
            let hash_ok = crate::mcp::constant_time_eq(
                actual_hash.as_bytes(),
                expected_hash.as_bytes(),
            );
            if !struct_ok || !hash_ok {
                on_done(Err(
                    "Downloaded yt-dlp binary failed SHA-256 cryptographic verification."
                        .to_string(),
                ));
                return;
            }

            // 3. Write verified in-memory bytes atomically via `.part` -> rename (zero TOCTOU)
            let part = target.with_extension("part");
            let _ = fs::remove_file(&part);
            if let Err(e) = fs::write(&part, &bytes) {
                on_done(Err(format!("Could not stage verified yt-dlp binary: {e}")));
                return;
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&part, fs::Permissions::from_mode(0o755));
            }
            let _ = fs::remove_file(&target);
            if let Err(e) = fs::rename(&part, &target) {
                let _ = fs::remove_file(&part);
                on_done(Err(format!("Could not finalize yt-dlp binary: {e}")));
            } else {
                on_done(Ok(()));
            }
        });
    }

    /// Invokes external `yt-dlp.exe` to extract Best MP4 Video or Best Audio (M4A/MP3) for `page_url`
    /// into the user's `Downloads` folder while streaming live progress into Banana's Download Queue.
    pub fn start_ytdlp_extraction<F>(
        self: &Arc<Self>,
        page_url: String,
        audio_only: bool,
        relay_port: Option<u16>,
        on_notify: F,
    ) -> Result<u64, String>
    where
        F: Fn() + Send + Sync + 'static,
    {
        if !is_safe_public_http_url_resolved(&page_url) {
            return Err("Blocked invalid, non-HTTP(S), or local/private URL for yt-dlp.".to_string());
        }
        let ytdlp_exe = self
            .locate_ytdlp()
            .ok_or_else(|| "External yt-dlp.exe is not installed yet.".to_string())?;

        let clean_page_url = normalize_social_video_url(&page_url);
        if !is_safe_public_http_url_resolved(&clean_page_url) || clean_page_url.starts_with('-') {
            return Err("Blocked unsafe URL for yt-dlp extraction.".to_string());
        }
        let dl_dir = self.active_downloads_folder();
        let _ = fs::create_dir_all(&dl_dir);

        let job_id = self.next_job_id.fetch_add(1, Ordering::Relaxed);
        let label = if audio_only {
            "yt-dlp Audio (MP3/M4A)"
        } else {
            "yt-dlp HD Video (MP4)"
        };

        let cancel_flag = Arc::new(AtomicBool::new(false));
        if let Ok(mut list) = self.jobs.lock() {
            list.push(DownloadJobInternal {
                id: job_id,
                filename: format!(
                    "{} ({})",
                    if audio_only { "Audio Extraction" } else { "MP4 Video Extraction" },
                    short_url_host(&clean_page_url)
                ),
                save_path: dl_dir.clone(),
                mode_label: label.to_string(),
                status: "downloading".to_string(),
                downloaded_bytes: Arc::new(AtomicU64::new(0)),
                total_bytes: Arc::new(AtomicU64::new(0)),
                started_at: Instant::now(),
                cancel_flag: cancel_flag.clone(),
                progress_override: Some(2),
                threads: 4,
                finished_at: now_unix_secs(),
                error: None,
            });
        }
        on_notify();

        let jobs_ref = self.jobs.clone();
        let data_dir_ref = self.data_dir.clone();
        std::thread::spawn(move || {
            let out_template = dl_dir.join("%(title).90s.%(ext)s");
            let out_str = out_template.to_string_lossy().into_owned();
            let safe_tools_dir = data_dir_ref.join("tools");
            let _ = fs::create_dir_all(&safe_tools_dir);

            #[cfg(target_os = "windows")]
            let (has_node, has_ffmpeg, enriched_path) = {
                let where_exe = crate::installer::windows_system32_exe("where.exe");
                let sys32_dir = where_exe.parent().map(Path::to_path_buf);
                let canon_dl = dl_dir.canonicalize().ok();
                let canon_tmp = std::env::temp_dir().canonicalize().ok();
                let resolve_safe_tool = |tool_name: &str| -> bool {
                    let mut wcmd = Command::new(&where_exe);
                    if let Some(ref sdir) = sys32_dir {
                        wcmd.current_dir(sdir);
                    }
                    let Ok(out) = wcmd
                        .arg(tool_name)
                        .stdin(Stdio::null())
                        .creation_flags(CREATE_NO_WINDOW)
                        .output()
                    else {
                        return false;
                    };
                    if !out.status.success() {
                        return false;
                    }
                    let stdout = String::from_utf8_lossy(&out.stdout);
                    let Some(first_line) = stdout.lines().next().map(str::trim).filter(|l| !l.is_empty()) else {
                        return false;
                    };
                    let Ok(canon) = Path::new(first_line).canonicalize() else {
                        return false;
                    };
                    // Reject binaries planted in user Downloads or shared %TEMP%
                    if canon_dl.as_ref().map_or(false, |d| canon.starts_with(d))
                        || canon_tmp.as_ref().map_or(false, |t| canon.starts_with(t))
                    {
                        return false;
                    }
                    true
                };
                (
                    resolve_safe_tool("node.exe"),
                    resolve_safe_tool("ffmpeg.exe"),
                    None::<String>,
                )
            };

            #[cfg(not(target_os = "windows"))]
            let (has_node, has_ffmpeg, enriched_path) = {
                let cur_path = std::env::var("PATH").unwrap_or_default();
                let n = Command::new("/usr/bin/which")
                    .arg("node")
                    .env("PATH", &cur_path)
                    .stdin(Stdio::null())
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                let f = Command::new("/usr/bin/which")
                    .arg("ffmpeg")
                    .env("PATH", &cur_path)
                    .stdin(Stdio::null())
                    .output()
                    .map(|o| o.status.success())
                    .unwrap_or(false);
                (n, f, Some(cur_path))
            };

            let mut cmd = Command::new(&ytdlp_exe);
            // P0 Security: Run yt-dlp from private app tools dir (never user Downloads/CWD)
            // and disable config files + non-HTTP(S) protocols to block CWD planting & --exec abuse.
            cmd.current_dir(&safe_tools_dir);
            // Explicit Stdio::null() stdin + UTF-8 IO prevents PyInstaller Errno 22 when no console is attached
            cmd.stdin(Stdio::null());
            cmd.stdout(Stdio::piped());
            cmd.stderr(Stdio::piped());
            cmd.env("PYTHONIOENCODING", "utf-8");
            cmd.env("PYTHONUTF8", "1");
            if let Some(ref p) = enriched_path {
                cmd.env("PATH", p);
            }
            #[cfg(target_os = "windows")]
            cmd.creation_flags(CREATE_NO_WINDOW);

            cmd.args([
                "--ignore-config",
                "--proto",
                "-all,+http,+https",
                "--no-mtime",
                "--encoding",
                "utf-8",
                "--newline",
                "--no-playlist",
                "--windows-filenames",
                "-N",
                "4",
                "-o",
                &out_str,
            ]);

            if let Some(rp) = relay_port {
                cmd.args(["--proxy", &format!("http://127.0.0.1:{rp}")]);
            }

            // P0 Security: Never pass `--remote-components ejs:github` (blocks remote JS code execution).
            if has_node {
                cmd.args(["--js-runtimes", "node"]);
            }

            let is_tiktok_host = Url::parse(&clean_page_url)
                .ok()
                .and_then(|u| u.host_str().map(|h| h.to_ascii_lowercase()))
                .map_or(false, |h| h == "tiktok.com" || h.ends_with(".tiktok.com"));
            if is_tiktok_host {
                cmd.args([
                    "--referer",
                    "https://www.tiktok.com/",
                    "--user-agent",
                    "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
                ]);
            }

            if audio_only {
                if has_ffmpeg {
                    cmd.args(["-x", "--audio-format", "mp3"]);
                } else {
                    cmd.args(["-f", "bestaudio[ext=m4a]/bestaudio"]);
                }
            } else if has_ffmpeg {
                cmd.args([
                    "-f",
                    "bestvideo[ext=mp4][height<=1080]+bestaudio[ext=m4a]/best[ext=mp4][height<=1080]/best[ext=mp4]/best[height<=1080]/best",
                    "--merge-output-format",
                    "mp4",
                ]);
            } else {
                cmd.args([
                    "-f",
                    "best[ext=mp4][height<=1080]/best[ext=mp4]/best",
                ]);
            }
            // Mandatory `--` option terminator prevents argument injection into yt-dlp
            cmd.arg("--");
            cmd.arg(&clean_page_url);

            let result = if cancel_flag.load(Ordering::Acquire) {
                Err("Cancelled by user".to_string())
            } else {
                match cmd.spawn() {
                    Ok(mut child) => {
                        let stderr_handle = child.stderr.take().map(|err_pipe| {
                            std::thread::spawn(move || {
                                let reader = BufReader::new(err_pipe);
                                let mut last_err = String::new();
                                for l in reader.lines().map_while(Result::ok) {
                                    let t = l.trim();
                                    if t.starts_with("ERROR:")
                                        || t.contains("OSError:")
                                        || (!t.is_empty() && !t.starts_with("WARNING:") && last_err.is_empty())
                                    {
                                        last_err = t.to_string();
                                    }
                                }
                                last_err
                            })
                        });

                        if let Some(stdout) = child.stdout.take() {
                            let mut reader = BufReader::new(stdout);
                            let mut raw_buf = Vec::with_capacity(512);
                            while reader.read_until(b'\n', &mut raw_buf).unwrap_or(0) > 0 {
                                if cancel_flag.load(Ordering::Acquire) {
                                    let _ = child.kill();
                                    break;
                                }
                                let line = String::from_utf8_lossy(&raw_buf)
                                    .trim_end_matches(&['\r', '\n'][..])
                                    .to_string();
                                raw_buf.clear();
                                if let Some(raw_p) = parse_ytdlp_destination_path(&line) {
                                    // P0 Security: Strictly confine yt-dlp reported destination paths inside `dl_dir`!
                                    if let Some(safe_p) = validate_path_within_dir(&raw_p, &dl_dir) {
                                        if let Ok(mut list) = jobs_ref.lock() {
                                            if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                                                if let Some(name) =
                                                    safe_p.file_name().and_then(|s| s.to_str())
                                                {
                                                    j.filename = name.to_string();
                                                }
                                                j.save_path = safe_p;
                                            }
                                        }
                                        on_notify();
                                    }
                                } else if let Some((pct, opt_total_bytes)) = parse_ytdlp_progress(&line) {
                                    if let Ok(mut list) = jobs_ref.lock() {
                                        if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                                            j.progress_override = Some(pct.min(99));
                                            if let Some(tot) = opt_total_bytes {
                                                j.total_bytes.store(tot, Ordering::Relaxed);
                                                let dl = ((tot as f64) * (pct as f64) / 100.0) as u64;
                                                j.downloaded_bytes.store(dl, Ordering::Relaxed);
                                            }
                                        }
                                    }
                                }
                            }
                        }
                        if cancel_flag.load(Ordering::Acquire) {
                            let _ = child.kill();
                        }
                        let err_detail = stderr_handle
                            .and_then(|h| h.join().ok())
                            .unwrap_or_default();
                        match child.wait() {
                            Ok(_) if cancel_flag.load(Ordering::Acquire) => {
                                Err("Cancelled by user".to_string())
                            }
                            Ok(st) if st.success() => Ok(()),
                            Ok(st) => {
                                if err_detail.is_empty() {
                                    Err(format!("yt-dlp exited with status {st}"))
                                } else {
                                    Err(err_detail)
                                }
                            }
                            Err(e) => Err(format!("yt-dlp wait error: {e}")),
                        }
                    }
                    Err(e) => Err(format!("Failed launching yt-dlp.exe: {e}")),
                }
            };

            if let Ok(mut list) = jobs_ref.lock() {
                if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                    j.finished_at = now_unix_secs();
                    if cancel_flag.load(Ordering::Acquire) {
                        j.status = "cancelled".to_string();
                        j.error = Some("Cancelled by user".to_string());
                    } else {
                        match result {
                            Ok(()) => {
                                if j.save_path.is_file() {
                                    if crate::dns::current_smartscreen_guard() {
                                        apply_mark_of_the_web(&j.save_path, &clean_page_url);
                                    }
                                    let sz = fs::metadata(&j.save_path).map(|m| m.len()).unwrap_or(0);
                                    j.downloaded_bytes.store(sz, Ordering::Relaxed);
                                    j.total_bytes.store(sz, Ordering::Relaxed);
                                }
                                j.status = "completed".to_string();
                                j.progress_override = Some(100);
                            }
                            Err(err) => {
                                j.status = "error".to_string();
                                j.error = Some(err);
                            }
                        }
                    }
                }
            }
            persist_download_jobs(&data_dir_ref, &jobs_ref);
            on_notify();
        });

        Ok(job_id)
    }
}

/// Detects direct TikTok CDN MP4 stream URLs (`v16-webapp-prime.tiktok.com/video/tos/...` or `tiktokcdn.com`).
pub fn is_tiktok_cdn_video_url(raw_url: &str) -> bool {
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let Some(host) = parsed.host_str().map(|h| h.to_ascii_lowercase()) else {
        return false;
    };
    let is_tt_host = host == "tiktokcdn.com"
        || host.ends_with(".tiktokcdn.com")
        || host == "tiktokcdn-us.com"
        || host.ends_with(".tiktokcdn-us.com")
        || host == "tiktokv.com"
        || host.ends_with(".tiktokv.com")
        || host == "byteoversea.com"
        || host.ends_with(".byteoversea.com")
        || host.ends_with(".tiktok.com");
    if !is_tt_host {
        return false;
    }
    let lower = raw_url.to_ascii_lowercase();
    let is_video_stream = lower.contains("/video/tos/")
        || lower.contains("mime_type=video_mp4")
        || lower.contains("vr_type=");
    let is_partial_chunk = lower.contains("bytestart=") || lower.contains("byteend=");
    is_video_stream && !is_partial_chunk
}

/// Classifies open, non-DRM HTML5 video/audio/HLS stream URLs.
/// Strictly ignores DRM endpoints (`widevine`, `playready`, `fairplay`, `drm`, `license`)
/// and fragmented ad/telemetry beacons.
pub fn classify_open_media_url(raw_url: &str, is_media_ctx: bool) -> Option<(String, String)> {
    if !(raw_url.starts_with("http://") || raw_url.starts_with("https://")) {
        return None;
    }
    let lower = raw_url.to_ascii_lowercase();

    // Never touch DRM license servers, ad networks, or raw DASH byte-slice fragments
    let blocked_tokens = [
        "widevine",
        "playready",
        "fairplay",
        "/drm",
        "drm_",
        "license",
        "doubleclick.net",
        "googlesyndication.com",
        "videoplayback?",
        "admicro.vn",
        ".m4s",
        "segment-",
        "chunk-",
    ];
    if blocked_tokens.iter().any(|t| lower.contains(t)) {
        return None;
    }

    if is_tiktok_cdn_video_url(raw_url) {
        return Some(("video".to_string(), "TIKTOK MP4".to_string()));
    }

    let parsed = Url::parse(raw_url).ok()?;
    let path_lower = parsed.path().to_ascii_lowercase();

    let video_exts = [
        (".mp4", "MP4"),
        (".webm", "WEBM"),
        (".mkv", "MKV"),
        (".mov", "MOV"),
        (".m4v", "M4V"),
    ];
    for (ext, label) in video_exts {
        if path_lower.ends_with(ext) {
            return Some(("video".to_string(), label.to_string()));
        }
    }

    let audio_exts = [
        (".mp3", "MP3"),
        (".m4a", "M4A"),
        (".aac", "AAC"),
        (".wav", "WAV"),
        (".ogg", "OGG"),
        (".flac", "FLAC"),
        (".opus", "OPUS"),
    ];
    for (ext, label) in audio_exts {
        if path_lower.ends_with(ext) {
            return Some(("audio".to_string(), label.to_string()));
        }
    }

    if path_lower.ends_with(".m3u8") {
        return Some(("hls".to_string(), "HLS".to_string()));
    }

    // If WebView2 explicitly reported `COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA` on a clean direct stream
    if is_media_ctx
        && !path_lower.ends_with(".ts")
        && !path_lower.ends_with(".js")
        && !path_lower.ends_with(".json")
    {
        if lower.contains("audio") || lower.contains("mp3") {
            return Some(("audio".to_string(), "AUDIO".to_string()));
        }
        if lower.contains("mp4") || lower.contains("video") {
            return Some(("video".to_string(), "MP4".to_string()));
        }
    }

    None
}

const MAX_DOWNLOAD_REDIRECTS: usize = 5;

/// Verifies that `candidate` resides strictly inside `allowed_dir` (blocking `..` traversal,
/// arbitrary absolute paths from untrusted subprocess output, or symlink escapes).
pub fn validate_path_within_dir(candidate: &Path, allowed_dir: &Path) -> Option<PathBuf> {
    if candidate.as_os_str().is_empty() {
        return None;
    }
    if candidate
        .components()
        .any(|c| matches!(c, Component::ParentDir))
    {
        return None;
    }
    let canon_dir = allowed_dir.canonicalize().ok()?;
    if candidate.exists() {
        let canon_cand = candidate.canonicalize().ok()?;
        if canon_cand.starts_with(&canon_dir) && canon_cand != canon_dir {
            return Some(canon_cand);
        }
        return None;
    }
    let parent = candidate.parent()?;
    let fname = candidate.file_name()?;
    let canon_parent = parent.canonicalize().ok()?;
    if canon_parent.starts_with(&canon_dir) {
        Some(canon_parent.join(fname))
    } else {
        None
    }
}

/// Returns `true` strictly when `ip` is a globally routable public IP address (never loopback,
/// RFC 1918 private, CGNAT `100.64.0.0/10`, link-local / cloud metadata `169.254.0.0/16`,
/// ULA `fc00::/7`, IPv6 link-local `fe80::/10`, unspecified, broadcast, or multicast).
pub fn is_safe_public_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => {
            let o = v4.octets();
            let is_this_network = o[0] == 0; // 0.0.0.0/8
            let is_cgnat = o[0] == 100 && (o[1] & 0b1100_0000) == 64; // 100.64.0.0/10
            let is_benchmark = o[0] == 198 && (o[1] & 0xFE) == 18; // 198.18.0.0/15
            let is_reserved_future = o[0] >= 240; // 240.0.0.0/4
            !(v4.is_loopback()
                || v4.is_private()
                || v4.is_link_local()
                || v4.is_unspecified()
                || v4.is_broadcast()
                || v4.is_multicast()
                || is_this_network
                || is_cgnat
                || is_benchmark
                || is_reserved_future)
        }
        IpAddr::V6(v6) => {
            let segs = v6.segments();
            let is_unique_local = (segs[0] & 0xFE00) == 0xFC00;
            let is_link_local = (segs[0] & 0xFFC0) == 0xFE80;
            let is_nat64 = segs[0] == 0x0064 && segs[1] == 0xFF9B; // 64:ff9b::/96
            let is_6to4 = segs[0] == 0x2002; // 2002::/16
            let is_ipv4_compat = segs[0] == 0
                && segs[1] == 0
                && segs[2] == 0
                && segs[3] == 0
                && segs[4] == 0
                && segs[5] == 0
                && (segs[6] != 0 || segs[7] > 1);
            if v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || is_unique_local
                || is_link_local
                || is_nat64
                || is_6to4
                || is_ipv4_compat
            {
                return false;
            }
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_safe_public_ip(IpAddr::V4(mapped));
            }
            true
        }
    }
}

/// Validates that a URL uses `http://` or `https://` and does NOT target loopback, link-local,
/// or private RFC 1918 / RFC 4193 LAN addresses (preventing SSRF and `file://` local file reads
/// via malicious `.m3u8` playlists or forged download URLs).
pub fn is_safe_public_http_url(raw_url: &str) -> bool {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() || trimmed.starts_with('-') {
        return false;
    }
    let Ok(parsed) = Url::parse(trimmed) else {
        return false;
    };
    if !matches!(parsed.scheme(), "http" | "https") {
        return false;
    }
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let clean = host.trim_matches(['[', ']']).to_ascii_lowercase();
    if clean.is_empty()
        || clean == "localhost"
        || clean.ends_with(".localhost")
        || clean.ends_with(".local")
        || clean.ends_with(".lan")
        || clean.ends_with(".home.arpa")
        || clean.ends_with(".internal")
    {
        return false;
    }
    if let Ok(ip) = clean.parse::<IpAddr>() {
        return is_safe_public_ip(ip);
    }
    // Reject single-label intranet hostnames without a dot (e.g. `http://intranet/`)
    if !clean.contains('.') {
        return false;
    }
    true
}

/// Extends `is_safe_public_http_url` with fail-closed DNS resolution verification so public hostnames
/// pointing to `127.0.0.1`, `192.168.x.x`, or `169.254.169.254` (DNS rebinding / nip.io SSRF)
/// — as well as unresolvable hostnames — are rejected before any outbound download socket opens.
pub fn is_safe_public_http_url_resolved(raw_url: &str) -> bool {
    if !is_safe_public_http_url(raw_url) {
        return false;
    }
    let Ok(parsed) = Url::parse(raw_url.trim()) else {
        return false;
    };
    let Some(host) = parsed.host_str() else {
        return false;
    };
    let clean = host.trim_matches(['[', ']']);
    if clean.parse::<IpAddr>().is_ok() {
        return true;
    }
    let port = parsed
        .port_or_known_default()
        .unwrap_or(if parsed.scheme() == "https" { 443 } else { 80 });
    let Ok(addrs) = (clean, port).to_socket_addrs() else {
        // P0 Security: Fail-closed when DNS resolution fails (no silent bypass on lookup error!)
        return false;
    };
    let mut saw_any = false;
    for addr in addrs {
        saw_any = true;
        if !is_safe_public_ip(addr.ip()) {
            return false;
        }
    }
    saw_any
}

/// Validates a download target URL: checks resolved public IPs when connecting directly,
/// or syntactic public HTTP(S) host/IP allowlist when routing through a profile proxy relay.
fn is_safe_download_hop_url(raw_url: &str, relay_port: Option<u16>) -> bool {
    if relay_port.is_some() {
        is_safe_public_http_url(raw_url)
    } else {
        is_safe_public_http_url_resolved(raw_url)
    }
}

/// Probes whether the remote HTTP/HTTPS server supports `206 Partial Content` byte ranges
/// and determines exact total file size (with per-hop SSRF & redirect validation).
#[cfg(target_os = "windows")]
fn probe_range_support(raw_url: &str, relay_port: Option<u16>) -> Result<(bool, u64), String> {
    let mut current_url = raw_url.trim().to_string();
    for _hop in 0..=MAX_DOWNLOAD_REDIRECTS {
        if !is_safe_download_hop_url(&current_url, relay_port) {
            return Err("Blocked unsafe, non-HTTP(S), or local/private download URL.".into());
        }
        let parsed = Url::parse(&current_url).map_err(|e| format!("Invalid URL: {e}"))?;
        let host = parsed.host_str().ok_or("Missing URL host")?;
        let is_https = parsed.scheme() == "https";
        let port = parsed
            .port_or_known_default()
            .unwrap_or(if is_https { 443 } else { 80 });
        let mut pq = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            pq.push('?');
            pq.push_str(q);
        }

        unsafe {
            let agent = HSTRING::from("Shawn/1.0 (Windows NT 10.0; Win64; x64)");
            let (access_type, proxy_hstr) = if let Some(rp) = relay_port {
                (
                    WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                    Some(HSTRING::from(format!("http=127.0.0.1:{rp};https=127.0.0.1:{rp}"))),
                )
            } else {
                (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None)
            };
            let proxy_pwstr = proxy_hstr
                .as_ref()
                .map(|h| PCWSTR(h.as_ptr()))
                .unwrap_or(PCWSTR::null());
            let h_session = WinHttpHandle(WinHttpOpen(
                &agent,
                access_type,
                proxy_pwstr,
                PCWSTR::null(),
                0,
            ));
            if h_session.0.is_null() {
                return Err("WinHttpOpen failed".into());
            }
            let _ = WinHttpSetTimeouts(h_session.0, 5000, 10000, 15000, 20000);

            let host_w = HSTRING::from(host);
            let h_conn = WinHttpHandle(WinHttpConnect(h_session.0, &host_w, port, 0));
            if h_conn.0.is_null() {
                return Err("WinHttpConnect failed".into());
            }
            let verb = HSTRING::from("GET");
            let obj = HSTRING::from(pq);
            let flags = if is_https {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS(0)
            };
            let h_req = WinHttpHandle(WinHttpOpenRequest(
                h_conn.0,
                &verb,
                &obj,
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            ));
            if h_req.0.is_null() {
                return Err("WinHttpOpenRequest failed".into());
            }

            let no_redir: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            WinHttpSetOption(
                Some(h_req.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&no_redir.to_ne_bytes()),
            )
            .map_err(|e| format!("Failed to disable automatic HTTP redirects: {e}"))?;

            let hdr: Vec<u16> = "Range: bytes=0-0\r\n".encode_utf16().collect();
            WinHttpSendRequest(h_req.0, Some(&hdr), None, 0, 0, 0)
                .map_err(|e| format!("SendRequest failed: {e}"))?;
            WinHttpReceiveResponse(h_req.0, std::ptr::null_mut())
                .map_err(|e| format!("ReceiveResponse failed: {e}"))?;

            let mut status: u32 = 0;
            let mut len = std::mem::size_of::<u32>() as u32;
            let mut idx: u32 = 0;
            WinHttpQueryHeaders(
                h_req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut _ as *mut c_void),
                &mut len,
                &mut idx,
            )
            .map_err(|e| format!("Status query failed: {e}"))?;

            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let Some(loc) = query_winhttp_string_header(h_req.0, WINHTTP_QUERY_LOCATION) else {
                    return Err(format!("Redirect HTTP {status} missing Location header"));
                };
                let next = parsed
                    .join(loc.trim())
                    .map_err(|e| format!("Invalid redirect URL: {e}"))?;
                current_url = next.into();
                continue;
            }

            if status == 206 {
                if let Some(cr) = query_winhttp_string_header(h_req.0, WINHTTP_QUERY_CONTENT_RANGE) {
                    // Format: `bytes 0-0/15728640`
                    if let Some(total_str) = cr.split('/').nth(1) {
                        if let Ok(total) = total_str.trim().parse::<u64>() {
                            if total > 0 {
                                return Ok((true, total));
                            }
                        }
                    }
                }
            }

            if status == 200 || status == 206 {
                let total = query_winhttp_string_header(h_req.0, WINHTTP_QUERY_CONTENT_LENGTH)
                    .and_then(|s| s.trim().parse::<u64>().ok())
                    .unwrap_or(0);
                return Ok((false, total));
            }

            return Err(format!("Server returned HTTP {status}"));
        }
    }
    Err("Too many redirects while probing download.".into())
}

#[cfg(target_os = "windows")]
unsafe fn query_winhttp_string_header(h_req: *mut c_void, query_id: u32) -> Option<String> {
    let mut byte_len: u32 = 0;
    let mut idx: u32 = 0;
    let _ = WinHttpQueryHeaders(h_req, query_id, PCWSTR::null(), None, &mut byte_len, &mut idx);
    if byte_len == 0 || byte_len > 32_768 {
        return None;
    }
    let mut buf = vec![0u16; (byte_len as usize / 2) + 2];
    idx = 0;
    WinHttpQueryHeaders(
        h_req,
        query_id,
        PCWSTR::null(),
        Some(buf.as_mut_ptr() as *mut c_void),
        &mut byte_len,
        &mut idx,
    )
    .ok()?;
    let char_len = buf.iter().take_while(|&&c| c != 0).count();
    Some(String::from_utf16_lossy(&buf[..char_len]))
}

/// Streams a URL (optionally with a `Range: bytes=start-end` header and `max_bytes` cap) directly
/// to a file on disk, validating every redirect hop against `is_safe_public_http_url_resolved`.
#[cfg(target_os = "windows")]
fn stream_url_to_file(
    raw_url: &str,
    byte_range: Option<(u64, u64)>,
    dest_file: &Path,
    progress_counter: &AtomicU64,
    total_out: Option<&AtomicU64>,
    max_bytes: Option<u64>,
    relay_port: Option<u16>,
    cancel_flag: &AtomicBool,
) -> Result<u64, String> {
    let mut current_url = raw_url.trim().to_string();
    for _hop in 0..=MAX_DOWNLOAD_REDIRECTS {
        if cancel_flag.load(Ordering::Acquire) {
            return Err("Cancelled by user".into());
        }
        if !is_safe_download_hop_url(&current_url, relay_port) {
            return Err("Blocked unsafe, non-HTTP(S), or local/private download URL.".into());
        }
        let parsed = Url::parse(&current_url).map_err(|e| format!("Invalid URL: {e}"))?;
        let host = parsed.host_str().ok_or("Missing URL host")?;
        let is_https = parsed.scheme() == "https";
        let port = parsed
            .port_or_known_default()
            .unwrap_or(if is_https { 443 } else { 80 });
        let mut pq = parsed.path().to_string();
        if let Some(q) = parsed.query() {
            pq.push('?');
            pq.push_str(q);
        }

        unsafe {
            let agent = HSTRING::from("Shawn/1.0 (Windows NT 10.0; Win64; x64)");
            let (access_type, proxy_hstr) = if let Some(rp) = relay_port {
                (
                    WINHTTP_ACCESS_TYPE_NAMED_PROXY,
                    Some(HSTRING::from(format!("http=127.0.0.1:{rp};https=127.0.0.1:{rp}"))),
                )
            } else {
                (WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, None)
            };
            let proxy_pwstr = proxy_hstr
                .as_ref()
                .map(|h| PCWSTR(h.as_ptr()))
                .unwrap_or(PCWSTR::null());
            let h_session = WinHttpHandle(WinHttpOpen(
                &agent,
                access_type,
                proxy_pwstr,
                PCWSTR::null(),
                0,
            ));
            if h_session.0.is_null() {
                return Err("WinHttpOpen failed".into());
            }
            let _ = WinHttpSetTimeouts(h_session.0, 5000, 10000, 15000, 30000);

            let host_w = HSTRING::from(host);
            let h_conn = WinHttpHandle(WinHttpConnect(h_session.0, &host_w, port, 0));
            if h_conn.0.is_null() {
                return Err("WinHttpConnect failed".into());
            }
            let verb = HSTRING::from("GET");
            let obj = HSTRING::from(pq);
            let flags = if is_https {
                WINHTTP_FLAG_SECURE
            } else {
                WINHTTP_OPEN_REQUEST_FLAGS(0)
            };
            let h_req = WinHttpHandle(WinHttpOpenRequest(
                h_conn.0,
                &verb,
                &obj,
                PCWSTR::null(),
                PCWSTR::null(),
                std::ptr::null(),
                flags,
            ));
            if h_req.0.is_null() {
                return Err("WinHttpOpenRequest failed".into());
            }

            let no_redir: u32 = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
            WinHttpSetOption(
                Some(h_req.0),
                WINHTTP_OPTION_REDIRECT_POLICY,
                Some(&no_redir.to_ne_bytes()),
            )
            .map_err(|e| format!("Failed to disable automatic HTTP redirects: {e}"))?;

            let header_str = if let Some((start, end)) = byte_range {
                format!("Range: bytes={start}-{end}\r\n")
            } else {
                "Accept: */*\r\n".to_string()
            };
            let hdr_w: Vec<u16> = header_str.encode_utf16().collect();

            WinHttpSendRequest(h_req.0, Some(&hdr_w), None, 0, 0, 0)
                .map_err(|e| format!("SendRequest failed: {e}"))?;
            WinHttpReceiveResponse(h_req.0, std::ptr::null_mut())
                .map_err(|e| format!("ReceiveResponse failed: {e}"))?;

            let mut status: u32 = 0;
            let mut len = std::mem::size_of::<u32>() as u32;
            let mut idx: u32 = 0;
            WinHttpQueryHeaders(
                h_req.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                PCWSTR::null(),
                Some(&mut status as *mut _ as *mut c_void),
                &mut len,
                &mut idx,
            )
            .map_err(|e| format!("Status query failed: {e}"))?;

            if matches!(status, 301 | 302 | 303 | 307 | 308) {
                let Some(loc) = query_winhttp_string_header(h_req.0, WINHTTP_QUERY_LOCATION) else {
                    return Err(format!("Redirect HTTP {status} missing Location header"));
                };
                let next = parsed
                    .join(loc.trim())
                    .map_err(|e| format!("Invalid redirect URL: {e}"))?;
                current_url = next.into();
                continue;
            }

            if let Some((start, _)) = byte_range {
                if status != 206 && !(start == 0 && status == 200) {
                    return Err(format!("Range request returned HTTP {status}"));
                }
            } else if !(200..300).contains(&status) {
                return Err(format!("Download returned HTTP {status}"));
            }

            if let Some(tot_atomic) = total_out {
                if tot_atomic.load(Ordering::Relaxed) == 0 {
                    if let Some(cl) =
                        query_winhttp_string_header(h_req.0, WINHTTP_QUERY_CONTENT_LENGTH)
                            .and_then(|s| s.trim().parse::<u64>().ok())
                    {
                        if let Some(limit) = max_bytes {
                            if cl > limit {
                                return Err("Download exceeded maximum safety size limit.".into());
                            }
                        }
                        tot_atomic.store(cl, Ordering::Relaxed);
                    }
                }
            }

            let mut out_file =
                File::create(dest_file).map_err(|e| format!("Cannot write file: {e}"))?;
            let mut written_total = 0u64;
            let mut chunk = vec![0u8; 65_536];

            loop {
                if cancel_flag.load(Ordering::Acquire) {
                    drop(out_file);
                    let _ = fs::remove_file(dest_file);
                    return Err("Cancelled by user".into());
                }
                let mut avail: u32 = 0;
                WinHttpQueryDataAvailable(h_req.0, &mut avail)
                    .map_err(|e| format!("QueryDataAvailable failed: {e}"))?;
                if avail == 0 {
                    break;
                }
                let to_read = avail.min(chunk.len() as u32);
                let mut read: u32 = 0;
                WinHttpReadData(
                    h_req.0,
                    chunk.as_mut_ptr() as *mut c_void,
                    to_read,
                    &mut read,
                )
                .map_err(|e| format!("ReadData failed: {e}"))?;
                if read == 0 {
                    break;
                }
                written_total += read as u64;
                if let Some(limit) = max_bytes {
                    if written_total > limit {
                        drop(out_file);
                        let _ = fs::remove_file(dest_file);
                        return Err("Download exceeded maximum safety size limit.".into());
                    }
                }
                out_file
                    .write_all(&chunk[..read as usize])
                    .map_err(|e| format!("Disk write error: {e}"))?;
                progress_counter.fetch_add(read as u64, Ordering::Relaxed);
            }
            out_file.flush().ok();
            return Ok(written_total);
        }
    }
    Err("Too many redirects while downloading.".into())
}

#[cfg(not(target_os = "windows"))]
fn resolve_safe_redirect_url_unix(
    raw_url: &str,
    relay_port: Option<u16>,
) -> Result<(String, u32, Option<u64>, u64), String> {
    let mut current_url = raw_url.trim().to_string();
    for _hop in 0..=MAX_DOWNLOAD_REDIRECTS {
        if !is_safe_download_hop_url(&current_url, relay_port) {
            return Err("Blocked unsafe, non-HTTP(S), or local/private download URL.".to_string());
        }
        // Do NOT pass `-L`: manually validate every redirect hop against SSRF guard.
        let mut cmd = Command::new("/usr/bin/curl");
        cmd.args([
            "-q",
            "-g",
            "-sS",
            "--proto",
            "=http,https",
            "--max-time",
            "15",
            "-A",
            "Shawn/1.0 (Windows NT 10.0; Win64; x64)",
            "-r",
            "0-0",
            "-D",
            "-",
            "-o",
            "/dev/null",
        ]);
        if let Some(rp) = relay_port {
            cmd.args(["-x", &format!("http://127.0.0.1:{rp}")]);
        }
        cmd.args(["--", &current_url]);
        let output = cmd
            .stdin(Stdio::null())
            .output()
            .map_err(|e| format!("curl probe failed: {e}"))?;

        let headers_raw = String::from_utf8_lossy(&output.stdout);
        let mut last_status: u32 = 0;
        let mut content_range_total: Option<u64> = None;
        let mut content_length: u64 = 0;
        let mut location_hdr: Option<String> = None;

        for line in headers_raw.lines() {
            let trimmed = line.trim();
            if let Some(rest) = trimmed.strip_prefix("HTTP/") {
                if let Some(code_tok) = rest.split_whitespace().nth(1) {
                    if let Ok(code) = code_tok.parse::<u32>() {
                        last_status = code;
                        content_range_total = None;
                        content_length = 0;
                        location_hdr = None;
                    }
                }
            } else {
                let lower = trimmed.to_ascii_lowercase();
                if let Some(val) = lower.strip_prefix("content-range:") {
                    if let Some(tot_s) = val.split('/').nth(1) {
                        if let Ok(tot) = tot_s.trim().parse::<u64>() {
                            if tot > 0 {
                                content_range_total = Some(tot);
                            }
                        }
                    }
                } else if let Some(val) = lower.strip_prefix("content-length:") {
                    if let Ok(cl) = val.trim().parse::<u64>() {
                        content_length = cl;
                    }
                } else if lower.starts_with("location:") {
                    let raw_loc = trimmed[9..].trim();
                    if !raw_loc.is_empty() {
                        location_hdr = Some(raw_loc.to_string());
                    }
                }
            }
        }

        if matches!(last_status, 301 | 302 | 303 | 307 | 308) {
            let Some(loc) = location_hdr else {
                return Err(format!("Redirect HTTP {last_status} missing Location header"));
            };
            let base = Url::parse(&current_url).map_err(|e| e.to_string())?;
            let next = base
                .join(&loc)
                .map_err(|e| format!("Invalid redirect URL: {e}"))?;
            current_url = next.into();
            continue;
        }
        return Ok((current_url, last_status, content_range_total, content_length));
    }
    Err("Too many redirects while probing download.".to_string())
}

#[cfg(not(target_os = "windows"))]
fn probe_range_support(raw_url: &str, relay_port: Option<u16>) -> Result<(bool, u64), String> {
    let (_final_url, last_status, content_range_total, content_length) =
        resolve_safe_redirect_url_unix(raw_url, relay_port)?;
    if last_status == 206 {
        if let Some(total) = content_range_total {
            return Ok((true, total));
        }
    }
    if (200..300).contains(&last_status) {
        return Ok((false, content_length));
    }
    Err(format!("Server returned HTTP {last_status}"))
}

#[cfg(not(target_os = "windows"))]
fn stream_url_to_file(
    raw_url: &str,
    byte_range: Option<(u64, u64)>,
    dest_file: &Path,
    progress_counter: &AtomicU64,
    total_out: Option<&AtomicU64>,
    max_bytes: Option<u64>,
    relay_port: Option<u16>,
    cancel_flag: &AtomicBool,
) -> Result<u64, String> {
    if cancel_flag.load(Ordering::Acquire) {
        return Err("Cancelled by user".to_string());
    }
    let (final_url, _status, cr_total, cl_total) =
        resolve_safe_redirect_url_unix(raw_url, relay_port)?;
    if !is_safe_download_hop_url(&final_url, relay_port) {
        return Err("Blocked unsafe, non-HTTP(S), or local/private download URL.".to_string());
    }
    let probed_total = cr_total.unwrap_or(cl_total);
    if let Some(tot_atomic) = total_out {
        if tot_atomic.load(Ordering::Relaxed) == 0 && byte_range.is_none() && probed_total > 0 {
            tot_atomic.store(probed_total, Ordering::Relaxed);
        }
    }

    let mut cmd = Command::new("/usr/bin/curl");
    cmd.args([
        "-q",
        "-g",
        "-fsS",
        "--proto",
        "=http,https",
        "--max-redirs",
        "0",
        "--max-time",
        "3600",
        "-A",
        "Shawn/1.0 (Windows NT 10.0; Win64; x64)",
    ]);
    if let Some(rp) = relay_port {
        cmd.args(["-x", &format!("http://127.0.0.1:{rp}")]);
    }
    if let Some((start, end)) = byte_range {
        cmd.args(["-r", &format!("{start}-{end}")]);
    }
    cmd.arg("--");
    cmd.arg(&final_url);
    cmd.stdin(Stdio::null());
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Failed spawning /usr/bin/curl: {e}"))?;

    let mut out_file =
        File::create(dest_file).map_err(|e| format!("Cannot write destination file: {e}"))?;
    let mut written_total = 0u64;

    if let Some(mut stdout) = child.stdout.take() {
        let mut chunk = vec![0u8; 65_536];
        loop {
            if cancel_flag.load(Ordering::Acquire) {
                let _ = child.kill();
                let _ = child.wait();
                drop(out_file);
                let _ = fs::remove_file(dest_file);
                return Err("Cancelled by user".to_string());
            }
            let read = stdout
                .read(&mut chunk)
                .map_err(|e| format!("Network stream read error: {e}"))?;
            if read == 0 {
                break;
            }
            written_total += read as u64;
            if let Some(limit) = max_bytes {
                if written_total > limit {
                    let _ = child.kill();
                    let _ = child.wait();
                    drop(out_file);
                    let _ = fs::remove_file(dest_file);
                    return Err("Download exceeded maximum safety size limit.".to_string());
                }
            }
            out_file
                .write_all(&chunk[..read])
                .map_err(|e| format!("Disk write error: {e}"))?;
            progress_counter.fetch_add(read as u64, Ordering::Relaxed);
        }
    }
    out_file.flush().ok();

    let status = child
        .wait()
        .map_err(|e| format!("curl process wait error: {e}"))?;
    if !status.success() {
        return Err(format!("HTTP stream exited with {status}"));
    }
    Ok(written_total)
}

fn job_temp_sibling(save_path: &Path, job_id: u64, suffix: &str) -> PathBuf {
    let fname = save_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let temp_name = format!("{fname}.shawn_job{job_id}.{suffix}");
    save_path.with_file_name(temp_name)
}

/// Executes a 4-Thread Parallel Chunked `WinHTTP` Range Download when supported (`>= 512 KB`),
/// falling back seamlessly to single-stream download otherwise.
fn execute_4thread_or_stream_download(
    raw_url: &str,
    save_path: &Path,
    dl_counter: &Arc<AtomicU64>,
    tot_counter: &Arc<AtomicU64>,
    jobs_ref: &Arc<Mutex<Vec<DownloadJobInternal>>>,
    job_id: u64,
    relay_port: Option<u16>,
    cancel_flag: &AtomicBool,
) -> Result<(), String> {
    if cancel_flag.load(Ordering::Acquire) {
        return Err("Cancelled by user".to_string());
    }
    if !is_safe_download_hop_url(raw_url, relay_port) {
        return Err("Blocked unsafe, non-HTTP(S), or local/private download URL.".to_string());
    }
    let (supports_range, probed_total) =
        probe_range_support(raw_url, relay_port).unwrap_or((false, 0));
    if probed_total > 0 {
        tot_counter.store(probed_total, Ordering::Relaxed);
    }

    if supports_range && probed_total >= 524_288 {
        if let Ok(mut list) = jobs_ref.lock() {
            if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                j.mode_label = "4-Thread Turbo".to_string();
                j.threads = 4;
            }
        }

        let part_size = probed_total / 4;
        let part_paths: Vec<PathBuf> = (0..4)
            .map(|i| job_temp_sibling(save_path, job_id, &format!("part{i}")))
            .collect();

        let parallel_ok = std::thread::scope(|s| {
            let mut handles = Vec::with_capacity(4);
            for i in 0..4u64 {
                let start = i * part_size;
                let end = if i == 3 {
                    probed_total - 1
                } else {
                    (i + 1) * part_size - 1
                };
                let p_path = part_paths[i as usize].clone();
                let counter_ref = dl_counter.as_ref();
                let expected_part_max = Some((end - start).saturating_add(65_536));
                handles.push(s.spawn(move || {
                    stream_url_to_file(
                        raw_url,
                        Some((start, end)),
                        &p_path,
                        counter_ref,
                        None,
                        expected_part_max,
                        relay_port,
                        cancel_flag,
                    )
                }));
            }
            handles.into_iter().all(|h| h.join().ok().and_then(|r| r.ok()).is_some())
        });

        if cancel_flag.load(Ordering::Acquire) {
            for p in &part_paths {
                let _ = fs::remove_file(p);
            }
            return Err("Cancelled by user".to_string());
        }

        if parallel_ok {
            let final_tmp = job_temp_sibling(save_path, job_id, "merging");
            let merge_res = (|| -> Result<(), String> {
                let mut out =
                    File::create(&final_tmp).map_err(|e| format!("Merge create failed: {e}"))?;
                let mut buf = vec![0u8; 131_072];
                for p in &part_paths {
                    let mut f = File::open(p).map_err(|e| format!("Part open failed: {e}"))?;
                    loop {
                        let n = f.read(&mut buf).map_err(|e| format!("Part read failed: {e}"))?;
                        if n == 0 {
                            break;
                        }
                        out.write_all(&buf[..n])
                            .map_err(|e| format!("Merge write failed: {e}"))?;
                    }
                }
                out.flush().ok();
                Ok(())
            })();

            for p in &part_paths {
                let _ = fs::remove_file(p);
            }

            if merge_res.is_ok() && fs::rename(&final_tmp, save_path).is_ok() {
                return Ok(());
            }
            let _ = fs::remove_file(&final_tmp);
        } else {
            for p in &part_paths {
                let _ = fs::remove_file(p);
            }
        }
    }

    if cancel_flag.load(Ordering::Acquire) {
        return Err("Cancelled by user".to_string());
    }

    // Fallback: Single-Stream Direct Download
    dl_counter.store(0, Ordering::Relaxed);
    if let Ok(mut list) = jobs_ref.lock() {
        if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
            j.mode_label = "Direct Stream".to_string();
            j.threads = 1;
        }
    }
    let tmp = job_temp_sibling(save_path, job_id, "part");
    stream_url_to_file(
        raw_url,
        None,
        &tmp,
        dl_counter,
        Some(tot_counter),
        None,
        relay_port,
        cancel_flag,
    )?;
    if cancel_flag.load(Ordering::Acquire) {
        let _ = fs::remove_file(&tmp);
        return Err("Cancelled by user".to_string());
    }
    let _ = fs::remove_file(save_path);
    fs::rename(&tmp, save_path).map_err(|e| format!("Rename failed: {e}"))?;
    Ok(())
}

/// Downloads an open, non-DRM HLS `.m3u8` stream by streaming its `.ts` media segments
/// with strict playlist size, segment count, per-segment size, and total output caps.
fn download_open_hls_playlist(
    playlist_url: &str,
    save_path: &Path,
    dl_counter: &Arc<AtomicU64>,
    jobs_ref: &Arc<Mutex<Vec<DownloadJobInternal>>>,
    job_id: u64,
    relay_port: Option<u16>,
    cancel_flag: &AtomicBool,
) -> Result<(), String> {
    const MAX_HLS_PLAYLIST_BYTES: u64 = 2 * 1024 * 1024;
    const MAX_HLS_SEGMENTS: usize = 2_000;
    const MAX_HLS_SEGMENT_BYTES: u64 = 32 * 1024 * 1024;
    const MAX_HLS_TOTAL_BYTES: u64 = 4 * 1024 * 1024 * 1024;

    if cancel_flag.load(Ordering::Acquire) {
        return Err("Cancelled by user".into());
    }
    if !is_safe_download_hop_url(playlist_url, relay_port) {
        return Err("Blocked unsafe or private HLS playlist URL.".into());
    }
    let tmp_m3u8 = job_temp_sibling(save_path, job_id, "m3u8.tmp");
    let dummy = AtomicU64::new(0);
    stream_url_to_file(
        playlist_url,
        None,
        &tmp_m3u8,
        &dummy,
        None,
        Some(MAX_HLS_PLAYLIST_BYTES),
        relay_port,
        cancel_flag,
    )?;
    let mut text = fs::read_to_string(&tmp_m3u8).unwrap_or_default();
    let _ = fs::remove_file(&tmp_m3u8);

    if text.contains("#EXT-X-KEY") && !text.contains("METHOD=NONE") {
        return Err("Encrypted DRM HLS stream — Shawn respects DRM copyright locks.".into());
    }

    let mut base_url = Url::parse(playlist_url).map_err(|e| e.to_string())?;

    // If master playlist (`#EXT-X-STREAM-INF`), pick highest/last variant playlist
    if text.contains("#EXT-X-STREAM-INF") {
        let variant = text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .last()
            .ok_or("No variant stream found in master m3u8")?;
        let variant_url = base_url.join(variant).map_err(|e| e.to_string())?;
        if !is_safe_download_hop_url(variant_url.as_str(), relay_port) {
            return Err("Blocked unsafe or non-public HLS variant URL (SSRF guard).".into());
        }
        base_url = variant_url.clone();
        stream_url_to_file(
            variant_url.as_str(),
            None,
            &tmp_m3u8,
            &dummy,
            None,
            Some(MAX_HLS_PLAYLIST_BYTES),
            relay_port,
            cancel_flag,
        )?;
        text = fs::read_to_string(&tmp_m3u8).unwrap_or_default();
        let _ = fs::remove_file(&tmp_m3u8);
        if text.contains("#EXT-X-KEY") && !text.contains("METHOD=NONE") {
            return Err("Encrypted DRM HLS variant — skipped.".into());
        }
    }

    let segments: Vec<String> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|l| base_url.join(l).ok())
        .map(String::from)
        .filter(|u| is_safe_public_http_url(u))
        .take(MAX_HLS_SEGMENTS + 1)
        .collect();

    if segments.is_empty() {
        return Err("No valid public .ts segments found in playlist.".into());
    }
    if segments.len() > MAX_HLS_SEGMENTS {
        return Err(format!(
            "HLS playlist exceeded safety cap ({MAX_HLS_SEGMENTS} segments)."
        ));
    }

    let seg_tmp = job_temp_sibling(save_path, job_id, "seg.tmp");
    let merge_tmp = job_temp_sibling(save_path, job_id, "hls.tmp");
    let mut out = File::create(&merge_tmp).map_err(|e| format!("Cannot create output: {e}"))?;
    let total_segs = segments.len();
    let mut total_written = 0u64;

    for (idx, seg_url) in segments.iter().enumerate() {
        if cancel_flag.load(Ordering::Acquire) {
            let _ = fs::remove_file(&seg_tmp);
            drop(out);
            let _ = fs::remove_file(&merge_tmp);
            return Err("Cancelled by user".into());
        }
        let seg_bytes = stream_url_to_file(
            seg_url,
            None,
            &seg_tmp,
            dl_counter,
            None,
            Some(MAX_HLS_SEGMENT_BYTES),
            relay_port,
            cancel_flag,
        )?;
        total_written = total_written.saturating_add(seg_bytes);
        if total_written > MAX_HLS_TOTAL_BYTES {
            let _ = fs::remove_file(&seg_tmp);
            drop(out);
            let _ = fs::remove_file(&merge_tmp);
            return Err("HLS download exceeded 4 GB safety limit.".into());
        }
        if let Ok(mut seg_file) = File::open(&seg_tmp) {
            io::copy(&mut seg_file, &mut out)
                .map_err(|e| format!("Segment write failed: {e}"))?;
        }
        let _ = fs::remove_file(&seg_tmp);

        let pct = (((idx + 1) * 99) / total_segs.max(1)) as u8;
        if let Ok(mut list) = jobs_ref.lock() {
            if let Some(j) = list.iter_mut().find(|x| x.id == job_id) {
                j.progress_override = Some(pct);
            }
        }
    }
    out.flush().ok();
    let _ = fs::remove_file(save_path);
    fs::rename(&merge_tmp, save_path).map_err(|e| format!("Finalize HLS failed: {e}"))?;
    Ok(())
}

fn parse_ytdlp_destination_path(line: &str) -> Option<PathBuf> {
    if let Some(dest) = line.strip_prefix("[download] Destination: ") {
        return Some(PathBuf::from(dest.trim()));
    }
    if let Some(dest) = line.strip_prefix("[ExtractAudio] Destination: ") {
        return Some(PathBuf::from(dest.trim()));
    }
    if let Some(rest) = line.strip_prefix("[Merger] Merging formats into \"") {
        if let Some(path_str) = rest.strip_suffix('"') {
            return Some(PathBuf::from(path_str.trim()));
        }
    }
    if let Some(rest) = line.strip_prefix("[download] ") {
        if let Some(path_str) = rest.strip_suffix(" has already been downloaded") {
            return Some(PathBuf::from(path_str.trim()));
        }
    }
    None
}

/// Strips radio/playlist query noise (`&list=RD...`, `&start_radio=1`, `&index=...`, `&pp=...`)
/// from YouTube Watch URLs while preserving the exact case-sensitive 11-char `v=` video ID.
pub fn normalize_social_video_url(raw_url: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(host) = parsed.host_str() {
            if host.to_ascii_lowercase().contains("youtube.com") && parsed.path() == "/watch" {
                if let Some((_, vid)) = parsed.query_pairs().find(|(k, _)| k == "v") {
                    if !vid.is_empty() {
                        return format!("https://www.youtube.com/watch?v={vid}");
                    }
                }
            }
        }
    }
    raw_url.to_string()
}

fn parse_ytdlp_progress(line: &str) -> Option<(u8, Option<u64>)> {
    if !line.contains("[download]") || !line.contains('%') {
        return None;
    }
    let before_pct = line.split('%').next()?;
    let token = before_pct.split_whitespace().last()?;
    let val: f64 = token.parse().ok()?;
    let pct = val.round().clamp(0.0, 100.0) as u8;

    let mut total_bytes = None;
    if let Some(after_of) = line.split(" of ").nth(1) {
        let size_tok = after_of
            .trim()
            .trim_start_matches('~')
            .split_whitespace()
            .next()
            .unwrap_or("");
        if let Some(num_s) = size_tok.strip_suffix("MiB") {
            if let Ok(mb) = num_s.parse::<f64>() {
                total_bytes = Some((mb * 1024.0 * 1024.0) as u64);
            }
        } else if let Some(num_s) = size_tok.strip_suffix("GiB") {
            if let Ok(gb) = num_s.parse::<f64>() {
                total_bytes = Some((gb * 1024.0 * 1024.0 * 1024.0) as u64);
            }
        } else if let Some(num_s) = size_tok.strip_suffix("KiB") {
            if let Ok(kb) = num_s.parse::<f64>() {
                total_bytes = Some((kb * 1024.0) as u64);
            }
        }
    }
    Some((pct, total_bytes))
}

fn guess_extension(raw_url: &str) -> &'static str {
    let lower = Url::parse(raw_url)
        .ok()
        .map(|u| u.path().to_ascii_lowercase())
        .unwrap_or_else(|| raw_url.to_ascii_lowercase());
    for ext in [
        "mp4", "webm", "mkv", "mov", "mp3", "m4a", "aac", "wav", "ogg", "flac", "zip", "pdf", "exe",
    ] {
        if lower.ends_with(&format!(".{ext}")) {
            return ext;
        }
    }
    "mp4"
}

fn derive_display_name_from_url(raw_url: &str, format: &str) -> String {
    if let Ok(parsed) = Url::parse(raw_url) {
        if let Some(seg) = parsed
            .path_segments()
            .and_then(|s| s.filter(|x| !x.is_empty()).last())
        {
            let decoded = url::form_urlencoded::parse(seg.as_bytes())
                .map(|(k, v)| if v.is_empty() { k.into_owned() } else { format!("{k}={v}") })
                .next()
                .unwrap_or_else(|| seg.to_string());
            if !decoded.is_empty() {
                return decoded;
            }
        }
    }
    format!("Media Stream ({format})")
}

fn is_windows_reserved_device_name(stem: &str) -> bool {
    let upper = stem
        .split('.')
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    )
}

pub fn build_safe_output_filename(title_hint: Option<&str>, raw_url: &str, default_ext: &str) -> String {
    let url_stem = Url::parse(raw_url)
        .ok()
        .and_then(|u| {
            u.path_segments()
                .and_then(|s| s.filter(|x| !x.is_empty()).last())
                .map(|s| s.to_string())
        })
        .unwrap_or_default();

    let base = title_hint
        .filter(|t| !t.trim().is_empty())
        .unwrap_or(&url_stem);

    // Strip Unicode BiDi override characters (e.g. U+202E RLO extension spoofing) and unsafe chars
    let sanitized: String = base
        .chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            )
        })
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .chars()
        .take(85)
        .collect();

    let mut clean_base = if sanitized.is_empty() {
        "banana_media_download".to_string()
    } else {
        sanitized
    };
    if is_windows_reserved_device_name(&clean_base) {
        clean_base = format!("file_{clean_base}");
    }

    let lower = clean_base.to_ascii_lowercase();
    if lower.ends_with(&format!(".{default_ext}")) {
        clean_base
    } else {
        let stripped = clean_base
            .strip_suffix(".m3u8")
            .or_else(|| clean_base.strip_suffix(".M3U8"))
            .unwrap_or(&clean_base);
        format!("{stripped}.{default_ext}")
    }
}

/// Sanitizes an untrusted filename (e.g. from `Content-Disposition` or WebView2 `default_path`)
/// against Unicode BiDi/RLO extension spoofing (`\u{202E}`), control characters, path separators,
/// and Windows reserved device names (`CON`, `PRN`, `AUX`, `NUL`, `COM1`-`COM9`, `LPT1`-`LPT9`).
pub fn sanitize_download_filename(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|&c| {
            !matches!(
                c,
                '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            )
        })
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect::<String>()
        .trim()
        .trim_matches('.')
        .chars()
        .take(140)
        .collect();

    let base = if cleaned.is_empty() {
        "download".to_string()
    } else {
        cleaned
    };

    if is_windows_reserved_device_name(&base) {
        format!("file_{base}")
    } else {
        base
    }
}

pub fn unique_destination_path(dir: &Path, filename: &str) -> PathBuf {
    let safe_name = sanitize_download_filename(filename);
    let candidate = dir.join(&safe_name);
    if !candidate.exists() {
        return candidate;
    }
    let stem = Path::new(&safe_name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let ext = Path::new(&safe_name)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("");
    for i in 1..1000 {
        let next_name = if ext.is_empty() {
            format!("{stem} ({i})")
        } else {
            format!("{stem} ({i}).{ext}")
        };
        let p = dir.join(next_name);
        if !p.exists() {
            return p;
        }
    }
    candidate
}

fn normalize_custom_download_path(raw: &str) -> Option<PathBuf> {
    let trimmed = raw.trim().trim_matches('"');
    if trimmed.is_empty() {
        return None;
    }
    if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        let home = std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from)?;
        return Some(home.join(rest));
    }
    if trimmed == "~" {
        return std::env::var_os("HOME")
            .or_else(|| std::env::var_os("USERPROFILE"))
            .map(PathBuf::from);
    }
    Some(PathBuf::from(trimmed))
}

/// Opens the native Windows 10/11 COM `IFileOpenDialog` (`FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM`).
pub fn pick_download_folder_dialog(initial_dir: &Path, is_en: bool) -> Option<PathBuf> {
    #[cfg(target_os = "windows")]
    {
        use windows::Win32::Foundation::HWND;
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Shell::{
            FileOpenDialog, IFileOpenDialog, IShellItem, SHCreateItemFromParsingName,
            FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
        };

        unsafe {
            let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let should_uninit = hr.is_ok();
            let result = (|| -> Option<PathBuf> {
                let dlg: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
                let opts = dlg.GetOptions().ok()?;
                dlg.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)
                    .ok()?;
                let title = if is_en {
                    "Select Default Download Folder — Shawn"
                } else {
                    "Chọn thư mục lưu file tải về mặc định — Shawn"
                };
                let _ = dlg.SetTitle(&HSTRING::from(title));
                if initial_dir.is_dir() {
                    let init_h = HSTRING::from(initial_dir.to_string_lossy().as_ref());
                    if let Ok(item) = SHCreateItemFromParsingName::<_, _, IShellItem>(&init_h, None)
                    {
                        let _ = dlg.SetFolder(&item);
                    }
                }
                dlg.Show(HWND::default()).ok()?;
                let item = dlg.GetResult().ok()?;
                let pw = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
                if pw.is_null() {
                    return None;
                }
                let len = (0..32768usize).take_while(|&i| *pw.0.add(i) != 0).count();
                let slice = std::slice::from_raw_parts(pw.0, len);
                let chosen = String::from_utf16_lossy(slice);
                CoTaskMemFree(Some(pw.0 as *const c_void));
                if chosen.trim().is_empty() {
                    None
                } else {
                    Some(PathBuf::from(chosen))
                }
            })();
            if should_uninit {
                CoUninitialize();
            }
            result
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = (initial_dir, is_en);
        None
    }
}

/// Deterministic self-test for Persistent Download History (`downloads_history.json`) and
/// Runtime Custom Default Download Folder configuration.
pub fn run_download_history_self_test() {
    let base = std::env::temp_dir().join("BananaBrowser_DownloadHistory_SelfTest");
    let _ = fs::remove_dir_all(&base);
    let data_dir = base.join("data");
    let custom_dl = base.join("CustomDownloads");

    let mgr = MediaDownloadManager::new_with_custom_dir(data_dir.clone(), "");
    assert!(!mgr.is_using_custom_downloads_folder());

    // 1. Switch to custom download directory and verify write-probe + active folder resolution
    let applied = mgr
        .set_custom_downloads_dir(&custom_dl.to_string_lossy())
        .expect("Custom download folder should be created and accepted");
    assert_eq!(applied.as_deref(), Some(custom_dl.as_path()));
    assert!(mgr.is_using_custom_downloads_folder());
    assert_eq!(mgr.active_downloads_folder(), custom_dl);

    // 2. Record two completed downloads and verify disk persistence across manager restart
    let sample_file = custom_dl.join("Banana_Demo_1080p.mp4");
    fs::write(&sample_file, vec![0x42u8; 4096]).expect("Sample file write");
    mgr.record_completed_browser_download(sample_file.clone(), "Banana_Demo_1080p.mp4".to_string());
    let missing_file = custom_dl.join("Deleted_Archive.zip");
    mgr.record_completed_browser_download(missing_file, "Deleted_Archive.zip".to_string());
    drop(mgr);

    let reloaded = MediaDownloadManager::new_with_custom_dir(
        data_dir,
        &custom_dl.to_string_lossy(),
    );
    let snap = reloaded.snapshot(1);
    assert_eq!(snap.total_history_count, 2);
    assert!(snap.is_custom_downloads_dir);
    assert_eq!(snap.jobs[0].filename, "Deleted_Archive.zip");
    assert!(!snap.jobs[0].file_exists);
    assert_eq!(snap.jobs[1].filename, "Banana_Demo_1080p.mp4");
    assert!(snap.jobs[1].file_exists);
    // Job ID resolution must succeed for existing recorded file and reject unknown/deleted IDs
    assert!(reloaded.resolve_completed_job_path_by_id(snap.jobs[1].id).is_some());
    assert!(reloaded.resolve_completed_job_path_by_id(snap.jobs[0].id).is_none());
    assert!(reloaded.resolve_completed_job_path_by_id(999_999).is_none());

    // 3. Single item removal + full clear + reset to OS default Downloads
    assert!(reloaded.remove_history_item(snap.jobs[0].id));
    assert_eq!(reloaded.snapshot(1).total_history_count, 1);
    assert_eq!(reloaded.clear_completed_history(), 1);
    assert_eq!(reloaded.snapshot(1).total_history_count, 0);
    assert_eq!(reloaded.set_custom_downloads_dir(""), Ok(None));
    assert!(!reloaded.is_using_custom_downloads_folder());

    // 4. Verify Executable Risk Classifier, RLO / Reserved Name Sanitizer, SSRF Guard & MotW Tagging
    assert!(is_high_risk_executable_path(Path::new("Update_Patch.EXE")));
    assert!(is_high_risk_executable_path(Path::new("invoice_macro.ps1")));
    assert!(is_high_risk_executable_path(Path::new("shortcut.lnk")));
    assert!(is_high_risk_executable_path(Path::new("disk.iso")));
    assert!(!is_high_risk_executable_path(Path::new("Banana_Demo_1080p.mp4")));

    let rlo_clean = build_safe_output_filename(Some("invoice_\u{202E}gpj.exe"), "https://a.com/x.mp4", "mp4");
    assert!(!rlo_clean.contains('\u{202E}'), "RLO U+202E spoofing character must be stripped");
    let dev_clean = build_safe_output_filename(Some("CON"), "https://a.com/x.mp4", "mp4");
    assert!(dev_clean.starts_with("file_"), "Windows reserved device names must be prefixed");

    assert!(!is_safe_public_http_url("file:///etc/passwd"));
    assert!(!is_safe_public_http_url("http://127.0.0.1:8080/secret"));
    assert!(!is_safe_public_http_url("http://192.168.1.1/admin"));
    assert!(!is_safe_public_http_url("--exec=calc.exe"));
    assert!(is_safe_public_http_url("https://cdn.example.com/video.mp4"));

    let motw_exe = custom_dl.join("untrusted_sample.exe");
    fs::write(&motw_exe, b"MZ-test").expect("Write sample exe");
    apply_mark_of_the_web(
        &motw_exe,
        "https://cdn.unknown-site.example/files/untrusted_sample.exe?secret_token=123",
    );
    #[cfg(target_os = "windows")]
    {
        let ads_path = format!("{}:Zone.Identifier", motw_exe.display());
        if let Ok(ads_txt) = fs::read_to_string(&ads_path) {
            assert!(ads_txt.contains("ZoneId=3"));
            assert!(ads_txt.contains("HostUrl=https://cdn.unknown-site.example/"));
            assert!(
                !ads_txt.contains("secret_token"),
                "MotW HostUrl must strip private query tokens"
            );
        }
    }

    let _ = fs::remove_dir_all(&base);
}

/// Identifies executable, installer, archive-mount, or script file extensions that could carry
/// malware/trojans, ensuring Windows Defender SmartScreen reputation checks are enforced.
pub fn is_high_risk_executable_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();
    matches!(
        ext.as_str(),
        "exe"
            | "msi"
            | "msp"
            | "msix"
            | "appx"
            | "bat"
            | "cmd"
            | "ps1"
            | "ps2"
            | "psm1"
            | "vbs"
            | "vbe"
            | "js"
            | "jse"
            | "wsf"
            | "wsh"
            | "scr"
            | "hta"
            | "cpl"
            | "com"
            | "jar"
            | "reg"
            | "lnk"
            | "url"
            | "pif"
            | "scf"
            | "chm"
            | "iso"
            | "img"
            | "vhd"
            | "vhdx"
            | "dll"
            | "ocx"
            | "inf"
            | "svg"
            | "sh"
            | "appref-ms"
            | "jnlp"
            | "msu"
            | "diagcab"
            | "settingcontent-ms"
            | "library-ms"
            | "search-ms"
            | "docm"
            | "xlsm"
            | "pptm"
            | "dotm"
            | "xltm"
            | "sct"
            | "wsc"
            | "xsl"
            | "py"
            | "pyw"
            | "msc"
            | "xll"
            | "xlam"
            | "ppam"
            | "sldm"
            | "potm"
            | "appinstaller"
            | "msixbundle"
            | "appxbundle"
            | "rdp"
            | "mht"
            | "mhtml"
            | "website"
            | "vb"
            | "shs"
            | "xbap"
            | "iqy"
            | "slk"
            | "psd1"
            | "searchconnector-ms"
    )
}

/// Writes the OS Internet Quarantine / `Mark-of-the-Web` (`Zone.Identifier`, `ZoneId=3`) metadata
/// onto downloaded files so **Windows Defender SmartScreen** & Antivirus automatically verify
/// digital signatures and block untrusted malware before execution (matching Chrome & Edge security).
/// Strips query parameters/tokens from `HostUrl` to protect user privacy.
pub fn apply_mark_of_the_web(save_path: &Path, source_url: &str) {
    if !save_path.is_file() {
        return;
    }
    let sanitized_origin = Url::parse(source_url)
        .ok()
        .and_then(|u| {
            if matches!(u.scheme(), "http" | "https") {
                u.host_str().map(|h| format!("{}://{h}/", u.scheme()))
            } else {
                None
            }
        })
        .unwrap_or_else(|| "about:internet".to_string());

    #[cfg(target_os = "windows")]
    {
        let ads_path = format!("{}:Zone.Identifier", save_path.display());
        let zone_content =
            format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={sanitized_origin}\r\n");
        let _ = fs::write(ads_path, zone_content.as_bytes());
    }

    #[cfg(not(target_os = "windows"))]
    {
        let _ = sanitized_origin;
    }
}

fn short_url_host(raw_url: &str) -> String {
    Url::parse(raw_url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .unwrap_or_else(|| "web".to_string())
}

fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

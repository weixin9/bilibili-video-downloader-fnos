use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{Arc, OnceLock},
};

use parking_lot::{Mutex, RwLock};
use tokio::sync::{Notify, broadcast};

use crate::{
    bili_client::BiliClient,
    config::Config,
    downloader::download_manager::DownloadManager,
    events::ServerEvent,
    fav_watcher::FavWatchStatus,
    plugin::plugin_manager::PluginManager,
    watch_later_watcher::WatchLaterWatchStatus,
};

pub type AppHandle = Arc<AppContext>;

const MAX_RECENT_LOGS: usize = 500;

pub struct AppContext {
    pub data_dir: PathBuf,
    pub share_dirs: Vec<PathBuf>,
    pub config: RwLock<Config>,
    pub bili_client: OnceLock<BiliClient>,
    pub download_manager: OnceLock<DownloadManager>,
    pub plugin_manager: OnceLock<PluginManager>,
    pub event_tx: broadcast::Sender<ServerEvent>,
    pub fav_watch_notify: Arc<Notify>,
    pub fav_watch_lock: tokio::sync::Mutex<()>,
    pub fav_watch_status: Mutex<FavWatchStatus>,
    pub watch_later_notify: Arc<Notify>,
    pub watch_later_lock: tokio::sync::Mutex<()>,
    pub watch_later_status: Mutex<WatchLaterWatchStatus>,
    recent_logs: Mutex<VecDeque<String>>,
}

impl AppContext {
    pub fn new(data_dir: PathBuf, share_dirs: Vec<PathBuf>) -> eyre::Result<AppHandle> {
        std::fs::create_dir_all(&data_dir)?;
        let config = Config::load(&data_dir, &share_dirs)?;
        let (event_tx, _) = broadcast::channel(2048);

        Ok(Arc::new(Self {
            data_dir,
            share_dirs,
            config: RwLock::new(config),
            bili_client: OnceLock::new(),
            download_manager: OnceLock::new(),
            plugin_manager: OnceLock::new(),
            event_tx,
            fav_watch_notify: Arc::new(Notify::new()),
            fav_watch_lock: tokio::sync::Mutex::new(()),
            fav_watch_status: Mutex::new(FavWatchStatus::default()),
            watch_later_notify: Arc::new(Notify::new()),
            watch_later_lock: tokio::sync::Mutex::new(()),
            watch_later_status: Mutex::new(WatchLaterWatchStatus::default()),
            recent_logs: Mutex::new(VecDeque::with_capacity(MAX_RECENT_LOGS)),
        }))
    }

    pub fn push_recent_log(&self, json_raw: String) {
        let mut logs = self.recent_logs.lock();
        if logs.len() >= MAX_RECENT_LOGS {
            logs.pop_front();
        }
        logs.push_back(json_raw);
    }

    pub fn get_recent_logs(&self) -> Vec<String> {
        self.recent_logs.lock().iter().cloned().collect()
    }
}

pub fn parse_share_dirs_from_env() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(raw) = std::env::var("TRIM_DATA_SHARE_PATHS") {
        for part in raw.split(':') {
            let trimmed = part.trim();
            if !trimmed.is_empty() {
                dirs.push(PathBuf::from(trimmed));
            }
        }
    }
    if dirs.is_empty()
        && let Ok(app_name) = std::env::var("TRIM_APPNAME")
    {
        let fallback = PathBuf::from("/var/apps").join(app_name).join("shares");
        if fallback.exists()
            && let Ok(entries) = std::fs::read_dir(&fallback)
        {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_dir() {
                    dirs.push(p);
                }
            }
        }
    }
    dirs
}

pub fn default_data_dir() -> PathBuf {
    if let Ok(dir) = std::env::var("APP_DATA_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    if let Ok(dir) = std::env::var("TRIM_PKGVAR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("data")
}

pub fn default_download_dir(data_dir: &Path, share_dirs: &[PathBuf]) -> PathBuf {
    if let Ok(dir) = std::env::var("DOWNLOAD_DIR")
        && !dir.trim().is_empty()
    {
        return PathBuf::from(dir);
    }
    if let Some(first_share) = share_dirs.first() {
        return first_share.clone();
    }
    data_dir.join("视频下载")
}

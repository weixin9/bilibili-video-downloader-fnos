use std::{
    fs::File,
    io::{BufRead, BufReader},
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

use eyre::{WrapErr, eyre};
use serde::Serialize;
use tracing::instrument;

use crate::{
    app_context::{AppHandle, default_download_dir},
    config::Config,
    downloader::download_manager::DownloadTaskSnapshot,
    errors::{CommandError, CommandResult},
    extensions::AppHandleExt,
    logger,
    types::{
        available_media_formats::AvailableMediaFormats,
        bangumi_follow_info::BangumiFollowInfo,
        bangumi_info::{BangumiInfo, EpInBangumi},
        create_download_task_params::CreateDownloadTaskParams,
        fav_folders::FavFolders,
        fav_info::FavInfo,
        get_available_media_formats_params::GetAvailableMediaFormatsParams,
        get_bangumi_follow_info_params::GetBangumiFollowInfoParams,
        get_bangumi_info_params::GetBangumiInfoParams,
        get_cheese_info_params::GetCheeseInfoParams,
        get_fav_info_params::GetFavInfoParams,
        get_history_info_params::GetHistoryInfoParams,
        get_normal_info_params::GetNormalInfoParams,
        get_user_video_info_params::GetUserVideoInfoParams,
        history_info::HistoryInfo,
        log_metadata::LogMetadata,
        normal_info::NormalInfo,
        plugin_info::PluginInfo,
        qrcode_data::QrcodeData,
        qrcode_status::QrcodeStatus,
        restart_download_task_params::RestartDownloadTaskParams,
        search_params::SearchParams,
        search_result::{
            BangumiSearchResult, CheeseSearchResult, FavSearchResult, NormalSearchResult,
            SearchResult, UserVideoSearchResult,
        },
        skip_segments::SkipSegments,
        user_info::UserInfo,
        user_video_info::UserVideoInfo,
        watch_later_info::WatchLaterInfo,
    },
};

#[derive(Debug, Clone, Serialize)]
pub struct ServerInfo {
    pub version: String,
    pub os: String,
    pub arch: String,
    pub data_dir: String,
    pub logs_dir: String,
    pub share_dirs: Vec<String>,
    pub default_download_dir: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerDirEntry {
    pub name: String,
    pub path: String,
    pub writable: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct ServerDirListing {
    pub current_path: String,
    pub parent_path: Option<String>,
    pub entries: Vec<ServerDirEntry>,
    pub shortcuts: Vec<ServerDirEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LogFileInfo {
    pub name: String,
    pub size: u64,
    pub modified_ts: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct EpisodeFileInfo {
    pub name: String,
    pub size: u64,
    pub modified_ts: u64,
    pub is_video: bool,
    pub is_audio: bool,
    pub is_image: bool,
}

#[instrument(level = "error", skip_all)]
pub fn get_config(app: AppHandle) -> Config {
    app.get_config().read().clone()
}

#[instrument(level = "error", skip_all)]
pub fn save_config(app: AppHandle, config: Config) -> CommandResult<()> {
    let bili_client = app.get_bili_client();
    let config_state = app.get_config();

    let enable_file_logger = config.enable_file_logger;
    let (proxy_changed, file_logger_changed) = {
        let current_config = config_state.read();
        (
            current_config.proxy_mode != config.proxy_mode
                || current_config.proxy_host != config.proxy_host
                || current_config.proxy_port != config.proxy_port,
            current_config.enable_file_logger != enable_file_logger,
        )
    };

    {
        let mut config_state = config_state.write();
        *config_state = config;
        config_state
            .save(app.data_dir())
            .map_err(|err| CommandError::from("保存配置失败", err))?;
        tracing::debug!("保存配置成功");
    }

    if proxy_changed {
        bili_client.reload_client();
    }

    if file_logger_changed {
        if enable_file_logger {
            logger::reload_file_logger()
                .map_err(|err| CommandError::from("重新加载文件日志失败", err))?;
        } else {
            logger::disable_file_logger()
                .map_err(|err| CommandError::from("禁用文件日志失败", err))?;
        }
    }

    Ok(())
}

#[instrument(level = "error", skip_all)]
pub async fn generate_qrcode(app: AppHandle) -> CommandResult<QrcodeData> {
    let bili_client = app.get_bili_client();
    let qrcode_data = bili_client
        .generate_qrcode()
        .await
        .map_err(|err| CommandError::from("生成二维码失败", err))?;
    Ok(qrcode_data)
}

#[instrument(level = "error", skip_all)]
pub async fn get_qrcode_status(app: AppHandle, qrcode_key: String) -> CommandResult<QrcodeStatus> {
    let bili_client = app.get_bili_client();
    let qrcode_status = bili_client
        .get_qrcode_status(&qrcode_key)
        .await
        .map_err(|err| CommandError::from("获取二维码状态", err))?;
    Ok(qrcode_status)
}

#[instrument(level = "error", skip_all)]
pub async fn get_user_info(app: AppHandle, sessdata: String) -> CommandResult<UserInfo> {
    let bili_client = app.get_bili_client();
    let user_info = bili_client
        .get_user_info(&sessdata)
        .await
        .map_err(|err| CommandError::from("获取用户信息失败", err))?;
    Ok(user_info)
}

#[instrument(level = "error", skip_all, fields(ep_id = params.get_ep_id(), season_id = params.get_season_id()))]
pub async fn get_bangumi_info(
    app: AppHandle,
    params: GetBangumiInfoParams,
) -> CommandResult<BangumiInfo> {
    let bili_client = app.get_bili_client();
    let bangumi_info = bili_client
        .get_bangumi_info(params)
        .await
        .map_err(|err| CommandError::from("获取番剧视频信息失败", err))?;
    Ok(bangumi_info)
}

#[instrument(level = "error", skip_all, fields(bvid = params.get_bvid(), aid = params.get_aid()))]
pub async fn get_normal_info(
    app: AppHandle,
    params: GetNormalInfoParams,
) -> CommandResult<NormalInfo> {
    let bili_client = app.get_bili_client();
    let normal_info = bili_client
        .get_normal_info(params)
        .await
        .map_err(|err| CommandError::from("获取普通视频信息失败", err))?;
    Ok(normal_info)
}

#[instrument(level = "error", skip_all)]
pub async fn get_user_video_info(
    app: AppHandle,
    params: GetUserVideoInfoParams,
) -> CommandResult<UserVideoInfo> {
    let bili_client = app.get_bili_client();
    let user_video_info = bili_client
        .get_user_video_info(params)
        .await
        .map_err(|err| CommandError::from("获取用户视频信息失败", err))?;
    Ok(user_video_info)
}

#[instrument(level = "error", skip_all)]
pub async fn get_fav_folders(app: AppHandle, uid: i64) -> CommandResult<FavFolders> {
    let bili_client = app.get_bili_client();
    let fav_folders = bili_client
        .get_fav_folders(uid)
        .await
        .map_err(|err| CommandError::from("获取收藏夹列表失败", err))?;
    Ok(fav_folders)
}

#[instrument(level = "error", skip_all)]
pub async fn get_fav_info(app: AppHandle, params: GetFavInfoParams) -> CommandResult<FavInfo> {
    let bili_client = app.get_bili_client();
    let fav_info = bili_client
        .get_fav_info(params)
        .await
        .map_err(|err| CommandError::from("获取收藏夹内容失败", err))?;
    Ok(fav_info)
}

#[instrument(level = "error", skip_all)]
pub async fn get_watch_later_info(app: AppHandle, page: i32) -> CommandResult<WatchLaterInfo> {
    let bili_client = app.get_bili_client();
    let watch_later_info = bili_client
        .get_watch_later_info(page)
        .await
        .map_err(|err| CommandError::from("获取稍后观看内容失败", err))?;
    Ok(watch_later_info)
}

#[instrument(level = "error", skip_all)]
pub async fn get_bangumi_follow_info(
    app: AppHandle,
    params: GetBangumiFollowInfoParams,
) -> CommandResult<BangumiFollowInfo> {
    let bili_client = app.get_bili_client();
    let bangumi_follow_info = bili_client
        .get_bangumi_follow_info(params)
        .await
        .map_err(|err| CommandError::from("获取追番信息失败", err))?;
    Ok(bangumi_follow_info)
}

#[instrument(level = "error", skip_all)]
pub async fn get_history_info(
    app: AppHandle,
    params: GetHistoryInfoParams,
) -> CommandResult<HistoryInfo> {
    let bili_client = app.get_bili_client();
    let history_info = bili_client
        .get_history_info(params)
        .await
        .map_err(|err| CommandError::from("获取历史记录失败", err))?;
    Ok(history_info)
}

#[instrument(level = "error", skip_all)]
pub fn create_download_tasks(app: AppHandle, params: CreateDownloadTaskParams) {
    let download_manager = app.get_download_manager();
    download_manager.create_download_tasks(&params);
}

#[instrument(level = "error", skip_all)]
pub fn pause_download_tasks(app: AppHandle, task_ids: Vec<String>) {
    let download_manager = app.get_download_manager();
    download_manager.pause_download_tasks(&task_ids);
}

#[instrument(level = "error", skip_all)]
pub fn resume_download_tasks(app: AppHandle, task_ids: Vec<String>) {
    let download_manager = app.get_download_manager();
    download_manager.resume_download_tasks(&task_ids);
}

#[instrument(level = "error", skip_all)]
pub fn delete_download_tasks(app: AppHandle, task_ids: Vec<String>) {
    let download_manager = app.get_download_manager();
    download_manager.delete_download_tasks(&task_ids);
}

#[instrument(level = "error", skip_all)]
pub fn restart_download_tasks(app: AppHandle, task_ids: Vec<String>) {
    let download_manager = app.get_download_manager();
    download_manager.restart_download_tasks(&task_ids);
}

#[instrument(level = "error", skip_all, fields(task_id = params.task_id))]
pub fn restart_download_task(app: AppHandle, params: RestartDownloadTaskParams) {
    let download_manager = app.get_download_manager();
    download_manager.restart_download_task(&params);
}

#[instrument(level = "error", skip_all)]
pub fn restore_download_tasks(app: AppHandle) -> CommandResult<()> {
    let download_manager = app.get_download_manager();
    download_manager
        .restore_download_tasks()
        .map_err(|err| CommandError::from("恢复下载任务失败", err))?;
    tracing::debug!("恢复下载任务成功");
    Ok(())
}

pub fn get_download_tasks(app: AppHandle) -> Vec<DownloadTaskSnapshot> {
    app.get_download_manager().get_task_snapshots()
}

#[instrument(level = "error", skip_all)]
pub async fn search(app: AppHandle, params: SearchParams) -> CommandResult<SearchResult> {
    use SearchParams::{Bangumi, Cheese, Fav, Normal, UserVideo};
    let bili_client = app.get_bili_client();
    let search_result = match params {
        Normal(params) => {
            let info = bili_client
                .get_normal_info(params)
                .await
                .map_err(|err| CommandError::from("获取普通视频信息失败", err))?;
            SearchResult::Normal(NormalSearchResult(info))
        }
        Bangumi(GetBangumiInfoParams::EpId(ep_id)) => {
            let info = bili_client
                .get_bangumi_info(GetBangumiInfoParams::EpId(ep_id))
                .await
                .map_err(|err| CommandError::from("获取番剧视频信息失败", err))?;
            let episodes: Vec<&EpInBangumi> = info
                .episodes
                .iter()
                .chain(
                    info.section
                        .iter()
                        .flat_map(|sections| sections.iter())
                        .flat_map(|section| section.episodes.iter()),
                )
                .collect();
            let ep = episodes.iter().find(|ep| ep.id == ep_id).copied().cloned();
            SearchResult::Bangumi(BangumiSearchResult { ep, info })
        }
        Bangumi(GetBangumiInfoParams::SeasonId(season_id)) => {
            let info = bili_client
                .get_bangumi_info(GetBangumiInfoParams::SeasonId(season_id))
                .await
                .map_err(|err| CommandError::from("获取番剧视频信息失败", err))?;
            SearchResult::Bangumi(BangumiSearchResult { ep: None, info })
        }
        Cheese(GetCheeseInfoParams::EpId(ep_id)) => {
            let info = bili_client
                .get_cheese_info(GetCheeseInfoParams::EpId(ep_id))
                .await
                .map_err(|err| CommandError::from("获取课程视频信息失败", err))?;
            let ep = info.episodes.iter().find(|ep| ep.id == ep_id).cloned();
            SearchResult::Cheese(CheeseSearchResult { ep, info })
        }
        Cheese(GetCheeseInfoParams::SeasonId(season_id)) => {
            let info = bili_client
                .get_cheese_info(GetCheeseInfoParams::SeasonId(season_id))
                .await
                .map_err(|err| CommandError::from("获取课程视频信息失败", err))?;
            SearchResult::Cheese(CheeseSearchResult { ep: None, info })
        }
        UserVideo(params) => {
            let info = bili_client
                .get_user_video_info(params)
                .await
                .map_err(|err| CommandError::from("获取用户视频信息失败", err))?;
            SearchResult::UserVideo(UserVideoSearchResult(info))
        }
        Fav(params) => {
            let info = bili_client
                .get_fav_info(params)
                .await
                .map_err(|err| CommandError::from("获取收藏夹内容失败", err))?;
            SearchResult::Fav(FavSearchResult(info))
        }
    };
    Ok(search_result)
}

#[instrument(level = "error", skip_all)]
pub fn get_logs_dir_size(app: AppHandle) -> CommandResult<u64> {
    let logs_dir = logger::logs_dir(&app)
        .wrap_err("获取日志目录失败")
        .map_err(|err| CommandError::from("获取日志目录大小失败", err))?;
    if !logs_dir.exists() {
        return Ok(0);
    }
    let logs_dir_size = std::fs::read_dir(&logs_dir)
        .wrap_err(format!("读取日志目录`{}`失败", logs_dir.display()))
        .map_err(|err| CommandError::from("获取日志目录大小失败", err))?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok())
        .map(|metadata| metadata.len())
        .sum::<u64>();
    tracing::debug!("获取日志目录大小成功");
    Ok(logs_dir_size)
}

#[instrument(level = "error", skip_all, fields(bvid = bvid, cid = cid))]
pub async fn get_skip_segments(
    app: AppHandle,
    bvid: String,
    cid: Option<i64>,
) -> CommandResult<SkipSegments> {
    let bili_client = app.get_bili_client();
    let skip_segments = bili_client
        .get_skip_segments(&bvid, cid)
        .await
        .map_err(|err| CommandError::from("获取跳过片段失败", err))?;
    Ok(skip_segments)
}

#[instrument(level = "error", skip_all)]
pub async fn get_available_media_formats(
    app: AppHandle,
    params: GetAvailableMediaFormatsParams,
) -> CommandResult<AvailableMediaFormats> {
    let bili_client = app.get_bili_client();
    let result = match params {
        GetAvailableMediaFormatsParams::Normal(params) => {
            let media_url = bili_client
                .get_normal_url(&params.bvid, params.cid)
                .await
                .map_err(|err| CommandError::from("获取普通视频可用格式失败", err))?;

            media_url.to_get_available_media_formats_result()
        }
        GetAvailableMediaFormatsParams::Bangumi(params) => {
            let media_url = bili_client
                .get_bangumi_url(params.cid)
                .await
                .map_err(|err| CommandError::from("获取番剧视频可用格式失败", err))?;

            media_url.to_get_available_media_formats_result()
        }
        GetAvailableMediaFormatsParams::Cheese(params) => {
            let media_url = bili_client
                .get_cheese_url(params.ep_id)
                .await
                .map_err(|err| CommandError::from("获取课程视频可用格式失败", err))?;

            media_url.to_get_available_media_formats_result()
        }
    };

    Ok(result)
}

pub fn resolve_log_file_path(app: &AppHandle, name_or_path: &str) -> eyre::Result<PathBuf> {
    let logs_dir = logger::logs_dir(app)?;
    let raw_path = Path::new(name_or_path);
    let file_name = raw_path
        .file_name()
        .ok_or_else(|| eyre!("无效的日志文件名: {name_or_path}"))?;
    // 防止路径穿越，仅允许读取 logs_dir 下的文件
    if name_or_path.contains("..") {
        return Err(eyre!("非法日志文件路径: {name_or_path}"));
    }
    Ok(logs_dir.join(file_name))
}

#[instrument(level = "error", skip_all, fields(path = path))]
pub fn open_log_file(app: AppHandle, path: &str) -> CommandResult<Vec<LogMetadata>> {
    let log_path = resolve_log_file_path(&app, path)
        .map_err(|err| CommandError::from("打开日志文件失败", err))?;

    let log_file =
        File::open(&log_path).map_err(|err| CommandError::from("打开日志文件失败", err))?;

    let reader = BufReader::new(log_file);

    let mut logs = Vec::new();
    let mut line_num = 0;

    for line_result in reader.lines() {
        line_num += 1;

        let line = line_result
            .wrap_err(format!("读取日志文件的第`{line_num}`行失败"))
            .map_err(|err| CommandError::from("打开日志文件失败", err))?;

        if line.trim().is_empty() {
            continue;
        }

        let log: LogMetadata = serde_json::from_str(&line)
            .wrap_err(format!("将日志文件的第`{line_num}`行解析为LogMetadata失败"))
            .map_err(|err| CommandError::from("打开日志文件失败", err))?;

        logs.push(log);
    }

    Ok(logs)
}

pub fn list_log_files(app: AppHandle) -> CommandResult<Vec<LogFileInfo>> {
    let logs_dir = logger::logs_dir(&app)
        .map_err(|err| CommandError::from("获取日志目录失败", err))?;
    if !logs_dir.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let entries = std::fs::read_dir(&logs_dir)
        .map_err(|err| CommandError::from("读取日志目录失败", err))?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified_ts = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let name = entry.file_name().to_string_lossy().to_string();
        files.push(LogFileInfo {
            name,
            size: meta.len(),
            modified_ts,
        });
    }
    files.sort_by(|a, b| b.modified_ts.cmp(&a.modified_ts).then_with(|| b.name.cmp(&a.name)));
    Ok(files)
}

pub fn get_recent_logs(app: AppHandle) -> Vec<String> {
    app.get_recent_logs()
}

pub fn get_plugin_infos(app: AppHandle) -> Vec<PluginInfo> {
    app.get_plugin_manager().get_plugin_infos()
}

#[instrument(level = "error", skip_all, fields(plugin_path = plugin_path))]
pub fn add_plugin(app: AppHandle, plugin_path: String) -> CommandResult<()> {
    let plugin_manager = app.get_plugin_manager();

    plugin_manager
        .add_plugin(&plugin_path)
        .map_err(|err| CommandError::from("加载插件失败", err))?;

    Ok(())
}

#[instrument(level = "error", skip_all, fields(plugin_path = plugin_path))]
pub fn uninstall_plugin(app: AppHandle, plugin_path: String) -> CommandResult<()> {
    let plugin_manager = app.get_plugin_manager();

    plugin_manager
        .uninstall_plugin(&plugin_path)
        .map_err(|err| CommandError::from("卸载插件失败", err))?;

    Ok(())
}

#[instrument(level = "error", skip_all, fields(plugin_path = plugin_path, enabled = enabled))]
pub fn set_plugin_enabled(app: AppHandle, plugin_path: String, enabled: bool) -> CommandResult<()> {
    let plugin_manager = app.get_plugin_manager();

    plugin_manager
        .set_plugin_enabled(&plugin_path, enabled)
        .map_err(|err| CommandError::from("设置插件启用状态失败", err))?;

    Ok(())
}

#[instrument(level = "error", skip_all, fields(plugin_path = plugin_path, priority = priority))]
pub fn set_plugin_priority(
    app: AppHandle,
    plugin_path: String,
    priority: i32,
) -> CommandResult<()> {
    let plugin_manager = app.get_plugin_manager();

    plugin_manager
        .set_plugin_priority(&plugin_path, priority)
        .map_err(|err| CommandError::from("设置插件优先级失败", err))?;

    Ok(())
}

pub fn get_server_info(app: AppHandle) -> ServerInfo {
    let logs_dir = logger::logs_dir(&app).unwrap_or_else(|_| app.data_dir().join("日志"));
    let default_dl = default_download_dir(app.data_dir(), &app.share_dirs);
    ServerInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        os: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        data_dir: app.data_dir().to_string_lossy().to_string(),
        logs_dir: logs_dir.to_string_lossy().to_string(),
        share_dirs: app
            .share_dirs
            .iter()
            .map(|p| p.to_string_lossy().to_string())
            .collect(),
        default_download_dir: default_dl.to_string_lossy().to_string(),
    }
}

fn build_shortcuts(app: &AppHandle) -> Vec<ServerDirEntry> {
    let mut shortcuts = Vec::new();
    for (idx, share) in app.share_dirs.iter().enumerate() {
        let name = share
            .file_name()
            .map(|n| format!("飞牛共享目录: {}", n.to_string_lossy()))
            .unwrap_or_else(|| format!("飞牛共享目录 {}", idx + 1));
        shortcuts.push(ServerDirEntry {
            name,
            path: share.to_string_lossy().to_string(),
            writable: true,
        });
    }
    let dl_dir = app.get_config().read().download_dir.clone();
    shortcuts.push(ServerDirEntry {
        name: "当前下载目录".to_string(),
        path: dl_dir.to_string_lossy().to_string(),
        writable: !dl_dir.exists() || is_dir_writable(&dl_dir),
    });
    shortcuts.push(ServerDirEntry {
        name: "应用数据目录".to_string(),
        path: app.data_dir().to_string_lossy().to_string(),
        writable: is_dir_writable(app.data_dir()),
    });
    #[cfg(unix)]
    {
        for candidate in ["/vol1", "/vol2", "/"] {
            let p = Path::new(candidate);
            if p.exists() {
                shortcuts.push(ServerDirEntry {
                    name: candidate.to_string(),
                    path: candidate.to_string(),
                    writable: is_dir_writable(p),
                });
            }
        }
    }
    #[cfg(windows)]
    {
        for drive in ['C', 'D', 'E', 'F', 'G'] {
            let s = format!("{drive}:\\");
            let p = Path::new(&s);
            if p.exists() {
                let writable = is_dir_writable(p);
                shortcuts.push(ServerDirEntry {
                    name: s.clone(),
                    path: s,
                    writable,
                });
            }
        }
    }
    shortcuts
}

fn is_dir_writable(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| !m.permissions().readonly())
}

pub fn list_server_dirs(app: AppHandle, path: Option<String>) -> CommandResult<ServerDirListing> {
    let shortcuts = build_shortcuts(&app);
    let target = match path.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(p) => PathBuf::from(p),
        None => app
            .share_dirs
            .first()
            .cloned()
            .unwrap_or_else(|| app.get_config().read().download_dir.clone()),
    };

    let target = if target.exists() && target.is_dir() {
        target
    } else if let Some(parent) = target.parent().filter(|p| p.exists() && p.is_dir()) {
        parent.to_path_buf()
    } else {
        app.data_dir().to_path_buf()
    };

    let current_path = target.to_string_lossy().to_string();
    let parent_path = target.parent().map(|p| p.to_string_lossy().to_string());

    let mut entries = Vec::new();
    let read_dir = std::fs::read_dir(&target)
        .wrap_err(format!("读取目录`{}`失败", target.display()))
        .map_err(|err| CommandError::from("浏览服务端目录失败", err))?;

    for entry in read_dir.flatten() {
        let entry_path = entry.path();
        if !entry_path.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        entries.push(ServerDirEntry {
            name,
            path: entry_path.to_string_lossy().to_string(),
            writable: is_dir_writable(&entry_path),
        });
    }

    entries.sort_by_key(|a| a.name.to_lowercase());

    Ok(ServerDirListing {
        current_path,
        parent_path,
        entries,
        shortcuts,
    })
}

pub fn create_server_dir(
    _app: AppHandle,
    parent: String,
    name: String,
) -> CommandResult<String> {
    let trimmed = name.trim();
    if trimmed.is_empty()
        || trimmed.contains('/')
        || trimmed.contains('\\')
        || trimmed == "."
        || trimmed == ".."
    {
        return Err(CommandError::from(
            "创建目录失败",
            eyre!("目录名不合法: {name}"),
        ));
    }
    let parent_path = PathBuf::from(&parent);
    if !parent_path.exists() || !parent_path.is_dir() {
        return Err(CommandError::from(
            "创建目录失败",
            eyre!("父目录不存在: {parent}"),
        ));
    }
    let new_dir = parent_path.join(trimmed);
    std::fs::create_dir_all(&new_dir)
        .wrap_err(format!("创建目录`{}`失败", new_dir.display()))
        .map_err(|err| CommandError::from("创建目录失败", err))?;

    Ok(new_dir.to_string_lossy().to_string())
}

pub fn is_allowed_episode_dir(app: &AppHandle, dir: &Path) -> bool {
    let Ok(canon_dir) = std::fs::canonicalize(dir) else {
        return false;
    };
    let download_dir = app.get_config().read().download_dir.clone();
    if let Ok(canon_dl) = std::fs::canonicalize(&download_dir)
        && canon_dir.starts_with(&canon_dl)
    {
        return true;
    }
    let tasks = app.get_download_manager().download_tasks.read();
    tasks.values().any(|task| {
        let ep_dir = task.progress.read().episode_dir.clone();
        std::fs::canonicalize(&ep_dir).is_ok_and(|c| c == canon_dir)
    })
}

pub fn list_episode_files(
    app: AppHandle,
    episode_dir: String,
) -> CommandResult<Vec<EpisodeFileInfo>> {
    let dir = PathBuf::from(&episode_dir);
    if !dir.exists() || !dir.is_dir() {
        return Ok(Vec::new());
    }
    if !is_allowed_episode_dir(&app, &dir) {
        return Err(CommandError::from(
            "列出文件失败",
            eyre!("目录不在允许的下载范围内"),
        ));
    }

    let mut files = Vec::new();
    let entries = std::fs::read_dir(&dir)
        .map_err(|err| CommandError::from("读取剧集目录失败", err))?;

    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let modified_ts = meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map_or(0, |d| d.as_secs());
        let name = entry.file_name().to_string_lossy().to_string();
        let ext = path
            .extension()
            .and_then(|s| s.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();

        files.push(EpisodeFileInfo {
            name,
            size: meta.len(),
            modified_ts,
            is_video: matches!(ext.as_str(), "mp4" | "mkv" | "webm"),
            is_audio: matches!(ext.as_str(), "m4a" | "mp3" | "flac" | "aac"),
            is_image: matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp"),
        });
    }

    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

pub fn resolve_episode_file_path(
    app: &AppHandle,
    episode_dir: &str,
    file_name: &str,
) -> eyre::Result<PathBuf> {
    let dir = PathBuf::from(episode_dir);
    if !is_allowed_episode_dir(app, &dir) {
        return Err(eyre!("目录不在允许的下载范围内"));
    }
    let rel = Path::new(file_name);
    if rel.components().count() != 1 || !matches!(rel.components().next(), Some(Component::Normal(_)))
    {
        return Err(eyre!("非法文件名: {file_name}"));
    }
    let full = dir.join(rel);
    if !full.is_file() {
        return Err(eyre!("文件不存在: {}", full.display()));
    }
    Ok(full)
}

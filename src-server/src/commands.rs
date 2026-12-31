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
    fav_watcher::{self, FavWatchCheckResult, FavWatchStatus},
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
    watch_later_watcher::{self, WatchLaterWatchCheckResult, WatchLaterWatchStatus},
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

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedBreadcrumb {
    pub name: String,
    pub rel_path: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedDirEntry {
    pub name: String,
    pub rel_path: String,
    pub modified_ts: u64,
    pub cover_rel_path: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedFileEntry {
    pub name: String,
    pub rel_path: String,
    pub size: u64,
    pub modified_ts: u64,
    pub is_video: bool,
    pub is_audio: bool,
    pub is_image: bool,
    pub is_subtitle: bool,
    pub is_text: bool,
    pub duration_sec: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub bitrate_kbps: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedDirListing {
    pub root_dir: String,
    pub current_rel_path: String,
    pub breadcrumbs: Vec<DownloadedBreadcrumb>,
    pub dirs: Vec<DownloadedDirEntry>,
    pub files: Vec<DownloadedFileEntry>,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadedVideoItem {
    pub name: String,
    pub title: String,
    pub rel_path: String,
    pub dir_rel_path: String,
    pub size: u64,
    pub modified_ts: u64,
    pub cover_rel_path: Option<String>,
    pub is_video: bool,
    pub is_audio: bool,
    pub duration_sec: Option<u64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub bitrate_kbps: Option<u32>,
    pub sibling_files: Vec<DownloadedFileEntry>,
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
    let fav_watch_enabled = config.auto_download_fav_enabled;
    let wl_watch_enabled = config.auto_download_watch_later_enabled;
    let telemetry_enabled = config.telemetry_enabled;
    let (
        proxy_changed,
        file_logger_changed,
        fav_watch_turned_on,
        fav_watch_changed,
        wl_watch_turned_on,
        wl_watch_changed,
        telemetry_changed,
    ) = {
        let current_config = config_state.read();
        (
            current_config.proxy_mode != config.proxy_mode
                || current_config.proxy_host != config.proxy_host
                || current_config.proxy_port != config.proxy_port,
            current_config.enable_file_logger != enable_file_logger,
            !current_config.auto_download_fav_enabled && fav_watch_enabled,
            current_config.auto_download_fav_enabled != fav_watch_enabled
                || current_config.auto_download_fav_interval_sec
                    != config.auto_download_fav_interval_sec
                || current_config.auto_download_fav_folder_ids
                    != config.auto_download_fav_folder_ids
                || current_config.sessdata != config.sessdata,
            !current_config.auto_download_watch_later_enabled && wl_watch_enabled,
            current_config.auto_download_watch_later_enabled != wl_watch_enabled
                || current_config.auto_download_watch_later_interval_sec
                    != config.auto_download_watch_later_interval_sec
                || current_config.sessdata != config.sessdata,
            current_config.telemetry_enabled != telemetry_enabled,
        )
    };

    let mut config = config;
    if config.telemetry_instance_id.trim().is_empty() {
        let existing_id = config_state.read().telemetry_instance_id.clone();
        config.telemetry_instance_id = if existing_id.trim().is_empty() {
            uuid::Uuid::new_v4().to_string()
        } else {
            existing_id
        };
    }

    config
        .save(app.data_dir())
        .map_err(|err| CommandError::from("保存配置失败", err))?;

    {
        let mut config_state = config_state.write();
        *config_state = config;
    }
    tracing::debug!("保存配置成功");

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

    if fav_watch_turned_on {
        fav_watcher::reset_baselines(&app);
    }
    if fav_watch_changed {
        app.fav_watch_status.lock().enabled = fav_watch_enabled;
        app.fav_watch_notify.notify_one();
    }

    if wl_watch_turned_on {
        watch_later_watcher::reset_baseline(&app);
    }
    if wl_watch_changed {
        app.watch_later_status.lock().enabled = wl_watch_enabled;
        app.watch_later_notify.notify_one();
    }

    if telemetry_changed {
        crate::telemetry::set_enabled(telemetry_enabled);
        if !telemetry_enabled {
            crate::telemetry::clear_pending_errors();
        }
        crate::telemetry::notify_config_changed();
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
    let logs_dir =
        logger::logs_dir(&app).map_err(|err| CommandError::from("获取日志目录失败", err))?;
    if !logs_dir.exists() {
        return Ok(Vec::new());
    }
    let mut files = Vec::new();
    let entries =
        std::fs::read_dir(&logs_dir).map_err(|err| CommandError::from("读取日志目录失败", err))?;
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
    files.sort_by(|a, b| {
        b.modified_ts
            .cmp(&a.modified_ts)
            .then_with(|| b.name.cmp(&a.name))
    });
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

pub fn create_server_dir(_app: AppHandle, parent: String, name: String) -> CommandResult<String> {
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
    let entries =
        std::fs::read_dir(&dir).map_err(|err| CommandError::from("读取剧集目录失败", err))?;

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
    if rel.components().count() != 1
        || !matches!(rel.components().next(), Some(Component::Normal(_)))
    {
        return Err(eyre!("非法文件名: {file_name}"));
    }
    let full = dir.join(rel);
    if !full.is_file() {
        return Err(eyre!("文件不存在: {}", full.display()));
    }
    Ok(full)
}

fn sanitize_rel_path(rel_path: Option<&str>) -> eyre::Result<Vec<String>> {
    let mut parts = Vec::new();
    let Some(raw) = rel_path.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(parts);
    };
    for seg in raw.split(['/', '\\']) {
        let trimmed = seg.trim();
        if trimmed.is_empty() || trimmed == "." {
            continue;
        }
        if trimmed == ".." {
            return Err(eyre!("非法相对路径: {raw}"));
        }
        parts.push(trimmed.to_string());
    }
    Ok(parts)
}

fn join_rel_parts(parts: &[String]) -> String {
    parts.join("/")
}

fn file_modified_ts(meta: &std::fs::Metadata) -> u64 {
    meta.modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn classify_path_ext(path: &Path) -> (bool, bool, bool, bool, bool) {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
        .unwrap_or_default();
    let is_video = matches!(ext.as_str(), "mp4" | "mkv" | "webm" | "mov" | "flv");
    let is_audio = matches!(ext.as_str(), "m4a" | "mp3" | "flac" | "aac" | "ogg" | "wav");
    let is_image = matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp");
    let is_subtitle = matches!(ext.as_str(), "srt" | "ass" | "vtt");
    let is_text = matches!(
        ext.as_str(),
        "nfo" | "json" | "xml" | "txt" | "srt" | "ass" | "vtt" | "log"
    );
    (is_video, is_audio, is_image, is_subtitle, is_text)
}

fn build_downloaded_file_entry(
    path: &Path,
    name: String,
    rel_path: String,
    meta: &std::fs::Metadata,
) -> DownloadedFileEntry {
    let (is_video, is_audio, is_image, is_subtitle, is_text) = classify_path_ext(path);
    let specs = if is_video || is_audio {
        crate::media_probe::probe_media_specs(path, meta.len())
    } else {
        crate::media_probe::MediaSpecs::default()
    };

    DownloadedFileEntry {
        name,
        rel_path,
        size: meta.len(),
        modified_ts: file_modified_ts(meta),
        is_video,
        is_audio,
        is_image,
        is_subtitle,
        is_text,
        duration_sec: specs.duration_sec,
        width: specs.width,
        height: specs.height,
        video_codec: specs.video_codec,
        audio_codec: specs.audio_codec,
        fps: specs.fps,
        bitrate_kbps: specs.bitrate_kbps,
    }
}

fn file_stem_lower(name: &str) -> Option<String> {
    Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .map(str::to_lowercase)
}

fn is_cover_keyword_name(name: &str) -> bool {
    let lower = name.to_lowercase();
    lower.contains("poster") || lower.contains("cover") || lower.contains("fanart")
}

/// 优先选用与视频/音频同名的图片作为封面，找不到同名图片时再回退到 poster/cover/fanart 或目录内首张图片
fn pick_cover_rel_path(
    image_candidates: &[(String, String)],
    preferred_stems: &[String],
) -> Option<String> {
    for stem in preferred_stems {
        if let Some((_, rel)) = image_candidates
            .iter()
            .find(|(img_name, _)| file_stem_lower(img_name).as_deref() == Some(stem.as_str()))
        {
            return Some(rel.clone());
        }
    }
    image_candidates
        .iter()
        .find(|(img_name, _)| is_cover_keyword_name(img_name))
        .or_else(|| image_candidates.first())
        .map(|(_, rel)| rel.clone())
}

fn find_cover_in_dir(dir: &Path, dir_rel_parts: &[String]) -> Option<String> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut media_stems: Vec<String> = Vec::new();
    let mut image_candidates: Vec<(String, String)> = Vec::new();
    for entry in entries.flatten() {
        let p = entry.path();
        if !p.is_file() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().to_string();
        let (is_video, is_audio, is_image, _, _) = classify_path_ext(&p);
        if is_video || is_audio {
            if let Some(stem) = file_stem_lower(&name) {
                media_stems.push(stem);
            }
        } else if is_image {
            let mut rel_parts = dir_rel_parts.to_vec();
            rel_parts.push(name.clone());
            image_candidates.push((name, join_rel_parts(&rel_parts)));
        }
    }
    media_stems.sort();
    image_candidates.sort_by_key(|a| a.0.to_lowercase());
    pick_cover_rel_path(&image_candidates, &media_stems)
}

pub fn browse_downloaded_dir(
    app: AppHandle,
    rel_path: Option<String>,
) -> CommandResult<DownloadedDirListing> {
    let download_dir = app.get_config().read().download_dir.clone();
    let root_dir = download_dir.to_string_lossy().to_string();
    let parts = sanitize_rel_path(rel_path.as_deref())
        .map_err(|err| CommandError::from("浏览已下载目录失败", err))?;

    let mut target = download_dir.clone();
    for part in &parts {
        target.push(part);
    }

    let mut breadcrumbs = vec![DownloadedBreadcrumb {
        name: "下载根目录".to_string(),
        rel_path: String::new(),
    }];
    let mut acc = Vec::new();
    for part in &parts {
        acc.push(part.clone());
        breadcrumbs.push(DownloadedBreadcrumb {
            name: part.clone(),
            rel_path: join_rel_parts(&acc),
        });
    }

    let current_rel_path = join_rel_parts(&parts);
    if !target.exists() || !target.is_dir() {
        return Ok(DownloadedDirListing {
            root_dir,
            current_rel_path,
            breadcrumbs,
            dirs: Vec::new(),
            files: Vec::new(),
        });
    }

    if let (Ok(canon_root), Ok(canon_target)) = (
        std::fs::canonicalize(&download_dir),
        std::fs::canonicalize(&target),
    ) && !canon_target.starts_with(&canon_root)
    {
        return Err(CommandError::from(
            "浏览已下载目录失败",
            eyre!("目录超出下载根目录范围"),
        ));
    }

    let read_dir = std::fs::read_dir(&target)
        .wrap_err(format!("读取目录`{}`失败", target.display()))
        .map_err(|err| CommandError::from("浏览已下载目录失败", err))?;

    let mut dirs = Vec::new();
    let mut files = Vec::new();

    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        let mut entry_parts = parts.clone();
        entry_parts.push(name.clone());
        let entry_rel = join_rel_parts(&entry_parts);

        if path.is_dir() {
            let cover_rel_path = find_cover_in_dir(&path, &entry_parts);
            dirs.push(DownloadedDirEntry {
                name,
                rel_path: entry_rel,
                modified_ts: file_modified_ts(&meta),
                cover_rel_path,
            });
        } else if path.is_file() {
            files.push(build_downloaded_file_entry(&path, name, entry_rel, &meta));
        }
    }

    dirs.sort_by(|a, b| {
        b.modified_ts
            .cmp(&a.modified_ts)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    files.sort_by_key(|f| f.name.to_lowercase());

    Ok(DownloadedDirListing {
        root_dir,
        current_rel_path,
        breadcrumbs,
        dirs,
        files,
    })
}

fn collect_downloaded_videos(
    dir: &Path,
    rel_parts: &[String],
    depth: usize,
    keyword_lower: Option<&str>,
    out: &mut Vec<DownloadedVideoItem>,
) {
    const MAX_DEPTH: usize = 6;
    const MAX_ITEMS: usize = 1000;
    if depth > MAX_DEPTH || out.len() >= MAX_ITEMS {
        return;
    }

    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return;
    };

    let mut subdirs = Vec::new();
    let mut files = Vec::new();

    for entry in read_dir.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        if name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = entry.metadata() else {
            continue;
        };
        if path.is_dir() {
            subdirs.push((name, path));
        } else if path.is_file() {
            let mut file_parts = rel_parts.to_vec();
            file_parts.push(name.clone());
            let rel = join_rel_parts(&file_parts);
            files.push(build_downloaded_file_entry(&path, name, rel, &meta));
        }
    }

    if !files.is_empty() {
        files.sort_by_key(|f| f.name.to_lowercase());
        let image_candidates: Vec<(String, String)> = files
            .iter()
            .filter(|f| f.is_image)
            .map(|f| (f.name.clone(), f.rel_path.clone()))
            .collect();

        let dir_rel_path = join_rel_parts(rel_parts);
        let folder_title = rel_parts
            .last()
            .cloned()
            .unwrap_or_else(|| "下载根目录".to_string());

        for f in &files {
            if out.len() >= MAX_ITEMS {
                break;
            }
            if !(f.is_video || f.is_audio) {
                continue;
            }
            if let Some(kw) = keyword_lower {
                let matched = f.name.to_lowercase().contains(kw)
                    || f.rel_path.to_lowercase().contains(kw)
                    || folder_title.to_lowercase().contains(kw);
                if !matched {
                    continue;
                }
            }
            let preferred_stems: Vec<String> = file_stem_lower(&f.name).into_iter().collect();
            let cover_rel_path = pick_cover_rel_path(&image_candidates, &preferred_stems);
            out.push(DownloadedVideoItem {
                name: f.name.clone(),
                title: folder_title.clone(),
                rel_path: f.rel_path.clone(),
                dir_rel_path: dir_rel_path.clone(),
                size: f.size,
                modified_ts: f.modified_ts,
                cover_rel_path,
                is_video: f.is_video,
                is_audio: f.is_audio,
                duration_sec: f.duration_sec,
                width: f.width,
                height: f.height,
                video_codec: f.video_codec.clone(),
                audio_codec: f.audio_codec.clone(),
                fps: f.fps,
                bitrate_kbps: f.bitrate_kbps,
                sibling_files: files.clone(),
            });
        }
    }

    for (name, path) in subdirs {
        if out.len() >= MAX_ITEMS {
            break;
        }
        let mut next_parts = rel_parts.to_vec();
        next_parts.push(name);
        collect_downloaded_videos(&path, &next_parts, depth + 1, keyword_lower, out);
    }
}

pub fn list_downloaded_videos(
    app: AppHandle,
    keyword: Option<String>,
) -> CommandResult<Vec<DownloadedVideoItem>> {
    let download_dir = app.get_config().read().download_dir.clone();
    if !download_dir.exists() || !download_dir.is_dir() {
        return Ok(Vec::new());
    }

    let kw = keyword
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_lowercase);

    let mut items = Vec::new();
    collect_downloaded_videos(&download_dir, &[], 0, kw.as_deref(), &mut items);
    items.sort_by(|a, b| {
        b.modified_ts
            .cmp(&a.modified_ts)
            .then_with(|| a.rel_path.to_lowercase().cmp(&b.rel_path.to_lowercase()))
    });
    Ok(items)
}

pub fn resolve_downloaded_file_path(app: &AppHandle, rel_path: &str) -> eyre::Result<PathBuf> {
    let download_dir = app.get_config().read().download_dir.clone();
    let parts = sanitize_rel_path(Some(rel_path))?;
    if parts.is_empty() {
        return Err(eyre!("未指定文件路径"));
    }
    let mut target = download_dir.clone();
    for part in parts {
        target.push(part);
    }
    if !target.is_file() {
        return Err(eyre!("文件不存在: {}", target.display()));
    }
    let canon_root = std::fs::canonicalize(&download_dir)?;
    let canon_target = std::fs::canonicalize(&target)?;
    if !canon_target.starts_with(&canon_root) {
        return Err(eyre!("文件超出下载根目录范围"));
    }
    Ok(canon_target)
}

#[instrument(level = "error", skip_all, fields(rel_path = rel_path))]
pub fn delete_downloaded_item(app: AppHandle, rel_path: String) -> CommandResult<()> {
    let download_dir = app.get_config().read().download_dir.clone();
    let parts = sanitize_rel_path(Some(&rel_path))
        .map_err(|err| CommandError::from("删除已下载内容失败", err))?;
    if parts.is_empty() {
        return Err(CommandError::from(
            "删除已下载内容失败",
            eyre!("不能删除下载根目录本身"),
        ));
    }

    let mut target = download_dir.clone();
    for part in parts {
        target.push(part);
    }
    if !target.exists() {
        return Ok(());
    }

    let canon_root = std::fs::canonicalize(&download_dir)
        .map_err(|err| CommandError::from("删除已下载内容失败", err))?;
    let canon_target = std::fs::canonicalize(&target)
        .map_err(|err| CommandError::from("删除已下载内容失败", err))?;
    if !canon_target.starts_with(&canon_root) || canon_target == canon_root {
        return Err(CommandError::from(
            "删除已下载内容失败",
            eyre!("目标路径超出下载根目录范围"),
        ));
    }

    if canon_target.is_dir() {
        std::fs::remove_dir_all(&canon_target)
            .wrap_err(format!("删除目录`{}`失败", canon_target.display()))
            .map_err(|err| CommandError::from("删除已下载目录失败", err))?;
    } else {
        std::fs::remove_file(&canon_target)
            .wrap_err(format!("删除文件`{}`失败", canon_target.display()))
            .map_err(|err| CommandError::from("删除已下载文件失败", err))?;
    }

    tracing::info!(rel_path = rel_path, "已删除下载内容");
    Ok(())
}

pub fn get_fav_watch_status(app: AppHandle) -> FavWatchStatus {
    app.fav_watch_status.lock().clone()
}

pub async fn trigger_fav_watch_check(app: AppHandle) -> CommandResult<FavWatchCheckResult> {
    fav_watcher::run_check_once(&app)
        .await
        .map_err(|err| CommandError::from("检查新增收藏失败", err))
}

pub fn get_watch_later_watch_status(app: AppHandle) -> WatchLaterWatchStatus {
    app.watch_later_status.lock().clone()
}

pub async fn trigger_watch_later_watch_check(
    app: AppHandle,
) -> CommandResult<WatchLaterWatchCheckResult> {
    watch_later_watcher::run_check_once(&app)
        .await
        .map_err(|err| CommandError::from("检查新增稍后再看失败", err))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn prefers_matching_video_stem_over_poster() {
        let images = vec![
            ("fanart.jpg".to_string(), "ep1/fanart.jpg".to_string()),
            ("poster.jpg".to_string(), "ep1/poster.jpg".to_string()),
            (
                "第1话 标题.jpg".to_string(),
                "ep1/第1话 标题.jpg".to_string(),
            ),
        ];
        let stems = vec!["第1话 标题".to_string()];
        assert_eq!(
            pick_cover_rel_path(&images, &stems).as_deref(),
            Some("ep1/第1话 标题.jpg")
        );
    }

    #[test]
    fn falls_back_to_poster_when_no_matching_stem() {
        let images = vec![
            ("other.png".to_string(), "ep1/other.png".to_string()),
            ("poster.jpg".to_string(), "ep1/poster.jpg".to_string()),
        ];
        let stems = vec!["第2话".to_string()];
        assert_eq!(
            pick_cover_rel_path(&images, &stems).as_deref(),
            Some("ep1/poster.jpg")
        );
    }

    #[test]
    fn find_cover_in_dir_prefers_same_name_video_cover() {
        let unique = format!(
            "bili_dl_cover_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("poster.jpg"), b"poster").expect("write poster");
        std::fs::write(dir.join("video_01.mp4"), b"video").expect("write video");
        std::fs::write(dir.join("video_01.webp"), b"cover").expect("write cover");

        let cover = find_cover_in_dir(&dir, &["season".to_string()]);
        assert_eq!(cover.as_deref(), Some("season/video_01.webp"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn collect_downloaded_videos_matches_each_video_to_its_own_cover() {
        let unique = format!(
            "bili_dl_videos_test_{}",
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        );
        let dir = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&dir).expect("create temp dir");
        std::fs::write(dir.join("poster.jpg"), b"poster").expect("write poster");
        std::fs::write(dir.join("ep1.mp4"), b"v1").expect("write ep1");
        std::fs::write(dir.join("ep1.jpg"), b"c1").expect("write c1");
        std::fs::write(dir.join("ep2.mp4"), b"v2").expect("write ep2");
        std::fs::write(dir.join("ep2.png"), b"c2").expect("write c2");
        std::fs::write(dir.join("ep3.mp4"), b"v3").expect("write ep3");

        let mut out = Vec::new();
        collect_downloaded_videos(&dir, &["season".to_string()], 0, None, &mut out);
        assert_eq!(out.len(), 3);
        assert_eq!(out[0].name, "ep1.mp4");
        assert_eq!(out[0].cover_rel_path.as_deref(), Some("season/ep1.jpg"));
        assert_eq!(out[1].name, "ep2.mp4");
        assert_eq!(out[1].cover_rel_path.as_deref(), Some("season/ep2.png"));
        assert_eq!(out[2].name, "ep3.mp4");
        assert_eq!(out[2].cover_rel_path.as_deref(), Some("season/poster.jpg"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}

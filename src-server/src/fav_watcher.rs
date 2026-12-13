use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use eyre::{WrapErr, eyre};
use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::{
    app_context::AppHandle,
    extensions::AppHandleExt,
    types::{
        create_download_task_params::{
            CreateBangumiDownloadTaskParams, CreateDownloadTaskParams,
            CreateNormalDownloadTaskParams,
        },
        get_bangumi_info_params::GetBangumiInfoParams,
        get_fav_info_params::GetFavInfoParams,
        get_normal_info_params::GetNormalInfoParams,
    },
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FavWatchStatus {
    pub enabled: bool,
    pub running: bool,
    pub last_check_ts: Option<u64>,
    pub last_error: Option<String>,
    pub last_added_count: usize,
    pub total_auto_downloaded: usize,
    pub initialized_folders: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct FavWatchCheckResult {
    pub added_count: usize,
    pub initialized_count: usize,
    pub checked_folders: usize,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct FolderWatchState {
    baseline_fav_time: i64,
    known_keys: HashSet<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct FavWatchPersistState {
    folders: HashMap<i64, FolderWatchState>,
    total_auto_downloaded: usize,
}

fn state_file_path(app: &AppHandle) -> PathBuf {
    app.data_dir().join("fav_watch_state.json")
}

fn load_persist_state(app: &AppHandle) -> FavWatchPersistState {
    let path = state_file_path(app);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return FavWatchPersistState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_persist_state(app: &AppHandle, state: &FavWatchPersistState) -> eyre::Result<()> {
    let path = state_file_path(app);
    let json = serde_json::to_string_pretty(state)?;
    std::fs::write(path, json)?;
    Ok(())
}

pub fn reset_baselines(app: &AppHandle) {
    let mut state = load_persist_state(app);
    state.folders.clear();
    if let Err(err) = save_persist_state(app, &state) {
        tracing::error!("重置收藏夹监控基线失败: {err:?}");
    }
    let mut status = app.fav_watch_status.lock();
    status.initialized_folders = 0;
    status.last_error = None;
}

pub fn sync_status_from_disk(app: &AppHandle) {
    let persist = load_persist_state(app);
    let enabled = app.get_config().read().auto_download_fav_enabled;
    let mut status = app.fav_watch_status.lock();
    status.enabled = enabled;
    status.initialized_folders = persist.folders.len();
    status.total_auto_downloaded = persist.total_auto_downloaded;
}

pub fn spawn(app: AppHandle) {
    sync_status_from_disk(&app);
    tokio::spawn(async move {
        // 启动后稍等数秒再执行首次检查，避免与恢复任务/日志初始化抢占启动资源
        tokio::time::sleep(Duration::from_secs(5)).await;

        loop {
            let (enabled, interval_sec) = {
                let cfg = app.get_config().read();
                (
                    cfg.auto_download_fav_enabled,
                    cfg.auto_download_fav_interval_sec.max(30),
                )
            };

            {
                let mut status = app.fav_watch_status.lock();
                status.enabled = enabled;
            }

            if enabled {
                if let Err(err) = run_check_once(&app).await {
                    tracing::warn!("自动检查新增收藏失败: {err:?}");
                }
                tokio::select! {
                    () = tokio::time::sleep(Duration::from_secs(interval_sec)) => {}
                    () = app.fav_watch_notify.notified() => {}
                }
            } else {
                app.fav_watch_notify.notified().await;
            }
        }
    });
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

#[instrument(level = "error", skip_all)]
pub async fn run_check_once(app: &AppHandle) -> eyre::Result<FavWatchCheckResult> {
    let _guard = app.fav_watch_lock.lock().await;

    let (sessdata, folder_filter) = {
        let cfg = app.get_config().read();
        (cfg.sessdata.clone(), cfg.auto_download_fav_folder_ids.clone())
    };

    if sessdata.trim().is_empty() {
        let err = eyre!("未登录 Bilibili 账号（SESSDATA 为空），无法检查收藏夹");
        let mut status = app.fav_watch_status.lock();
        status.last_check_ts = Some(now_unix_secs());
        status.last_error = Some(err.to_string());
        return Err(err);
    }

    {
        let mut status = app.fav_watch_status.lock();
        status.running = true;
        status.last_error = None;
    }

    let check_res = perform_check(app, &sessdata, &folder_filter).await;

    let mut status = app.fav_watch_status.lock();
    status.running = false;
    status.last_check_ts = Some(now_unix_secs());
    status.enabled = app.get_config().read().auto_download_fav_enabled;

    match &check_res {
        Ok(res) => {
            status.last_error = None;
            status.last_added_count = res.added_count;
            let persist = load_persist_state(app);
            status.total_auto_downloaded = persist.total_auto_downloaded;
            status.initialized_folders = persist.folders.len();
        }
        Err(err) => {
            status.last_error = Some(format!("{err}"));
        }
    }

    check_res
}

async fn perform_check(
    app: &AppHandle,
    sessdata: &str,
    folder_filter: &[i64],
) -> eyre::Result<FavWatchCheckResult> {
    let bili_client = app.get_bili_client();
    let user_info = bili_client
        .get_user_info(sessdata)
        .await
        .wrap_err("获取当前登录用户信息失败")?;
    if !user_info.is_login {
        return Err(eyre!("当前账号未登录或登录已过期"));
    }

    let fav_folders = bili_client
        .get_fav_folders(user_info.mid)
        .await
        .wrap_err("获取收藏夹列表失败")?;

    let target_folders: Vec<_> = fav_folders
        .list
        .into_iter()
        .filter(|f| folder_filter.is_empty() || folder_filter.contains(&f.id))
        .collect();

    let mut persist = load_persist_state(app);
    let mut added_count = 0usize;
    let mut initialized_count = 0usize;
    let mut titles = Vec::new();
    let mut state_dirty = false;

    for folder in &target_folders {
        let fav_info = bili_client
            .get_fav_info(GetFavInfoParams {
                media_list_id: folder.id,
                pn: 1,
            })
            .await
            .wrap_err(format!("获取收藏夹`{}`内容失败", folder.title))?;

        let medias = fav_info.medias.unwrap_or_default();

        if let Some(folder_state) = persist.folders.get_mut(&folder.id) {
            let mut candidates: Vec<_> = medias
                .into_iter()
                .filter(|m| m.attr == 0 && (m.type_field == 2 || m.type_field == 24))
                .collect();
            // 按收藏时间从旧到新入队，保持下载顺序自然
            candidates.sort_by_key(|m| m.fav_time);

            for media in candidates {
                let key = format!("{}:{}", media.type_field, media.id);
                if folder_state.known_keys.contains(&key)
                    || media.fav_time < folder_state.baseline_fav_time
                {
                    continue;
                }

                let enqueued = if media.type_field == 2 {
                    match bili_client
                        .get_normal_info(GetNormalInfoParams::Aid(media.id))
                        .await
                    {
                        Ok(info) => {
                            app.get_download_manager().create_download_tasks(
                                &CreateDownloadTaskParams::Normal(CreateNormalDownloadTaskParams {
                                    info,
                                    aid_cid_pairs: vec![(media.id, None)],
                                }),
                            );
                            true
                        }
                        Err(err) => {
                            tracing::error!(
                                "自动下载新增收藏普通视频失败 (aid={}, title={}): {err:?}",
                                media.id,
                                media.title
                            );
                            false
                        }
                    }
                } else if media.type_field == 24 {
                    match bili_client
                        .get_bangumi_info(GetBangumiInfoParams::EpId(media.id))
                        .await
                    {
                        Ok(info) => {
                            app.get_download_manager().create_download_tasks(
                                &CreateDownloadTaskParams::Bangumi(
                                    CreateBangumiDownloadTaskParams {
                                        ep_ids: vec![media.id],
                                        info,
                                    },
                                ),
                            );
                            true
                        }
                        Err(err) => {
                            tracing::error!(
                                "自动下载新增收藏番剧失败 (ep_id={}, title={}): {err:?}",
                                media.id,
                                media.title
                            );
                            false
                        }
                    }
                } else {
                    false
                };

                if enqueued {
                    tracing::info!(
                        folder = folder.title,
                        title = media.title,
                        bvid = media.bvid,
                        "检测到新增收藏，已自动创建下载任务"
                    );
                    folder_state.known_keys.insert(key);
                    added_count += 1;
                    persist.total_auto_downloaded += 1;
                    titles.push(media.title);
                    state_dirty = true;
                }
            }

            if folder_state.known_keys.len() > 5000 {
                // 避免 known_keys 无限增长，仅保留近期基线后的部分
                let keep = folder_state
                    .known_keys
                    .iter()
                    .take(2000)
                    .cloned()
                    .collect();
                folder_state.known_keys = keep;
                state_dirty = true;
            }
        } else {
            let max_fav_time = medias
                .iter()
                .map(|m| m.fav_time)
                .max()
                .unwrap_or_else(|| i64::try_from(now_unix_secs()).unwrap_or(0));

            let known_keys: HashSet<String> = medias
                .iter()
                .filter(|m| m.attr == 0)
                .map(|m| format!("{}:{}", m.type_field, m.id))
                .collect();

            persist.folders.insert(
                folder.id,
                FolderWatchState {
                    baseline_fav_time: max_fav_time,
                    known_keys,
                },
            );
            initialized_count += 1;
            state_dirty = true;
            tracing::info!(
                folder = folder.title,
                baseline_fav_time = max_fav_time,
                "已初始化收藏夹自动下载基线（仅下载后续新增收藏）"
            );
        }
    }

    if state_dirty {
        save_persist_state(app, &persist).wrap_err("保存收藏夹监控状态失败")?;
    }

    Ok(FavWatchCheckResult {
        added_count,
        initialized_count,
        checked_folders: target_folders.len(),
        titles,
    })
}

use std::{
    collections::HashSet,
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
        get_normal_info_params::GetNormalInfoParams,
    },
};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WatchLaterWatchStatus {
    pub enabled: bool,
    pub running: bool,
    pub last_check_ts: Option<u64>,
    pub last_error: Option<String>,
    pub last_added_count: usize,
    pub total_auto_downloaded: usize,
    pub initialized: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct WatchLaterWatchCheckResult {
    pub added_count: usize,
    pub initialized: bool,
    pub titles: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
struct WatchLaterPersistState {
    initialized: bool,
    baseline_add_at: i64,
    known_aids: HashSet<i64>,
    total_auto_downloaded: usize,
}

fn state_file_path(app: &AppHandle) -> PathBuf {
    app.data_dir().join("watch_later_watch_state.json")
}

fn load_persist_state(app: &AppHandle) -> WatchLaterPersistState {
    let path = state_file_path(app);
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return WatchLaterPersistState::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_persist_state(app: &AppHandle, state: &WatchLaterPersistState) -> eyre::Result<()> {
    let path = state_file_path(app);
    let json = serde_json::to_string_pretty(state)?;
    std::fs::write(path, json)?;
    Ok(())
}

pub fn reset_baseline(app: &AppHandle) {
    let mut state = load_persist_state(app);
    state.initialized = false;
    state.baseline_add_at = 0;
    state.known_aids.clear();
    if let Err(err) = save_persist_state(app, &state) {
        tracing::error!("重置稍后再看监控基线失败: {err:?}");
    }
    let mut status = app.watch_later_status.lock();
    status.initialized = false;
    status.last_error = None;
}

pub fn sync_status_from_disk(app: &AppHandle) {
    let persist = load_persist_state(app);
    let enabled = app.get_config().read().auto_download_watch_later_enabled;
    let mut status = app.watch_later_status.lock();
    status.enabled = enabled;
    status.initialized = persist.initialized;
    status.total_auto_downloaded = persist.total_auto_downloaded;
}

pub fn spawn(app: AppHandle) {
    sync_status_from_disk(&app);
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(7)).await;

        loop {
            let (enabled, interval_sec) = {
                let cfg = app.get_config().read();
                (
                    cfg.auto_download_watch_later_enabled,
                    cfg.auto_download_watch_later_interval_sec.max(30),
                )
            };

            {
                let mut status = app.watch_later_status.lock();
                status.enabled = enabled;
            }

            if enabled {
                if let Err(err) = run_check_once(&app).await {
                    tracing::warn!("自动检查新增稍后再看失败: {err:?}");
                }
                tokio::select! {
                    () = tokio::time::sleep(Duration::from_secs(interval_sec)) => {}
                    () = app.watch_later_notify.notified() => {}
                }
            } else {
                app.watch_later_notify.notified().await;
            }
        }
    });
}

fn now_unix_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn extract_ep_id_from_url(redirect_url: &str) -> Option<i64> {
    let idx = redirect_url.find("/ep")?;
    let rest = &redirect_url[idx + 3..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<i64>().ok()
}

#[instrument(level = "error", skip_all)]
pub async fn run_check_once(app: &AppHandle) -> eyre::Result<WatchLaterWatchCheckResult> {
    let _guard = app.watch_later_lock.lock().await;

    let sessdata = app.get_config().read().sessdata.clone();
    if sessdata.trim().is_empty() {
        let err = eyre!("未登录 Bilibili 账号（SESSDATA 为空），无法检查稍后再看");
        let mut status = app.watch_later_status.lock();
        status.last_check_ts = Some(now_unix_secs());
        status.last_error = Some(err.to_string());
        return Err(err);
    }

    {
        let mut status = app.watch_later_status.lock();
        status.running = true;
        status.last_error = None;
    }

    let check_res = perform_check(app).await;

    let mut status = app.watch_later_status.lock();
    status.running = false;
    status.last_check_ts = Some(now_unix_secs());
    status.enabled = app.get_config().read().auto_download_watch_later_enabled;

    match &check_res {
        Ok(res) => {
            status.last_error = None;
            status.last_added_count = res.added_count;
            let persist = load_persist_state(app);
            status.total_auto_downloaded = persist.total_auto_downloaded;
            status.initialized = persist.initialized;
        }
        Err(err) => {
            status.last_error = Some(format!("{err}"));
        }
    }

    check_res
}

async fn perform_check(app: &AppHandle) -> eyre::Result<WatchLaterWatchCheckResult> {
    let bili_client = app.get_bili_client();
    let info = bili_client
        .get_watch_later_info(1)
        .await
        .wrap_err("获取稍后再看列表失败")?;

    let mut persist = load_persist_state(app);

    if !persist.initialized {
        let max_add_at = info
            .list
            .iter()
            .map(|m| m.add_at)
            .max()
            .unwrap_or_else(|| i64::try_from(now_unix_secs()).unwrap_or(0));

        persist.baseline_add_at = max_add_at;
        persist.known_aids = info.list.iter().map(|m| m.aid).collect();
        persist.initialized = true;
        save_persist_state(app, &persist).wrap_err("保存稍后再看监控基线失败")?;
        tracing::info!(
            baseline_add_at = max_add_at,
            "已初始化稍后再看自动下载基线（仅下载后续新增视频）"
        );
        return Ok(WatchLaterWatchCheckResult {
            added_count: 0,
            initialized: true,
            titles: Vec::new(),
        });
    }

    let mut candidates = info.list;
    candidates.sort_by_key(|m| m.add_at);

    let mut added_count = 0usize;
    let mut titles = Vec::new();
    let mut dirty = false;

    for media in candidates {
        if persist.known_aids.contains(&media.aid) || media.add_at < persist.baseline_add_at {
            continue;
        }

        let enqueued = if let Some(redirect_url) = media.redirect_url.as_deref() {
            if let Some(ep_id) = extract_ep_id_from_url(redirect_url) {
                match bili_client
                    .get_bangumi_info(GetBangumiInfoParams::EpId(ep_id))
                    .await
                {
                    Ok(bangumi_info) => {
                        app.get_download_manager().create_download_tasks(
                            &CreateDownloadTaskParams::Bangumi(CreateBangumiDownloadTaskParams {
                                ep_ids: vec![ep_id],
                                info: bangumi_info,
                            }),
                        );
                        true
                    }
                    Err(err) => {
                        tracing::error!(
                            "自动下载新增稍后再看番剧失败 (ep_id={}, title={}): {err:?}",
                            ep_id,
                            media.title
                        );
                        false
                    }
                }
            } else {
                false
            }
        } else {
            match bili_client
                .get_normal_info(GetNormalInfoParams::Aid(media.aid))
                .await
            {
                Ok(normal_info) => {
                    app.get_download_manager().create_download_tasks(
                        &CreateDownloadTaskParams::Normal(CreateNormalDownloadTaskParams {
                            info: normal_info,
                            aid_cid_pairs: vec![(media.aid, None)],
                        }),
                    );
                    true
                }
                Err(err) => {
                    tracing::error!(
                        "自动下载新增稍后再看视频失败 (aid={}, title={}): {err:?}",
                        media.aid,
                        media.title
                    );
                    false
                }
            }
        };

        if enqueued {
            tracing::info!(
                aid = media.aid,
                title = media.title,
                "检测到新增稍后再看，已自动创建下载任务"
            );
            persist.known_aids.insert(media.aid);
            added_count += 1;
            persist.total_auto_downloaded += 1;
            titles.push(media.title);
            dirty = true;
        }
    }

    if persist.known_aids.len() > 5000 {
        let keep: HashSet<i64> = persist.known_aids.iter().copied().take(2000).collect();
        persist.known_aids = keep;
        dirty = true;
    }

    if dirty {
        save_persist_state(app, &persist).wrap_err("保存稍后再看监控状态失败")?;
    }

    Ok(WatchLaterWatchCheckResult {
        added_count,
        initialized: false,
        titles,
    })
}

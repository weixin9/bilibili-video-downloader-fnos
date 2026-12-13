use std::path::Path;

use eyre::WrapErr;
use parking_lot::RwLock;
use tracing::instrument;

use crate::{
    app_context::AppHandle,
    bili_client::BiliClient,
    config::Config,
    downloader::{download_manager::DownloadManager, download_progress::DownloadProgress},
    plugin::plugin_manager::PluginManager,
    types::player_info::PlayerInfo,
};

pub trait EyreReportToMessage {
    fn to_message(&self) -> String;
}

impl EyreReportToMessage for eyre::Report {
    fn to_message(&self) -> String {
        format!("{self:?}")
    }
}

pub trait AppHandleExt {
    fn get_config(&self) -> &RwLock<Config>;
    fn get_bili_client(&self) -> &BiliClient;
    fn get_download_manager(&self) -> &DownloadManager;
    fn get_plugin_manager(&self) -> &PluginManager;
    fn data_dir(&self) -> &Path;
}

impl AppHandleExt for AppHandle {
    fn get_config(&self) -> &RwLock<Config> {
        &self.config
    }
    fn get_bili_client(&self) -> &BiliClient {
        self.bili_client.get().expect("BiliClient未初始化")
    }
    fn get_download_manager(&self) -> &DownloadManager {
        self.download_manager
            .get()
            .expect("DownloadManager未初始化")
    }
    fn get_plugin_manager(&self) -> &PluginManager {
        self.plugin_manager.get().expect("PluginManager未初始化")
    }
    fn data_dir(&self) -> &Path {
        &self.data_dir
    }
}

pub trait GetOrInitPlayerInfo {
    async fn get_or_init<'a>(
        &'a mut self,
        app: &AppHandle,
        progress: &DownloadProgress,
    ) -> eyre::Result<&'a mut PlayerInfo>;
}

impl GetOrInitPlayerInfo for Option<PlayerInfo> {
    #[instrument(level = "error", skip_all)]
    async fn get_or_init<'a>(
        &'a mut self,
        app: &AppHandle,
        progress: &DownloadProgress,
    ) -> eyre::Result<&'a mut PlayerInfo> {
        if let Some(info) = self {
            return Ok(info);
        }

        let bili_client = app.get_bili_client();
        let info = bili_client
            .get_player_info(progress.aid, progress.cid)
            .await
            .wrap_err("获取播放器信息失败")?;

        Ok(self.insert(info))
    }
}

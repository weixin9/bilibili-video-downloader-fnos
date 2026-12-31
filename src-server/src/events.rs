use serde::{Deserialize, Serialize};

use crate::{
    app_context::AppHandle,
    downloader::{download_progress::DownloadProgress, download_task_state::DownloadTaskState},
    types::plugin_info::PluginInfo,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "channel", content = "payload")]
pub enum ServerEvent {
    #[serde(rename = "log-event")]
    Log(LogEvent),
    #[serde(rename = "download-event")]
    Download(Box<DownloadEvent>),
    #[serde(rename = "plugin-event")]
    Plugin(PluginEvent),
}

pub trait AppEvent {
    fn emit(&self, app: &AppHandle) -> eyre::Result<()>;
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LogEvent {
    pub json_raw: String,
}

impl AppEvent for LogEvent {
    fn emit(&self, app: &AppHandle) -> eyre::Result<()> {
        app.push_recent_log(self.json_raw.clone());
        crate::telemetry::capture_log_if_error(app, &self.json_raw);
        let _ = app.event_tx.send(ServerEvent::Log(self.clone()));
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum DownloadEvent {
    Speed {
        speed: String,
    },

    TaskCreate {
        state: DownloadTaskState,
        progress: DownloadProgress,
    },

    TaskStateUpdate {
        task_id: String,
        state: DownloadTaskState,
    },

    TaskSleeping {
        task_id: String,
        remaining_sec: u64,
    },

    TaskDelete {
        task_id: String,
    },

    ProgressPreparing {
        task_id: String,
    },

    ProgressUpdate {
        progress: DownloadProgress,
    },
}

impl AppEvent for DownloadEvent {
    fn emit(&self, app: &AppHandle) -> eyre::Result<()> {
        let _ = app
            .event_tx
            .send(ServerEvent::Download(Box::new(self.clone())));
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "event", content = "data")]
pub enum PluginEvent {
    Loaded { plugin_info: PluginInfo },
    Update { plugin_info: PluginInfo },
    Uninstall { plugin_path: String },
}

impl AppEvent for PluginEvent {
    fn emit(&self, app: &AppHandle) -> eyre::Result<()> {
        let _ = app.event_tx.send(ServerEvent::Plugin(self.clone()));
        Ok(())
    }
}

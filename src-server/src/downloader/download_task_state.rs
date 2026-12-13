use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DownloadTaskState {
    Pending,
    Downloading,
    Paused,
    Completed,
    Failed,
}

use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct QrcodeStatus {
    pub url: String,
    pub sessdata: String,
    pub refresh_token: String,
    pub timestamp: i64,
    pub code: i64,
    pub message: String,
}

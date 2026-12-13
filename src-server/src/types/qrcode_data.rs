use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, PartialEq, Deserialize, Serialize)]
#[serde(default)]
pub struct QrcodeData {
    pub url: String,
    pub qrcode_key: String,
}

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GetUserVideoInfoParams {
    pub pn: i64,
    pub mid: i64,
}

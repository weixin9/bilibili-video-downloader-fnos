use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GetFavInfoParams {
    pub media_list_id: i64,
    pub pn: i64,
}

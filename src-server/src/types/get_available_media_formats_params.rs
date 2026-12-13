use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum GetAvailableMediaFormatsParams {
    Normal(GetNormalAvailableMediaFormatsParams),
    Bangumi(GetBangumiAvailableMediaFormatsParams),
    Cheese(GetCheeseAvailableMediaFormatsParams),
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GetNormalAvailableMediaFormatsParams {
    pub bvid: String,
    pub cid: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GetBangumiAvailableMediaFormatsParams {
    pub cid: i64,
}

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GetCheeseAvailableMediaFormatsParams {
    pub ep_id: i64,
}

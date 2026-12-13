use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum EpisodeType {
    #[default]
    Normal,
    Bangumi,
    Cheese,
}

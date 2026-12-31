use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::{
    app_context::default_download_dir,
    danmaku_xml_to_ass::canvas::CanvasConfig,
    types::{audio_quality::AudioQuality, codec_type::CodecType, video_quality::VideoQuality},
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[allow(clippy::struct_excessive_bools)]
#[allow(clippy::struct_field_names)]
pub struct Config {
    pub download_dir: PathBuf,
    pub enable_file_logger: bool,
    pub sessdata: String,
    pub video_quality_priority: Vec<VideoQuality>,
    pub codec_type_priority: Vec<CodecType>,
    pub audio_quality_priority: Vec<AudioQuality>,
    pub download_video: bool,
    pub download_audio: bool,
    pub auto_merge: bool,
    pub embed_chapter: bool,
    pub embed_skip: bool,
    pub download_xml_danmaku: bool,
    pub download_ass_danmaku: bool,
    pub download_json_danmaku: bool,
    pub download_subtitle: bool,
    pub download_cover: bool,
    pub download_nfo: bool,
    pub download_json: bool,
    pub dir_fmt: String,
    pub dir_fmt_for_part: String,
    pub time_fmt: String,
    pub proxy_mode: ProxyMode,
    pub proxy_host: String,
    pub proxy_port: u16,
    pub task_concurrency: usize,
    pub task_download_interval_sec: u64,
    pub chunk_concurrency: usize,
    pub chunk_download_interval_sec: u64,
    pub danmaku_config: CanvasConfig,
    pub file_exist_action: FileExistAction,
    pub auto_start_download_task: bool,
    pub auto_download_fav_enabled: bool,
    pub auto_download_fav_interval_sec: u64,
    pub auto_download_fav_folder_ids: Vec<i64>,
    pub auto_download_watch_later_enabled: bool,
    pub auto_download_watch_later_interval_sec: u64,
    pub telemetry_enabled: bool,
    pub telemetry_prompted: bool,
    pub telemetry_instance_id: String,
}

impl Config {
    #[instrument(level = "error", skip_all)]
    pub fn load(data_dir: &Path, share_dirs: &[PathBuf]) -> eyre::Result<Config> {
        let config_path = data_dir.join("config.json");

        let mut config = if config_path.exists() {
            let config_string = std::fs::read_to_string(&config_path)?;
            match serde_json::from_str(&config_string) {
                Ok(config) => config,
                Err(_) => Config::merge_config(&config_string, data_dir, share_dirs),
            }
        } else {
            Config::default(data_dir, share_dirs)
        };
        if config.telemetry_instance_id.trim().is_empty() {
            config.telemetry_instance_id = uuid::Uuid::new_v4().to_string();
        }
        config.save(data_dir)?;
        Ok(config)
    }

    #[instrument(level = "error", skip_all)]
    pub fn save(&self, data_dir: &Path) -> eyre::Result<()> {
        let config_path = data_dir.join("config.json");
        let config_string = serde_json::to_string_pretty(self)?;
        std::fs::write(config_path, config_string)?;
        Ok(())
    }

    fn merge_config(config_string: &str, data_dir: &Path, share_dirs: &[PathBuf]) -> Config {
        let Ok(mut json_value) = serde_json::from_str::<serde_json::Value>(config_string) else {
            return Config::default(data_dir, share_dirs);
        };
        let serde_json::Value::Object(ref mut map) = json_value else {
            return Config::default(data_dir, share_dirs);
        };
        let Ok(default_config_value) = serde_json::to_value(Config::default(data_dir, share_dirs))
        else {
            return Config::default(data_dir, share_dirs);
        };
        let serde_json::Value::Object(default_map) = default_config_value else {
            return Config::default(data_dir, share_dirs);
        };
        for (key, value) in default_map {
            map.entry(key).or_insert(value);
        }
        let Ok(config) = serde_json::from_value(json_value) else {
            return Config::default(data_dir, share_dirs);
        };
        config
    }

    fn default(data_dir: &Path, share_dirs: &[PathBuf]) -> Config {
        const DEFAULT_FMT_FOR_PART: &str =
            "{collection_title}/{episode_title}/{episode_title}-P{part_order} {part_title}";
        let default_video_quality_priority = vec![
            VideoQuality::Video8K,
            VideoQuality::VideoDolby,
            VideoQuality::VideoHDR,
            VideoQuality::Video4K,
            VideoQuality::Video1080P60,
            VideoQuality::Video1080PPlus,
            VideoQuality::Video1080P,
            VideoQuality::VideoAiRepair,
            VideoQuality::Video720P60,
            VideoQuality::Video720P,
            VideoQuality::Video480P,
            VideoQuality::Video360P,
            VideoQuality::Video240P,
        ];
        let default_audio_quality_priority = vec![
            AudioQuality::AudioHiRes,
            AudioQuality::AudioDolby,
            AudioQuality::Audio192K,
            AudioQuality::Audio132K,
            AudioQuality::Audio64K,
        ];

        Config {
            download_dir: default_download_dir(data_dir, share_dirs),
            enable_file_logger: true,
            sessdata: String::new(),
            video_quality_priority: default_video_quality_priority,
            codec_type_priority: vec![CodecType::AVC, CodecType::HEVC, CodecType::AV1],
            audio_quality_priority: default_audio_quality_priority,
            download_video: true,
            download_audio: true,
            auto_merge: true,
            embed_chapter: true,
            embed_skip: true,
            download_xml_danmaku: true,
            download_ass_danmaku: true,
            download_json_danmaku: true,
            download_subtitle: true,
            download_cover: true,
            download_nfo: true,
            download_json: true,
            dir_fmt: "{collection_title}/{episode_title}".to_string(),
            dir_fmt_for_part: DEFAULT_FMT_FOR_PART.to_string(),
            time_fmt: "%Y-%m-%d_%H-%M-%S".to_string(),
            proxy_mode: ProxyMode::NoProxy,
            proxy_host: "127.0.0.1".to_string(),
            proxy_port: 7890,
            task_concurrency: 3,
            task_download_interval_sec: 0,
            chunk_concurrency: 16,
            chunk_download_interval_sec: 0,
            danmaku_config: CanvasConfig::default(),
            file_exist_action: FileExistAction::Overwrite,
            auto_start_download_task: true,
            auto_download_fav_enabled: false,
            auto_download_fav_interval_sec: 300,
            auto_download_fav_folder_ids: Vec::new(),
            auto_download_watch_later_enabled: false,
            auto_download_watch_later_interval_sec: 300,
            telemetry_enabled: false,
            telemetry_prompted: false,
            telemetry_instance_id: uuid::Uuid::new_v4().to_string(),
        }
    }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ProxyMode {
    #[default]
    NoProxy,
    System,
    Custom,
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum FileExistAction {
    #[default]
    Overwrite,
    Skip,
}

use std::{convert::Infallible, path::PathBuf};

use axum::{
    Json, Router,
    body::Body,
    extract::{
        DefaultBodyLimit, Multipart, Path, Query, Request, State, WebSocketUpgrade,
        ws::{Message, WebSocket},
    },
    http::{HeaderMap, HeaderValue, StatusCode, Uri, header},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    routing::{get, post},
};
use futures_util::{SinkExt, StreamExt};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::sync::broadcast;
use tower::{ServiceBuilder, service_fn};
use tower_http::{
    cors::CorsLayer,
    services::{ServeDir, ServeFile},
};

use crate::{
    app_context::AppHandle,
    commands,
    config::Config,
    errors::{CommandError, CommandResult},
    types::{
        create_download_task_params::CreateDownloadTaskParams,
        get_available_media_formats_params::GetAvailableMediaFormatsParams,
        get_bangumi_follow_info_params::GetBangumiFollowInfoParams,
        get_bangumi_info_params::GetBangumiInfoParams, get_fav_info_params::GetFavInfoParams,
        get_history_info_params::GetHistoryInfoParams, get_normal_info_params::GetNormalInfoParams,
        get_user_video_info_params::GetUserVideoInfoParams,
        restart_download_task_params::RestartDownloadTaskParams, search_params::SearchParams,
    },
};

#[derive(Serialize)]
#[serde(tag = "status", rename_all = "lowercase")]
enum ApiResultEnvelope<T> {
    Ok { data: T },
    Error { error: CommandError },
}

fn into_envelope_response<T: Serialize>(result: CommandResult<T>) -> Response {
    match result {
        Ok(data) => Json(ApiResultEnvelope::Ok { data }).into_response(),
        Err(error) => Json(ApiResultEnvelope::<()>::Error { error }).into_response(),
    }
}

#[allow(clippy::result_large_err)]
fn parse_args<T: DeserializeOwned>(body: &[u8]) -> Result<T, Response> {
    let slice = if body.is_empty() { b"{}" } else { body };
    serde_json::from_slice::<T>(slice).map_err(|err| {
        let cmd_err = CommandError::from("请求参数解析失败", eyre::eyre!(err));
        (
            StatusCode::BAD_REQUEST,
            Json(ApiResultEnvelope::<()>::Error { error: cmd_err }),
        )
            .into_response()
    })
}

fn apply_no_store_headers(headers: &mut HeaderMap) {
    headers.insert(
        header::CACHE_CONTROL,
        HeaderValue::from_static("no-cache, no-store, must-revalidate"),
    );
    headers.insert(header::PRAGMA, HeaderValue::from_static("no-cache"));
    headers.insert(header::EXPIRES, HeaderValue::from_static("0"));
}

async fn static_cache_control_middleware(req: Request, next: Next) -> Response {
    let path = req.uri().path().to_string();
    let is_api = path == "/api" || path.starts_with("/api/");
    let is_hashed_asset = path.starts_with("/assets/");

    let mut resp = next.run(req).await;
    if is_api {
        return resp;
    }

    if is_hashed_asset {
        if resp.status().is_success() {
            resp.headers_mut().insert(
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000, immutable"),
            );
        } else {
            apply_no_store_headers(resp.headers_mut());
        }
        return resp;
    }

    // 入口 index.html 及根目录下非哈希资源禁止缓存，避免飞牛 Web 桌面 iframe 窗口复用旧版 HTML
    let is_html = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|ct| ct.starts_with("text/html"));

    apply_no_store_headers(resp.headers_mut());
    if is_html || path == "/" || path.ends_with(".html") {
        resp.headers_mut().remove(header::LAST_MODIFIED);
        resp.headers_mut().remove(header::ETAG);
    }

    resp
}

pub fn build_app(
    app: AppHandle,
    web_dir: Option<PathBuf>,
    base_path: Option<String>,
) -> axum::Router {
    let api_router = Router::new()
        .route("/api/ws", get(ws_handler))
        .route("/api/cmd/{name}", post(cmd_handler))
        .route(
            "/api/plugins/upload",
            post(upload_plugin_handler).layer(DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/api/logs/download", get(download_log_handler))
        .route("/api/config/export", get(export_config_handler))
        .route("/api/episode/file", get(episode_file_handler))
        .route("/api/downloaded/file", get(downloaded_file_handler))
        .route("/api/health", get(|| async { "ok" }))
        .with_state(app);

    let router = if let Some(dir) = web_dir.filter(|d| d.exists()) {
        let index_file = dir.join("index.html");
        let assets_dir = dir.join("assets");
        let serve_assets = ServeDir::new(assets_dir);
        let serve_dir = ServeDir::new(&dir).fallback(ServeFile::new(index_file));
        api_router
            .nest_service("/assets", serve_assets)
            .fallback_service(serve_dir)
            .layer(middleware::from_fn(static_cache_control_middleware))
    } else {
        api_router.fallback(|| async {
            (
                StatusCode::NOT_FOUND,
                "Web frontend dist directory not found. Run `pnpm build` or pass --web-dir.",
            )
        })
    };

    let router = router.layer(CorsLayer::permissive());

    let normalized_base = base_path
        .map(|s| s.trim().trim_end_matches('/').to_string())
        .filter(|s| !s.is_empty() && s != "/");

    if let Some(prefix) = normalized_base {
        let prefix = if prefix.starts_with('/') {
            prefix
        } else {
            format!("/{prefix}")
        };
        let router = router.clone();
        let service = ServiceBuilder::new().service(service_fn(move |mut req: Request| {
            let prefix = prefix.clone();
            let mut inner = router.clone();
            async move {
                let path = req.uri().path().to_string();
                if path == prefix && req.method() == axum::http::Method::GET {
                    let target = match req.uri().query() {
                        Some(q) => format!("{prefix}/?{q}"),
                        None => format!("{prefix}/"),
                    };
                    let mut resp = Redirect::temporary(&target).into_response();
                    apply_no_store_headers(resp.headers_mut());
                    return Ok::<_, Infallible>(resp);
                }

                if let Some(stripped) = path.strip_prefix(&prefix)
                    && (stripped.is_empty() || stripped.starts_with('/'))
                {
                    let new_path = if stripped.is_empty() { "/" } else { stripped };
                    let new_pq = match req.uri().query() {
                        Some(q) => format!("{new_path}?{q}"),
                        None => new_path.to_string(),
                    };
                    if let Ok(new_uri) = new_pq.parse::<Uri>() {
                        *req.uri_mut() = new_uri;
                    }
                }

                use tower::Service;
                inner.call(req).await
            }
        }));
        Router::new().fallback_service(service)
    } else {
        router
    }
}

async fn ws_handler(ws: WebSocketUpgrade, State(app): State<AppHandle>) -> Response {
    ws.on_upgrade(move |socket| handle_ws(socket, app))
}

async fn handle_ws(socket: WebSocket, app: AppHandle) {
    let (mut sender, mut receiver) = socket.split();
    let mut rx = app.event_tx.subscribe();

    let send_task = tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    if let Ok(text) = serde_json::to_string(&event)
                        && sender.send(Message::Text(text.into())).await.is_err()
                    {
                        break;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(skipped)) => {
                    tracing::warn!("WebSocket 事件广播滞后，跳过 {skipped} 条消息");
                }
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    });

    while let Some(msg) = receiver.next().await {
        match msg {
            Ok(Message::Close(_)) | Err(_) => break,
            Ok(_) => {}
        }
    }

    send_task.abort();
}

#[derive(Deserialize)]
struct SaveConfigArgs {
    config: Config,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct QrcodeKeyArgs {
    qrcode_key: String,
}
#[derive(Deserialize)]
struct SessdataArgs {
    sessdata: String,
}
#[derive(Deserialize)]
struct ParamsArg<T> {
    params: T,
}
#[derive(Deserialize)]
struct UidArgs {
    uid: i64,
}
#[derive(Deserialize)]
struct PageArgs {
    page: i32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct TaskIdsArgs {
    task_ids: Vec<String>,
}
#[derive(Deserialize)]
struct SkipSegmentsArgs {
    bvid: String,
    cid: Option<i64>,
}
#[derive(Deserialize)]
struct PathArgs {
    path: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PluginPathArgs {
    plugin_path: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetPluginEnabledArgs {
    plugin_path: String,
    enabled: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SetPluginPriorityArgs {
    plugin_path: String,
    priority: i32,
}
#[derive(Deserialize)]
struct ListServerDirsArgs {
    path: Option<String>,
}
#[derive(Deserialize)]
struct CreateServerDirArgs {
    parent: String,
    name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ListEpisodeFilesArgs {
    episode_dir: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BrowseDownloadedDirArgs {
    rel_path: Option<String>,
}
#[derive(Deserialize)]
struct ListDownloadedVideosArgs {
    keyword: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct DeleteDownloadedItemArgs {
    rel_path: String,
}

#[allow(clippy::too_many_lines)]
async fn cmd_handler(
    Path(name): Path<String>,
    State(app): State<AppHandle>,
    body: axum::body::Bytes,
) -> Response {
    match name.as_str() {
        "get_config" => Json(commands::get_config(app)).into_response(),
        "save_config" => match parse_args::<SaveConfigArgs>(&body) {
            Ok(args) => into_envelope_response(commands::save_config(app, args.config)),
            Err(resp) => resp,
        },
        "get_plugin_infos" => Json(commands::get_plugin_infos(app)).into_response(),
        "generate_qrcode" => into_envelope_response(commands::generate_qrcode(app).await),
        "get_qrcode_status" => match parse_args::<QrcodeKeyArgs>(&body) {
            Ok(args) => {
                into_envelope_response(commands::get_qrcode_status(app, args.qrcode_key).await)
            }
            Err(resp) => resp,
        },
        "get_user_info" => match parse_args::<SessdataArgs>(&body) {
            Ok(args) => into_envelope_response(commands::get_user_info(app, args.sessdata).await),
            Err(resp) => resp,
        },
        "get_normal_info" => match parse_args::<ParamsArg<GetNormalInfoParams>>(&body) {
            Ok(args) => into_envelope_response(commands::get_normal_info(app, args.params).await),
            Err(resp) => resp,
        },
        "get_bangumi_info" => match parse_args::<ParamsArg<GetBangumiInfoParams>>(&body) {
            Ok(args) => into_envelope_response(commands::get_bangumi_info(app, args.params).await),
            Err(resp) => resp,
        },
        "get_user_video_info" => match parse_args::<ParamsArg<GetUserVideoInfoParams>>(&body) {
            Ok(args) => {
                into_envelope_response(commands::get_user_video_info(app, args.params).await)
            }
            Err(resp) => resp,
        },
        "get_fav_folders" => match parse_args::<UidArgs>(&body) {
            Ok(args) => into_envelope_response(commands::get_fav_folders(app, args.uid).await),
            Err(resp) => resp,
        },
        "get_fav_info" => match parse_args::<ParamsArg<GetFavInfoParams>>(&body) {
            Ok(args) => into_envelope_response(commands::get_fav_info(app, args.params).await),
            Err(resp) => resp,
        },
        "get_watch_later_info" => match parse_args::<PageArgs>(&body) {
            Ok(args) => {
                into_envelope_response(commands::get_watch_later_info(app, args.page).await)
            }
            Err(resp) => resp,
        },
        "get_bangumi_follow_info" => {
            match parse_args::<ParamsArg<GetBangumiFollowInfoParams>>(&body) {
                Ok(args) => into_envelope_response(
                    commands::get_bangumi_follow_info(app, args.params).await,
                ),
                Err(resp) => resp,
            }
        }
        "get_history_info" => match parse_args::<ParamsArg<GetHistoryInfoParams>>(&body) {
            Ok(args) => into_envelope_response(commands::get_history_info(app, args.params).await),
            Err(resp) => resp,
        },
        "create_download_tasks" => match parse_args::<ParamsArg<CreateDownloadTaskParams>>(&body) {
            Ok(args) => {
                commands::create_download_tasks(app, args.params);
                Json(serde_json::Value::Null).into_response()
            }
            Err(resp) => resp,
        },
        "pause_download_tasks" => match parse_args::<TaskIdsArgs>(&body) {
            Ok(args) => {
                commands::pause_download_tasks(app, args.task_ids);
                Json(serde_json::Value::Null).into_response()
            }
            Err(resp) => resp,
        },
        "resume_download_tasks" => match parse_args::<TaskIdsArgs>(&body) {
            Ok(args) => {
                commands::resume_download_tasks(app, args.task_ids);
                Json(serde_json::Value::Null).into_response()
            }
            Err(resp) => resp,
        },
        "delete_download_tasks" => match parse_args::<TaskIdsArgs>(&body) {
            Ok(args) => {
                commands::delete_download_tasks(app, args.task_ids);
                Json(serde_json::Value::Null).into_response()
            }
            Err(resp) => resp,
        },
        "restart_download_tasks" => match parse_args::<TaskIdsArgs>(&body) {
            Ok(args) => {
                commands::restart_download_tasks(app, args.task_ids);
                Json(serde_json::Value::Null).into_response()
            }
            Err(resp) => resp,
        },
        "restart_download_task" => {
            match parse_args::<ParamsArg<RestartDownloadTaskParams>>(&body) {
                Ok(args) => {
                    commands::restart_download_task(app, args.params);
                    Json(serde_json::Value::Null).into_response()
                }
                Err(resp) => resp,
            }
        }
        "restore_download_tasks" => into_envelope_response(commands::restore_download_tasks(app)),
        "get_download_tasks" => Json(commands::get_download_tasks(app)).into_response(),
        "search" => match parse_args::<ParamsArg<SearchParams>>(&body) {
            Ok(args) => into_envelope_response(commands::search(app, args.params).await),
            Err(resp) => resp,
        },
        "get_logs_dir_size" => into_envelope_response(commands::get_logs_dir_size(app)),
        "get_skip_segments" => match parse_args::<SkipSegmentsArgs>(&body) {
            Ok(args) => {
                into_envelope_response(commands::get_skip_segments(app, args.bvid, args.cid).await)
            }
            Err(resp) => resp,
        },
        "get_available_media_formats" => {
            match parse_args::<ParamsArg<GetAvailableMediaFormatsParams>>(&body) {
                Ok(args) => into_envelope_response(
                    commands::get_available_media_formats(app, args.params).await,
                ),
                Err(resp) => resp,
            }
        }
        "open_log_file" => match parse_args::<PathArgs>(&body) {
            Ok(args) => into_envelope_response(commands::open_log_file(app, &args.path)),
            Err(resp) => resp,
        },
        "list_log_files" => into_envelope_response(commands::list_log_files(app)),
        "get_recent_logs" => Json(commands::get_recent_logs(app)).into_response(),
        "add_plugin" => match parse_args::<PluginPathArgs>(&body) {
            Ok(args) => into_envelope_response(commands::add_plugin(app, args.plugin_path)),
            Err(resp) => resp,
        },
        "uninstall_plugin" => match parse_args::<PluginPathArgs>(&body) {
            Ok(args) => into_envelope_response(commands::uninstall_plugin(app, args.plugin_path)),
            Err(resp) => resp,
        },
        "set_plugin_enabled" => match parse_args::<SetPluginEnabledArgs>(&body) {
            Ok(args) => into_envelope_response(commands::set_plugin_enabled(
                app,
                args.plugin_path,
                args.enabled,
            )),
            Err(resp) => resp,
        },
        "set_plugin_priority" => match parse_args::<SetPluginPriorityArgs>(&body) {
            Ok(args) => into_envelope_response(commands::set_plugin_priority(
                app,
                args.plugin_path,
                args.priority,
            )),
            Err(resp) => resp,
        },
        "get_server_info" => Json(commands::get_server_info(app)).into_response(),
        "list_server_dirs" => match parse_args::<ListServerDirsArgs>(&body) {
            Ok(args) => into_envelope_response(commands::list_server_dirs(app, args.path)),
            Err(resp) => resp,
        },
        "create_server_dir" => match parse_args::<CreateServerDirArgs>(&body) {
            Ok(args) => {
                into_envelope_response(commands::create_server_dir(app, args.parent, args.name))
            }
            Err(resp) => resp,
        },
        "list_episode_files" => match parse_args::<ListEpisodeFilesArgs>(&body) {
            Ok(args) => into_envelope_response(commands::list_episode_files(app, args.episode_dir)),
            Err(resp) => resp,
        },
        "browse_downloaded_dir" => match parse_args::<BrowseDownloadedDirArgs>(&body) {
            Ok(args) => into_envelope_response(commands::browse_downloaded_dir(app, args.rel_path)),
            Err(resp) => resp,
        },
        "list_downloaded_videos" => match parse_args::<ListDownloadedVideosArgs>(&body) {
            Ok(args) => into_envelope_response(commands::list_downloaded_videos(app, args.keyword)),
            Err(resp) => resp,
        },
        "delete_downloaded_item" => match parse_args::<DeleteDownloadedItemArgs>(&body) {
            Ok(args) => {
                into_envelope_response(commands::delete_downloaded_item(app, args.rel_path))
            }
            Err(resp) => resp,
        },
        "get_fav_watch_status" => Json(commands::get_fav_watch_status(app)).into_response(),
        "trigger_fav_watch_check" => {
            into_envelope_response(commands::trigger_fav_watch_check(app).await)
        }
        "get_watch_later_watch_status" => {
            Json(commands::get_watch_later_watch_status(app)).into_response()
        }
        "trigger_watch_later_watch_check" => {
            into_envelope_response(commands::trigger_watch_later_watch_check(app).await)
        }
        _ => (StatusCode::NOT_FOUND, format!("Unknown command: {name}")).into_response(),
    }
}

async fn upload_plugin_handler(State(app): State<AppHandle>, mut multipart: Multipart) -> Response {
    let plugins_dir = app.data_dir.join("plugins");
    if let Err(err) = std::fs::create_dir_all(&plugins_dir) {
        return into_envelope_response::<()>(Err(CommandError::from("创建插件目录失败", err)));
    }

    while let Ok(Some(field)) = multipart.next_field().await {
        let Some(file_name) = field.file_name().map(ToString::to_string) else {
            continue;
        };
        let sanitized = std::path::Path::new(&file_name)
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        let lower = sanitized.to_lowercase();
        if !(lower.ends_with(".so") || lower.ends_with(".dll") || lower.ends_with(".dylib")) {
            return into_envelope_response::<()>(Err(CommandError::from(
                "上传插件失败",
                eyre::eyre!("仅支持 .so / .dll / .dylib 动态库插件"),
            )));
        }

        let bytes = match field.bytes().await {
            Ok(b) => b,
            Err(err) => {
                return into_envelope_response::<()>(Err(CommandError::from(
                    "读取上传插件数据失败",
                    err,
                )));
            }
        };

        let target_path = plugins_dir.join(&sanitized);
        if let Err(err) = std::fs::write(&target_path, &bytes) {
            return into_envelope_response::<()>(Err(CommandError::from("写入插件文件失败", err)));
        }

        let res = commands::add_plugin(app, target_path.to_string_lossy().to_string());
        return into_envelope_response(res);
    }

    into_envelope_response::<()>(Err(CommandError::from(
        "上传插件失败",
        eyre::eyre!("未收到插件文件"),
    )))
}

#[derive(Deserialize)]
struct LogDownloadQuery {
    name: String,
}

async fn download_log_handler(
    State(app): State<AppHandle>,
    Query(query): Query<LogDownloadQuery>,
) -> Response {
    let log_path = match commands::resolve_log_file_path(&app, &query.name) {
        Ok(p) => p,
        Err(err) => return (StatusCode::BAD_REQUEST, format!("{err}")).into_response(),
    };
    let Ok(bytes) = tokio::fs::read(&log_path).await else {
        return (StatusCode::NOT_FOUND, "Log file not found").into_response();
    };
    let file_name = log_path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("app.log");
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "text/plain; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            format!("attachment; filename=\"{file_name}\""),
        )
        .body(Body::from(bytes))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

async fn export_config_handler(State(app): State<AppHandle>) -> Response {
    let config = commands::get_config(app);
    let Ok(json) = serde_json::to_string_pretty(&config) else {
        return StatusCode::INTERNAL_SERVER_ERROR.into_response();
    };
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, "application/json; charset=utf-8")
        .header(
            header::CONTENT_DISPOSITION,
            "attachment; filename=\"config.json\"",
        )
        .body(Body::from(json))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

#[derive(Deserialize)]
struct EpisodeFileQuery {
    dir: String,
    name: String,
    download: Option<String>,
}

fn is_download_flag(val: Option<&str>) -> bool {
    matches!(
        val.map(str::trim),
        Some("1" | "true" | "TRUE" | "True" | "yes")
    )
}

fn percent_encode_rfc5987(input: &str) -> String {
    use std::fmt::Write;
    let mut out = String::with_capacity(input.len() * 3);
    for byte in input.as_bytes() {
        if matches!(
            byte,
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~'
        ) {
            out.push(*byte as char);
        } else {
            let _ = write!(&mut out, "%{byte:02X}");
        }
    }
    out
}

fn build_attachment_header(filename: &str) -> Option<HeaderValue> {
    let ascii_fallback: String = filename
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .collect();
    let encoded = percent_encode_rfc5987(filename);
    let value = format!("attachment; filename=\"{ascii_fallback}\"; filename*=UTF-8''{encoded}");
    HeaderValue::from_str(&value).ok()
}

async fn serve_local_file(
    file_path: PathBuf,
    download_name: Option<String>,
    req: Request,
) -> Response {
    let svc = ServeFile::new(&file_path);
    use tower::ServiceExt;
    match svc.oneshot(req).await {
        Ok(mut resp) => {
            if let Some(name) = download_name
                && let Some(val) = build_attachment_header(&name)
            {
                resp.headers_mut().insert(header::CONTENT_DISPOSITION, val);
            }
            resp.into_response()
        }
        Err(err) => (StatusCode::INTERNAL_SERVER_ERROR, format!("{err}")).into_response(),
    }
}

async fn episode_file_handler(
    State(app): State<AppHandle>,
    Query(query): Query<EpisodeFileQuery>,
    req: Request,
) -> Response {
    let file_path = match commands::resolve_episode_file_path(&app, &query.dir, &query.name) {
        Ok(p) => p,
        Err(err) => return (StatusCode::FORBIDDEN, format!("{err}")).into_response(),
    };
    let dl_name = is_download_flag(query.download.as_deref()).then_some(query.name);
    serve_local_file(file_path, dl_name, req).await
}

#[derive(Deserialize)]
struct DownloadedFileQuery {
    path: String,
    download: Option<String>,
}

async fn downloaded_file_handler(
    State(app): State<AppHandle>,
    Query(query): Query<DownloadedFileQuery>,
    req: Request,
) -> Response {
    let file_path = match commands::resolve_downloaded_file_path(&app, &query.path) {
        Ok(p) => p,
        Err(err) => return (StatusCode::FORBIDDEN, format!("{err}")).into_response(),
    };
    let dl_name = is_download_flag(query.download.as_deref()).then(|| {
        file_path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("download")
            .to_string()
    });
    serve_local_file(file_path, dl_name, req).await
}

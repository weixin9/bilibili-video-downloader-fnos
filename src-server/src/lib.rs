mod app_context;
mod bili_client;
mod commands;
mod config;
#[allow(unreachable_code)]
mod danmaku_xml_to_ass;
mod downloader;
mod errors;
mod events;
mod extensions;
mod fav_watcher;
mod logger;
mod media_probe;
mod plugin;
mod telemetry;
mod types;
mod utils;
mod watch_later_watcher;
mod wbi;
mod web;
#[allow(warnings)]
mod protobuf {
    include!("./bilibili.community.service.dm.v1.rs");
}

use std::path::PathBuf;

use eyre::WrapErr;

use crate::{
    app_context::{AppContext, AppHandle, default_data_dir, parse_share_dirs_from_env},
    bili_client::BiliClient,
    downloader::download_manager::DownloadManager,
    errors::install_custom_eyre_handler,
    extensions::AppHandleExt,
    plugin::plugin_manager::PluginManager,
};

pub struct ServerOptions {
    pub listen: Option<String>,
    pub unix_socket: Option<PathBuf>,
    pub data_dir: PathBuf,
    pub web_dir: Option<PathBuf>,
    pub base_path: Option<String>,
}

impl ServerOptions {
    pub fn from_env_and_args() -> Self {
        let mut listen = std::env::var("LISTEN_ADDR")
            .ok()
            .filter(|s| !s.trim().is_empty());
        let mut unix_socket = std::env::var("UNIX_SOCKET")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let mut data_dir = default_data_dir();
        let mut web_dir = std::env::var("WEB_DIR")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .map(PathBuf::from);
        let mut base_path = std::env::var("APP_BASE_PATH")
            .ok()
            .filter(|s| !s.trim().is_empty());

        let mut args = std::env::args().skip(1);
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--listen" => {
                    if let Some(v) = args.next() {
                        listen = Some(v);
                    }
                }
                "--unix-socket" => {
                    if let Some(v) = args.next() {
                        unix_socket = Some(PathBuf::from(v));
                    }
                }
                "--data-dir" => {
                    if let Some(v) = args.next() {
                        data_dir = PathBuf::from(v);
                    }
                }
                "--web-dir" => {
                    if let Some(v) = args.next() {
                        web_dir = Some(PathBuf::from(v));
                    }
                }
                "--base-path" => {
                    if let Some(v) = args.next() {
                        base_path = Some(v);
                    }
                }
                _ => {}
            }
        }

        if base_path.is_none()
            && let Ok(appname) = std::env::var("TRIM_APPNAME")
            && !appname.trim().is_empty()
        {
            base_path = Some(format!("/app/{}", appname.trim()));
        }

        if web_dir.is_none() {
            let candidates = [
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().map(|d| d.join("www"))),
                std::env::current_exe()
                    .ok()
                    .and_then(|p| p.parent().and_then(|d| d.parent()).map(|d| d.join("www"))),
                Some(PathBuf::from("dist")),
                Some(PathBuf::from("../dist")),
            ];
            for cand in candidates.into_iter().flatten() {
                if cand.join("index.html").exists() {
                    web_dir = Some(cand);
                    break;
                }
            }
        }

        if listen.is_none() && unix_socket.is_none() {
            listen = Some("127.0.0.1:8080".to_string());
        }

        Self {
            listen,
            unix_socket,
            data_dir,
            web_dir,
            base_path,
        }
    }
}

pub fn init_app(data_dir: PathBuf) -> eyre::Result<AppHandle> {
    let share_dirs = parse_share_dirs_from_env();
    let app = AppContext::new(data_dir, share_dirs).wrap_err("初始化 AppContext 失败")?;

    let bili_client = BiliClient::new(app.clone());
    let _ = app.bili_client.set(bili_client);

    let download_manager = DownloadManager::new(app.clone());
    let _ = app.download_manager.set(download_manager);

    telemetry::set_enabled(app.get_config().read().telemetry_enabled);
    logger::init(&app).wrap_err("初始化日志系统失败")?;

    let plugin_manager = PluginManager::new(&app).wrap_err("初始化插件管理器失败")?;
    let _ = app.plugin_manager.set(plugin_manager);

    if let Err(err) = app.get_download_manager().restore_download_tasks() {
        tracing::error!("启动时恢复下载任务失败: {err:?}");
    }

    fav_watcher::spawn(app.clone());
    watch_later_watcher::spawn(app.clone());
    telemetry::spawn(app.clone());

    Ok(app)
}

pub async fn run() -> eyre::Result<()> {
    install_custom_eyre_handler()?;
    let opts = ServerOptions::from_env_and_args();
    let app = init_app(opts.data_dir)?;
    let router = web::build_app(app, opts.web_dir.clone(), opts.base_path.clone());

    tracing::info!(
        listen = ?opts.listen,
        unix_socket = ?opts.unix_socket,
        web_dir = ?opts.web_dir,
        base_path = ?opts.base_path,
        "Web 服务启动"
    );

    let mut handles = Vec::new();

    if let Some(addr) = opts.listen {
        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .wrap_err(format!("绑定 TCP 地址 `{addr}` 失败"))?;
        let app_clone = router.clone();
        handles.push(tokio::spawn(async move {
            axum::serve(listener, app_clone)
                .with_graceful_shutdown(shutdown_signal())
                .await
                .wrap_err("TCP Web 服务异常退出")
        }));
    }

    #[cfg(unix)]
    if let Some(sock_path) = opts.unix_socket.clone() {
        use std::os::unix::fs::PermissionsExt;
        if let Some(parent) = sock_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if sock_path.exists() {
            let _ = std::fs::remove_file(&sock_path);
        }
        let listener = tokio::net::UnixListener::bind(&sock_path)
            .wrap_err(format!("绑定 Unix Socket `{}` 失败", sock_path.display()))?;
        std::fs::set_permissions(&sock_path, std::fs::Permissions::from_mode(0o666))
            .wrap_err("设置 Unix Socket 权限失败")?;

        let app_clone = router;
        let sock_cleanup = sock_path.clone();
        handles.push(tokio::spawn(async move {
            let res = axum::serve(listener, app_clone)
                .with_graceful_shutdown(shutdown_signal())
                .await
                .wrap_err("Unix Socket Web 服务异常退出");
            let _ = std::fs::remove_file(&sock_cleanup);
            res
        }));
    }

    #[cfg(not(unix))]
    if opts.unix_socket.is_some() {
        eyre::bail!("Windows 平台不支持 Unix Domain Socket 监听，请使用 --listen");
    }

    for handle in handles {
        handle.await??;
    }

    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = terminate => {},
    }
}

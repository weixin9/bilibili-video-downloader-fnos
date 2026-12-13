#[tokio::main]
async fn main() {
    if let Err(err) = bilibili_video_downloader_lib::run().await {
        eprintln!("Server exited with error: {err:?}");
        std::process::exit(1);
    }
}

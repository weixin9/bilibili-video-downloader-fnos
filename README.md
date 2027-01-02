# 📺 Bi视频下载器 (fnOS / 自托管 WebUI)

基于 **Axum + Vue 3** 开发的哔哩哔哩（bilibili / B站）自托管视频下载器，支持 **飞牛 fnOS 应用中心 / 手动 `.fpk` 安装** 与独立 Linux/桌面 Web 服务运行。所有视频、音频、封面、弹幕、字幕与 NFO 元数据均直接保存在服务端（NAS），支持通过 PC 或手机浏览器访问使用。

> 本项目基于开源原项目 [lanyeeee/bilibili-video-downloader](https://github.com/lanyeeee/bilibili-video-downloader) 二次开发，改造为单用户自托管 WebUI 与飞牛 fnOS 原生应用（包名：`bilibili-video-downloader`），感谢原作者的杰出工作！

**如果本项目对你有帮助，欢迎到 [GitHub 仓库](https://github.com/weixin9/bilibili-video-downloader-fnos) 点个 Star ⭐ 支持！**

---

## ✨ 主要特性

| 特性                    | 说明                                                                                                                                        |
| :---------------------- | :------------------------------------------------------------------------------------------------------------------------------------------ |
| 🖥️ **WebUI & 统一网关** | 基于 Axum + Vue 3 + Naive UI，支持独立 HTTP 监听与飞牛 fnOS 统一网关（Unix Socket + `/app/bilibili-video-downloader/`），无需额外暴露端口   |
| 📱 **PC & 移动端适配**  | PC 端支持鼠标拖拽框选、单击选择与右键批量菜单；手机端自动切换底部导航栏（「我的」内嵌页签与「设置」抽屉）及左封面右信息流的视频流卡片布局   |
| 🎞️ **已下载内容媒体库** | 内置媒体库与服务端目录浏览视图，支持在线播放视频/音频（倍速、连播、外挂字幕、快捷键）、下载到本地及永久删除，优先展示视频同名封面图         |
| 🔄 **自动监控追更**     | 支持对「收藏夹」与「稍后再看」开启定时监控，自动将新增视频加入下载队列，支持状态指示、基线初始化与手动立即检查                              |
| ⚡ **分片与并发控制**   | 支持多任务/多分片并发下载、断点续传、下载间隔限速、批量暂停/继续/重来/修改任务配置/删除                                                     |
| 📁 **目录与命名自定义** | 内置服务端目录选择器与快捷路径，支持 `bv号`、`标题`、`分P`、`发布时间`、`UP昵称` 等变量自由组合目录与文件名                                 |
| 🔍 **全能视频解析**     | 支持 `视频(av/bv)`、`番剧(ep/ss)`、`课程(ep/ss)`、`UP主空间投稿(uid)`、`收藏夹(fid)` 及对应 B 站链接自动识别                                |
| 👤 **账号数据集成**     | 支持 `Cookie (SESSDATA)` 与扫码登录；支持浏览、筛选和批量下载 `收藏夹`、`历史记录`、`稍后再看`、`追番追剧`                                  |
| 🎬 **高规格音视频下载** | **视频**支持普通/合集/分P/充电视频、番剧、课程；**编码**支持 `AVC`、`HEVC`、`AV1`；**画质**最高支持 `8K`、`杜比视界`、`HDR`、`AI修复` 等    |
| 🎵 **音频与媒体刮削**   | 支持 `Hi-Res 无损`、`杜比全景声`、`192K/132K/64K` 音频；支持原图封面、`srt` CC字幕、`xml/json/ass` 弹幕、章节/广告标记及 Emby 兼容 NFO 刮削 |
| 📡 **日志与插件系统**   | 支持实时日志检索、服务端历史日志文件下载；支持上传和管理服务端动态库插件（`.so`，实验性功能）                                               |

---

## 📦 在飞牛 fnOS 上使用

### 1. 安装方式

- **应用中心安装**：在飞牛 fnOS 应用中心搜索「Bi视频下载器」（包名 `bilibili-video-downloader`）一键安装。
- **手动安装 `.fpk`**：从本仓库 [Releases 页面](https://github.com/weixin9/bilibili-video-downloader-fnos/releases) 或 GitHub Actions 构建产物下载 `.fpk` 安装包，在飞牛「应用中心 → 手动安装应用」上传安装即可。

### 2. 访问与存储目录

- **访问入口**：安装启动后直接点击桌面图标，或通过统一网关路径 `/app/bilibili-video-downloader/` 访问。
- **默认下载目录**：已配置 fnOS `data-share`（`bilibili-video-downloader`）读写权限，首次启动默认下载到应用数据共享目录；也可在任务页的「下载目录 → 浏览」中切换为飞牛存储空间内的其他目录。
- **权限说明**：应用以 `package` 隔离身份运行，若选择自定义宿主机目录，请确保该目录已对应用授权读写权限。

---

## 🔌 插件系统（实验性）

- 后端提供进程内动态库插件系统（Linux 服务端为 `.so` 动态库），未对插件做沙箱隔离。
- 请勿运行来源不明的二进制插件文件；如有定制需求建议直接修改源码或自行审查代码后编译使用。
- 插件开发文档与示例见：[src-plugin/examples](src-plugin/examples)。

---

## 🛠️ 本地构建与打包

### 环境前提

- [Rust](https://www.rust-lang.org/tools/install)（Linux x86_64 目标构建 `.fpk` 需系统安装 `pkg-config`、`libssl-dev`、`curl`）
- [Node.js](https://nodejs.org/en)
- [pnpm](https://pnpm.io/installation)

### 1. 克隆仓库并安装依赖

```bash
git clone https://github.com/weixin9/bilibili-video-downloader-fnos.git
cd bilibili-video-downloader-fnos
pnpm install
```

### 2. 本地编译并运行 WebUI

```bash
pnpm build
cargo run --release --manifest-path src-server/Cargo.toml -- --listen 127.0.0.1:8080 --web-dir dist
```

可用启动参数与环境变量：

- `--listen <ADDR>` / `LISTEN_ADDR`：HTTP 监听地址（默认 `127.0.0.1:8080`）
- `--unix-socket <PATH>` / `UNIX_SOCKET`：监听 Unix Domain Socket（供 fnOS 统一网关使用）
- `--web-dir <DIR>` / `WEB_DIR`：前端静态资源目录（如 `dist`）
- `--data-dir <DIR>` / `APP_DATA_DIR`：配置、数据库、日志与插件持久化目录
- `--base-path <PREFIX>` / `APP_BASE_PATH`：反向代理路由前缀（如 `/app/bilibili-video-downloader`）

### 3. 打包飞牛 fnOS `.fpk` 与自动发版

推送代码到 `main` 分支（或推送 `v*` 标签 / 手动触发）后，仓库自带的 GitHub Actions 工作流 [build-fpk.yml](.github/workflows/build-fpk.yml) 会自动读取 [fnos/manifest](fnos/manifest) 中的 `version` 与 `changelog`，同时构建 `x86_64` 与 `arm64` 双架构 `.fpk` 安装包，并自动创建/更新对应的 GitHub Release（含 SHA256 校验文件）。

也可以在本地 Linux 环境下手动执行打包：

```bash
# 构建 x86_64 版 .fpk
bash scripts/package-fnos.sh x86_64

# 交叉构建 arm64 (aarch64) 版 .fpk（需安装 gcc-aarch64-linux-gnu、perl、make）
bash scripts/package-fnos.sh arm64
```

打包产物将输出到 `dist-fnos/out/`（如 `bilibili-video-downloader-v1.0.4-x86_64.fpk` 与 `bilibili-video-downloader-v1.0.4-arm64.fpk`）。若需为上架飞牛应用商店签名打包，请在 GitHub 仓库的 `Settings → Secrets and variables → Actions` 中配置 `FNOS_DEV_KEY`（`developer.key` 全文）与 `FNOS_DEV_CRT`（`developer.crt` 全文）。

---

## ⚠️ 免责声明

- 本工具仅作学习、研究、交流使用，使用本工具的用户应自行承担风险。
- 作者及维护者不对使用本工具导致的任何损失、法律纠纷或其他后果负责。
- 作者及维护者不对用户使用本工具的行为负责，包括但不限于用户违反法律法规或侵害第三方权益的行为。

---

## 🙏 致谢

- 特别感谢原项目：[https://github.com/lanyeeee/bilibili-video-downloader](https://github.com/lanyeeee/bilibili-video-downloader)（by [@lanyeeee](https://github.com/lanyeeee)）
- [bilibili-API-collect](https://github.com/SocialSisterYi/bilibili-API-collect)
- [FFmpeg](https://github.com/FFmpeg/FFmpeg)
- [danmu2ass](https://github.com/gwy15/danmu2ass)
- [BilibiliSponsorBlock](https://github.com/hanydd/BilibiliSponsorBlock)

# desk

Windows 桌面常驻玻璃看板。左栏放信息和插件，右栏是真桌面图标围栏。一只进程，Rust + Direct2D / DirectWrite 自绘，分层置底。

<p align="center">
  <img src="docs/screenshots/00-desktop.png" alt="夜间桌面上的 desk 看板" width="720" />
</p>

<p align="center">
  <img src="docs/screenshots/01-board.png" alt="desk 看板近景" width="320" />
  &nbsp;
  <img src="docs/screenshots/02-cmdk.png" alt="命令面板" width="320" />
</p>

日常入口是 `%LOCALAPPDATA%\desk\desk.exe`。看板始终可点。GitHub 或 Multica 连不上时，对应面板给出降级提示，围栏继续可用。

## 看板上有什么

出厂布局是「程序员」：

| 位置 | 内容 |
| -- | -- |
| 左栏 | GitHub（头像、墙钟、贡献热力、置顶仓、语言）、Token 胶囊（本机 Cursor 用量）、Multica 本地摘要、待办、每日一题 |
| 右栏 | 围栏：用户桌面 + 公共桌面的只读索引。分类、搜索、最近启动。 |
| 命令面板可打开 | QQ 音乐、系统资源、天气、股票、独立时钟、桌面整理 |

布局还有「极简」（时钟 + 围栏）、「仅围栏」，以及最多 3 个自存方案。方案同时记下插件开关和左栏顺序。

外观在命令面板里切：日间 / 夜间（记在本机，不跟随 Windows 深色模式），以及「壁纸着色」（按当前墙纸主色给玻璃一层淡 tint）。夜间玻璃更透，壁纸色会渗进板子。

## 怎么用

看板置底，普通 `Ctrl+K` 经常收不到，所以全局热键带 `Shift`。

| 快捷键 | 作用 |
| -- | -- |
| `Ctrl+Shift+K` / `Win+Shift+K` | 命令面板：插件开关、顺序、布局、外观、设置 |
| `Win+Shift+D` | 编辑模式：左栏插件可拖拽重排；点围栏图标是否启动程序 |
| `/` | 展开围栏搜索。点顶栏搜索图标效果相同 |

围栏手势：

| 动作 | 效果 |
| -- | -- |
| 按住图标拖到另一栏 | 改分类，落点高亮 |
| 点分类标题 | 整栏收起 / 展开，重启后保持 |
| 右键分类标题 → 高度 | 自动 / 1–5 行，超出可滚 |

设置只走命令面板 → **设置**：GitHub Token、Multica Token、3 个股票代码、天气城市。GitHub 也可以把已有的 `gh auth` 或环境变量收进设置。Multica Token 写在 `~/.multica/config.json`，与 Multica 共用。密钥留在本机。

QQ 音乐走系统媒体会话和多媒体键，点封面把播放器拉到前台。系统资源打开后显示内存 / CPU 环和占用靠前的应用。天气用 Open-Meteo。桌面整理把桌面上的 Word / Excel / PPT 收进 `桌面\整理\日期`。

## 桌面图标与数据

围栏只读桌面、监听变化。真桌面新建、改名、删除后，看板大约 1 秒内跟上。分类、排序、收起、行高记在 `fence.json`：删掉这份文件只会丢掉偏好，文件还在原来的位置。

运行期间 desk 会把 Windows 桌面图标藏起来，改由看板呈现。正常关窗后图标回来。被强杀或崩溃后图标可能仍藏着，这时用围栏顶栏的恢复按钮，或在命令面板搜「桌面图标」。

数据目录是 `%LOCALAPPDATA%\desk\`：

| 路径 | 用途 |
| -- | -- |
| `github.json` | GitHub token |
| `plugins.json` | 布局、禁用列表、方案 |
| `fence.json` | 围栏偏好（只有元数据） |
| `reminders.json` | 待办 |
| `plugin-data\<id>\` | 天气城市、股票代码等插件配置 |
| `icons\` | 图标缓存，删了会重新抽取 |
| `cache\` | 面板数据缓存 |

早期版本曾把桌面文件搬进 `vault\`，这条路径已经停用，文件已回到真桌面。`vault.json.migrated` 和 `vault.json.bak-*` 是那次操作的回滚依据，保留即可。

## 资源占用

2026-12-20 起，常驻壳从 Tauri 2 + WebView2 + React 换成现在这只进程。下面是本机 Windows 10、20 逻辑核的空闲采样。CPU 用单核百分比；任务管理器里的整机数字大约是单核 ÷ 20。WebView 一行是 `desk.exe` 加上全部 `msedgewebview2.exe`。

| 壳 | 进程 | 工作集 | 专用内存 | 空闲 CPU（单核 / 整机） |
| -- | -- | -- | -- | -- |
| WebView（12-20） | 7 | ~448 MB | ~347 MB | 8.2% / 0.41% |
| 现在（12-21，系统资源 1 秒刷新） | 1 | ~72 MB | ~81 MB | 5.0–5.5% / 0.25% |

内存大约降到原来的六分之一。CPU 降到单核约 5%。设计预算是默认布局空闲单核 0.82%、专用内存 ≤ 40 MB。上表「现在」这一行测的是系统资源面板打开、每秒刷新的日常状态。

## 开发

需要 Windows 10/11 和 Rust stable。闸是库测试：

```bash
cargo test --manifest-path native/Cargo.toml --lib
```

```bash
cargo run --manifest-path native/Cargo.toml --release
cargo build --manifest-path native/Cargo.toml --release
```

构建产物是 `native/target/release/desk-native.exe`。要和正在运行的日常 `desk.exe` 并排对照时：

```bash
cargo run --manifest-path native/Cargo.toml --release -- --compare
```

`--compare` 使用独立 mutex，日常看板继续开着。

加一个内置面板：在 `native/src/plugin/catalog.rs` 登记，绘制放在 `native/src/host/board/`。

## License

MIT

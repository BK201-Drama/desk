# desk

Windows 常驻底栏：GitHub 贡献、本地看板、待办、音乐、**真桌面**图标围栏，收进一块玻璃板。

单一 `desk.exe`：Rust + Direct2D / DirectWrite，分层置底。无 Chromium / WebView2。夜间玻璃更透，壁纸色会渗进板子。

<p align="center">
  <img src="docs/screenshots/00-desktop.png" alt="desk on desktop (night)" width="720" />
</p>

<p align="center">
  <img src="docs/screenshots/01-board.png" alt="desk board night" width="320" />
  &nbsp;
  <img src="docs/screenshots/02-cmdk.png" alt="command palette night" width="320" />
</p>

## 看板

| | |
| -- | -- |
| 围栏 | 真桌面只读索引 + 监听（用户 + 公共桌面是唯一真相源，**不搬文件**）。分类、搜索、最近启动；图标拖到别的分类。手势见下。 |
| 面板 | GitHub 贡献热力 / 置顶仓 / 语言（token 只存本机）；Multica 本地摘要（要本机 Multica 在跑）；待办；QQ 音乐（系统媒体会话 + 多媒体键，点封面拉前台） |
| 可选 | 系统资源（内存/CPU 环 + Top 应用）、天气（Open-Meteo）、桌面整理（Word/Excel/PPT 收进 `桌面\整理\日期`）——默认关，命令面板打开 |
| 布局 | 程序员 / 极简 / 仅围栏 / 方案：启停 + **顺序** |
| 外观 | 日间 / 夜间（本机偏好，不跟 Windows 深色模式）；「壁纸着色」按墙纸主色给玻璃淡 tint，与日夜间正交 |

连不上 Multica / GitHub 时对应面板降级提示，围栏不受影响。desk 是本机窗，不适合 Docker。

## 操作

置底时普通 `Ctrl+K` 常收不到，所以热键带 `Shift`。看板**始终可点**，没有鼠标穿透。`Win+Shift+D` 只闸两件事：左栏插件能否拖拽重排、点围栏图标会不会启动；**拖图标改分类不需要它**。

| 快捷键 | |
| -- | -- |
| `Ctrl+Shift+K` / `Win+Shift+K` | 命令面板（插件开关、顺序 ↑↓、夜间 / 壁纸着色、**设置**） |
| `Win+Shift+D` | 编辑模式 |
| `/` | 展开围栏搜索（点顶栏搜索图标同效） |

围栏（无需热键）：

| 动作 | |
| -- | -- |
| 按住图标拖到另一栏 | 改分类，落点高亮 |
| 点分类标题 | 整栏收起 / 展开（重启后保持） |
| 右键分类标题 → 高度 | 自动 / 1–5 行（超出可滚） |

设置（GitHub / Multica Token、3 个股票代码、天气城市）只走命令面板 → **设置**。GitHub 可把已有 `gh auth` / 环境变量「收进设置」写入 `github.json`；Multica Token 写入 `~/.multica/config.json`（与 Multica 共用）。敏感信息不上仓库。

## 相对 WebView

2026-12-20 起常驻壳从 **Tauri 2 + WebView2 + React** 换成上面这只进程。口径：本机 Windows 10、20 逻辑核；CPU 用**单核百分比**（任务管理器「整机」≈ 单核 ÷ 20）。WebView 一行是 `desk.exe` + 全部 `msedgewebview2.exe`。

| | 进程 | 工作集 | 专用 | 空闲 CPU（单核 / 整机） |
| -- | -- | -- | -- | -- |
| WebView 现网（12-20，空闲 ~5s） | 7 | ~448 MB | ~347 MB | 8.2% / 0.41% |
| 原生现网（12-21，系统资源 1s） | **1** | **~72 MB** | **~81 MB** | 5.0–5.5% / 0.25% |

内存大约六分之一，进程组没了。CPU 降了一截，**没打到预算**（默认布局空闲 0.82% 单核、专用 ≤40 MB）。贴屏 `present` ~1ms，不是大头；现网 5% 来自系统资源**每秒仍在画**——整数 CPU% 和 28 点火花窗口几乎每拍都变，skip-equal 拦不住。

普查曾经才是税：sysinfo `with_cpu()` 会对每个 PID `OpenProcess` + `GetProcessTimes`（10s 一轮约 2.6% 单核）。现网改成一次 `NtQuerySystemInformation` 缓冲（WorkingSet + Kernel/User 时间差，跳过 PID 0 Idle）。30s 节流能到 1.0–1.4%，环钝，否决当日常。出厂 **1s**（3s 也不够跟手）。火花 3s 分频试过，空闲 CPU 没有稳定下降，已撤回。

壳上还留着的：壁纸裁切预糊（换壁纸才重算，不整窗实时高斯）；烘焙后丢掉 CPU 侧 RGBA；围栏图标上传 GPU 后丢掉 CPU 副本；DirectWrite 文本 LRU 512；只重画脏盒，显示值不变不 `BeginDraw`（钟比到 `HH:MM`+日期；系统资源比四舍五入后的环/文案/火花）；墙钟 / 置底 / 音乐出厂 15s；网络插件 5min 且错开。

再压 CPU：把采样和「是否 dirty」拆开；正式包（不要 `--compare`）PROFILE 壳基线（图标 drain、围栏 watch、zorder）。

## 落盘

| 路径 | |
| -- | -- |
| `%LOCALAPPDATA%\desk\github.json` | GitHub token |
| `~/.multica/config.json` | Multica 自身配置（desk 只读） |
| `%LOCALAPPDATA%\desk\plugins.json` | 布局与禁用列表 |
| `%LOCALAPPDATA%\desk\fence.json` | 围栏归属、排序、收起、行高（**只有元数据**；删了丢偏好，永不丢文件） |
| `%LOCALAPPDATA%\desk\icons\` | 图标缓存 PNG，删了会重抽 |
| `%LOCALAPPDATA%\desk\reminders.json` | 待办 |
| `%LOCALAPPDATA%\desk\plugins\<id>\` | 插件本地配置（天气城市、股票代码等） |

运行时会置 `HideIcons = 1`，桌面改由看板呈现。这个状态**绑进程**：正常退出（托盘 / 关窗）自动恢复；卸载删掉该注册表值。被强杀 / 崩溃后图标可能不回来，命令面板搜**桌面图标**一键救回。真桌面新建 / 改名 / 删除，看板约 1 秒内跟上。

早期版本曾把桌面文件搬进 `%LOCALAPPDATA%\desk\vault\`，已废弃，文件已搬回真桌面。`vault/` 为空；`vault.json.migrated` 和 `vault.json.bak-*` 是那次不可逆操作的回滚依据，**别删**。

## 开发

Windows 10/11，Rust stable。闸：`cargo test --manifest-path native/Cargo.toml --lib`。

```bash
cargo run --manifest-path native/Cargo.toml --release
cargo build --manifest-path native/Cargo.toml --release   # 产物 native/target/release/desk-native.exe
cargo run --manifest-path native/Cargo.toml --release -- --compare   # 对照现网；独立 mutex，不替换日常 desk.exe
```

加内置面板：在 `native/src/plugin/catalog.rs` 登记，绘制走 `native/src/host/board.rs`。不要再引入 WebView。

## License

MIT

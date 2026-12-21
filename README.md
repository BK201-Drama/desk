# desk

Windows 桌面玻璃看板 —— 把常用信息与桌面图标收进一块常驻底栏。

用 **Rust + Direct2D** 做透明置底窗口：GitHub 贡献、本地 Multica 看板、待办、QQ 音乐卡片，以及**真桌面**图标围栏。面板可热插拔，布局可一键切换；支持**日间 / 夜间**外观（夜间玻璃更透，壁纸色会渗进板子）。无 Chromium / WebView2。

<p align="center">
  <img src="docs/screenshots/00-desktop.png" alt="desk on desktop (night)" width="720" />
</p>

<p align="center">
  <img src="docs/screenshots/01-board.png" alt="desk board night" width="320" />
  &nbsp;
  <img src="docs/screenshots/02-cmdk.png" alt="command palette night" width="320" />
</p>

## 功能

- **围栏**：真桌面图标**原地不动**，desk 只读索引 + 监听变化；分类展示、搜索、最近启动，图标可拖到别的分类，分类可点标题收起、可右键调高度
- **GitHub**：贡献热力、置顶仓库、语言占比（token 只存本机）
- **Multica**：读本地看板摘要（需本机 Multica 在跑）
- **待办**：轻量提醒列表
- **QQ 音乐**：系统媒体会话 + 多媒体键播控；点封面拉前台
- **系统资源**：内存/CPU 环 + Top 应用（默认关，命令面板启用）
- **壁纸着色**：命令面板「外观 → 壁纸着色」；开启后按当前墙纸主色给玻璃上淡 tint（与日/夜间正交）
- **天气**：Open-Meteo 一行简报，可改城市（默认关）
- **桌面整理**：桌面上的 Word/Excel/PPT 一键收进「桌面\整理\日期」（默认关；悬停可看清单）
- **布局预设**：程序员 / 极简 / 仅围栏 / 方案（启停 + **顺序**）
- **日间 / 夜间**：命令面板「外观 → 夜间模式」开关；偏好记在本机，不跟随 Windows 深色模式
- **命令面板**：全局快捷键打开；插件与夜间模式用 switch；↑↓ 调插件顺序；编辑态可拖拽左栏
- **设置中心**：命令面板「设置」—— GitHub / Multica Token、3 个股票代码、天气城市

## 从 WebView 优化到现在

2026-12-20 起把常驻壳从 **Tauri 2 + WebView2 + React** 换成 **单一 `desk.exe`：Rust + Direct2D/DirectWrite + 壁纸预糊**。下面是本机实测（Windows 10，20 逻辑核）。CPU 用**单核百分比**（任务管理器「整机」大约是单核 ÷ 20）。WebView 一档是 `desk.exe` + 全部 `msedgewebview2.exe` 之和；原生一档是一只进程。

| | WebView 现网（12-20，空闲 ~5s） | 原生正式包（12-21，系统资源 1s，空闲两段 15s） |
|--|--|--|
| 进程 | 7 | **1** |
| 工作集 | ~448 MB | **~72 MB** |
| 专用内存 | ~347 MB | **~81 MB** |
| 空闲 CPU | 单核 ~8.2%（整机 ~0.41%） | 单核 ~5.0–5.5%（整机 ~0.25%） |

内存大约是原来的 **1/6**，进程组没了。CPU 相对 WebView 降了一截，但还没打到设计预算（默认布局空闲单核 **0.82%**、专用 **≤40 MB**）。现在 5% 单核的大头是系统资源 **每秒采样仍在画**，不是贴屏本身（present 约 1ms）。

中间几档（同一口径，便于对照）：

| 档 | 单核 CPU | 说明 |
|--|--|--|
| WebView 现网 | ~8.2% | Chromium renderer 约占 5.7% |
| 原生 + 10s 逐 PID `GetProcessTimes` | ~2.6% | 普查税，不是画两个环 |
| 原生 + 30s 普查节流 | ~1.0–1.4% | 环会钝，已否决当日常 |
| 原生 + 一次 `NtQuerySystemInformation`、系统资源 1s（现网） | ~5.0–5.5% | 普查便宜了，1s 刷新把画又带上来 |

做过的、还留着的：

- 去掉 WebView2 / React；Direct2D 分层窗 + 壁纸裁切预糊（换壁纸才重算，不整窗实时高斯）
- 玻璃烘焙后丢掉 CPU 侧 RGBA；围栏图标上传 GPU 后丢掉 CPU 副本；DirectWrite 文本 LRU 512
- dirty-partial：只重画脏盒；显示值不变不 `BeginDraw`（墙钟比到分钟，系统资源比四舍五入后的环/文案/火花）
- 墙钟 / 置底 / 音乐出厂 15s；网络插件 5min 且错开
- 进程切片改为一次 `NtQuerySystemInformation` 缓冲（WorkingSet + Kernel/User 时间差），不再对每个 PID `OpenProcess` + `GetProcessTimes`
- 系统资源出厂 **1s**（人审：3s/30s 都不够跟手）。火花 3s 分频试过，空闲 CPU 没有稳定下降，已撤回

还没做（要再压 CPU 才值得开的下一刀）：系统资源采样与「是否 dirty」解耦，避免整数 CPU% 每秒必画；正式包（不要 `--compare`）PROFILE 壳基线（图标 drain、围栏 watch、zorder）。

闸：`cargo test --manifest-path native/Cargo.toml --lib`。

## 环境

- Windows 10/11
- Rust（stable）

## 开发

```bash
cargo run --manifest-path native/Cargo.toml --release
```

对照现网（若本机还有旧 `desk.exe`）：

```bash
cargo run --manifest-path native/Cargo.toml --release -- --compare
```

## 构建

```bash
cargo build --manifest-path native/Cargo.toml --release
```

产物：`native/target/release/desk-native.exe`。

```bash
cargo test --manifest-path native/Cargo.toml --lib
```

## 快捷键

| 快捷键                         | 作用                                                                                       |
| ------------------------------ | ------------------------------------------------------------------------------------------ |
| `Ctrl+Shift+K` / `Win+Shift+K` | 命令面板                                                                                   |
| `Win+Shift+D`                  | 编辑模式 —— **用于左栏插件拖拽重排**；对围栏只剩「点图标是否启动」一道闸，拖拽图标不需要它 |
| `/`                            | 展开围栏搜索并聚焦（点顶栏搜索图标同效）                                                   |

desk 置底时普通 `Ctrl+K` 常收不到，所以用带 `Shift` 的全局热键。

**围栏的三个鼠标动作**（不需要任何热键）：

| 动作                | 效果                            |
| ------------------- | ------------------------------- |
| 按住图标拖到另一栏  | 改分类，落点会高亮              |
| 点分类标题          | 整栏收起 / 展开（重启后保持）   |
| 右键分类标题 → 高度 | 自动 / 1–5 行（内容超出可滚动） |

看板**始终可点击** —— 没有「鼠标穿透」状态；编辑模式的主用途是左栏插件重排，对围栏只决定点图标开不开程序。

## 插件

看板由插件填充左右栏与 overlay。

**加一个内置面板：** 在 `native/src/plugin/catalog.rs` 登记，绘制走 `native/src/host/board.rs`。不要再引入 WebView。

**用户插件目录：** `%LOCALAPPDATA%\desk\plugins\<id>\`

```
manifest.json
panel.js      # ESM：export default { mount, unmount? }
panel.css     # 可选
```

启用列表：`%LOCALAPPDATA%\desk\plugins.json`。

> 插件等于本机代码，不要加载不可信目录。

## 配置与隐私

**产品入口**：命令面板（`Ctrl+Shift+K`）→ **设置**。同事在此配置 GitHub Token、Multica Token、3 个股票代码、天气城市。GitHub 可把现有 `gh auth`/环境变量 Token「收进设置」写入 `github.json`；Multica Token 写入 `~/.multica/config.json`（与 Multica 共用）。

敏感信息**不会**进仓库。落盘是实现细节（一般不必手改）：

| 文件 / 路径                          | 用途                                                 |
| ------------------------------------ | ---------------------------------------------------- |
| `%LOCALAPPDATA%\desk\github.json`    | GitHub token（也可 `gh auth` / 环境变量）            |
| `~/.multica/config.json`             | Multica 自身配置（desk 只读）                        |
| `%LOCALAPPDATA%\desk\plugins.json`   | 布局与禁用列表                                       |
| `%LOCALAPPDATA%\desk\fence.json`     | 围栏归属、排序与显示偏好（**只有元数据，不含文件**） |
| `%LOCALAPPDATA%\desk\icons\`         | 图标缓存（PNG，删了会自动重抽）                      |
| `%LOCALAPPDATA%\desk\reminders.json` | 待办                                                 |
| `%LOCALAPPDATA%\desk\plugins\<id>\`  | 插件本地配置（天气城市、股票代码等）                 |

## 围栏与系统状态

围栏**不搬动任何文件**。桌面（用户 + 公共）是唯一真相源，desk 只读它、并监听它的变化：
真桌面新建 / 改名 / 删除，看板 1 秒内跟着变。图标属于哪个分类、分类是否收起、几行高，
全部记在 `fence.json`；删掉它只会丢偏好，**永远不会丢文件**。

desk 运行期间会置 `HideIcons = 1` 收起 Windows 桌面图标（桌面改由看板呈现），
这个状态**绑进程**：

- 正常退出（托盘退出 / 关窗）→ 自动恢复
- 卸载 → 删除该注册表值，回到「从未设置过」的出厂状态
- 被强杀 / 崩溃 → 桌面图标可能留着不收，命令面板（`Ctrl+Shift+K`）搜**桌面图标**可一键救回

> 历史：早期版本会把桌面文件搬进 `%LOCALAPPDATA%\desk\vault\`。这个模型已经废弃，
> 34 个文件已全部搬回真桌面。`vault/` 现在是空的，`vault.json.migrated` 是迁移前的原始账本
> （改名保留），旁边还有几个 `vault.json.bak-*` 备份 —— **都别删**，它们是那次不可逆操作的唯一回滚依据。

## 说明

- desk 是本机桌面窗，不是服务，不适合 Docker 跑
- Multica / GitHub 连不上时对应面板会降级提示，不影响围栏

## License

MIT

# desk

Windows 桌面常驻玻璃看板。左栏放信息和插件，右栏是真桌面图标围栏。

<p align="center">
  <img src="docs/screenshots/00-desktop.png" alt="夜间桌面上的 desk 看板" width="720" />
</p>

<p align="center">
  <img src="docs/screenshots/01-board.png" alt="desk 看板近景" width="320" />
  &nbsp;
  <img src="docs/screenshots/02-cmdk.png" alt="命令面板" width="320" />
</p>

## 产品呈现

左栏默认是 GitHub（墙钟、贡献热力、置顶仓、语言）、Token 胶囊、Multica 摘要、待办、每日一题。右栏是围栏：桌面图标按分类排开，可搜索、可看最近启动。

命令面板可切换布局（程序员 / 极简 / 仅围栏）、开关插件、切日间夜间和壁纸着色。夜间玻璃更透，壁纸色会渗进板子。

## 这次优化

2026-12-20 起，常驻壳从 Tauri 2 + WebView2 + React 换成单一进程：Rust + Direct2D / DirectWrite 自绘。

本机 Windows 10、20 逻辑核，空闲采样。CPU 用单核百分比；任务管理器整机数字大约是单核 ÷ 20。WebView 一行含全部 `msedgewebview2.exe`。

| 壳 | 进程 | 工作集 | 专用内存 | 空闲 CPU（单核 / 整机） |
| -- | -- | -- | -- | -- |
| WebView（12-20） | 7 | ~448 MB | ~347 MB | 8.2% / 0.41% |
| 现在（12-21） | 1 | ~72 MB | ~81 MB | 5.0–5.5% / 0.25% |

内存大约降到原来的六分之一。上表「现在」测的是系统资源面板打开、每秒刷新的日常状态。

## 产品接入

1. 运行 `%LOCALAPPDATA%\desk\desk.exe`。
2. `Ctrl+Shift+K` 或 `Win+Shift+K` 打开命令面板，进入 **设置**。
3. 填 GitHub Token。也可先登录 `gh`，再在设置里把现有 Token 收进来。
4. 若要用 Multica 面板，先在本机跑起 Multica，再在设置里填 Token。

股票代码、天气城市也在同一页设置里。密钥留在本机。

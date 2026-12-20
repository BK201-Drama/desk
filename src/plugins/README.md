# Bundled 插件

## 加一个插件

1. 复制 `_template/` → `plugins/<id>/`（目录名 = `manifest.id`）
2. 改 `manifest.json`，在同目录写完 UI / hook / model / css
3. 若需本机能力：Rust command + `host/api.ts` `PERM_COMMANDS`
4. 布局启用
5. （可选）产品化配置：同目录加 `settings.ts` 导出 `settingsContribution`，并在 `src/app/settings/registry.ts` 注册一行

**不必改** `plugins/index.ts`（`import.meta.glob` 自动发现）。`_` 前缀目录不加载。

## 设置中心

- 声明：`plugins/<id>/settings.ts`（字段 get/set；secret 不回显）
- 注册：`src/app/settings/registry.ts`（host **不能** import plugins，故注册表在 app）
- IO 工具：`src/host/settings/io.ts`（storage / github_set_token 等）
- 入口：命令面板「设置」；面板可 `shell.openSettings(pluginId)`

## 约定

| 做                               | 不做                                          |
| -------------------------------- | --------------------------------------------- |
| 一切放在 `plugins/<id>/`         | 再建 `domain/` / `application/` / `features/` |
| 跨插件工具放 `src/lib/`          | `window.__desk*` 暗桥                         |
| 跨面板动作用 `DeskShellProvider` | 宿主 import 面板内部实现                      |
| 配置声明跟插件走                 | 仓库级大 JSON 抄齐所有默认值                  |

## 架构

见 `opc-doc/products/009-desk/specs/2026-08-29-l3-thin-host.md`。

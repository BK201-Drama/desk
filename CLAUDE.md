# 工具

架构门禁是 `desk-native` 的库测试，不是 WebView / Playwright。

- `npm run arch` / `cargo test --manifest-path native/Cargo.toml --lib`
- `npm run gate`：跑 `GATE.md` 里的 architecture + acceptance
- 对话结束钩子跑 `node scripts/run-gate.mjs --arch-only`

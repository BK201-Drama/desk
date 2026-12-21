# 工具

- `cargo test --manifest-path native/Cargo.toml --lib`：原生壳库测试。
- `npm run gate`：按 `GATE.md` 跑 architecture 再跑 acceptance。
- 对话结束时，工作区钩子会跑 `node scripts/run-gate.mjs --arch-only`。

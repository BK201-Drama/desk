---
status: approved
acceptance:
  - cargo test --manifest-path native/Cargo.toml --lib
architecture:
  - cargo test --manifest-path native/Cargo.toml --lib
max_attempts: 3
attempts: 1
---

# 检查命令

原生壳是唯一入口。架构门和验收都是 `desk-native` 的库测试。

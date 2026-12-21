# UX 像素金标（master `desk.exe`）

金标图由正在运行的 **master 现网 `desk.exe`** PrintWindow 采出，不是手绘、也不是 JSON 契约。

```
cargo run --release --bin ux-pixel -- capture-gold   # 从 desk.exe 采 board / cmdk / settings
cargo run --release --bin ux-pixel -- dump           # 原生 compose 三张
cargo run --release --bin ux-pixel -- check          # 16×16 瓷砖 MAE，报告 target/ux-pixel.report.json
```

重录金标必须对着现网 `desk.exe`。原生对不上就改原生，不要改金标。

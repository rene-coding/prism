# prism

A cross-platform terminal UI system monitor written in Rust. A learning project to get familiar with Rust before tackling embedded SDK work — the "prism" name comes from splitting one machine into multiple live views (CPU, memory, processes).

Built with [`ratatui`](https://github.com/ratatui-org/ratatui) for the TUI layer and [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) for cross-platform system stats.

## Roadmap

This is the source of truth for what's pending. Tick items off as they're done and committed.

### Phase 1 — Foundation
- [ ] Initialize cargo project (`cargo init --bin`)
- [ ] Add dependencies: `ratatui`, `crossterm`, `sysinfo`
- [ ] Enter/exit alternate screen cleanly (raw mode on, restored on quit)
- [ ] Render a minimal frame with a `prism` title bar; quit on `q` or `Esc`

### Phase 2 — Live data
- [ ] Refresh loop driven by a tick interval (~250 ms)
- [ ] CPU widget: overall usage gauge
- [ ] CPU widget: per-core breakdown
- [ ] Memory widget: used / total with a gauge

### Phase 3 — Processes
- [ ] Process list table: PID, name, CPU %, memory
- [ ] Scroll with arrow keys / `j`/`k`
- [ ] Sort toggle by CPU or memory (press `s`)

### Phase 4 — Layout (the "prism" idea)
- [ ] Multi-pane layout: CPU top-left, memory top-right, processes bottom
- [ ] Resize-aware: layout adapts to terminal size
- [ ] Tab/focus to switch which pane is "active"

### Phase 5 — Polish
- [ ] Help overlay (press `?`)
- [ ] Color theming
- [ ] CLI args (refresh rate, starting view) via `clap`
- [ ] Unit tests for non-UI logic (sorting, formatting)
- [ ] CI: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`

## Running

Once Phase 1 is complete:

```
cargo run --release
```

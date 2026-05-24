# prism

A cross-platform terminal UI system monitor written in Rust. A learning project to get familiar with Rust before tackling embedded SDK work — the "prism" name comes from splitting one machine into multiple live views (CPU, memory, processes).

Built with [`ratatui`](https://github.com/ratatui-org/ratatui) for the TUI layer and [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) for cross-platform system stats.

![prism running on macOS](screenshot.png)

## Roadmap

This is the source of truth for what's pending. Tick items off as they're done and committed.

### Phase 1 — Foundation
- [x] Initialize cargo project (`cargo init --bin`)
- [x] Add dependencies: `ratatui`, `crossterm`, `sysinfo`
- [x] Enter/exit alternate screen cleanly (raw mode on, restored on quit)
- [x] Render a minimal frame with a `prism` title bar; quit on `q` or `Esc`

### Phase 2 — Live data
- [x] Refresh loop driven by a tick interval (500 ms)
- [x] CPU widget: overall usage gauge
- [x] CPU widget: per-core breakdown
- [x] Memory widget: used / total with a gauge

### Phase 3 — Processes
- [x] Process list table: PID, name, CPU %, memory
- [x] Scroll with arrow keys / `j`/`k`
- [x] Sort toggle by CPU or memory (press `s`)

### Phase 4 — Layout (the "prism" idea)
- [x] Multi-pane layout: CPU top-left, memory top-right, processes bottom
- [x] Resize-aware: layout adapts to terminal size
- [x] Tab/focus to switch which pane is "active"

### Phase 5 — Polish
- [x] Help overlay (press `?`)
- [x] Color theming
- [x] CLI args (refresh rate, starting view) via `clap`
- [x] Unit tests for non-UI logic (sorting, formatting)
- [x] CI: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`

### Phase 6 — GPU monitoring
GPU stats are not in `sysinfo`, and there is no single cross-platform crate, so this is a per-platform job behind a common abstraction.

- [ ] `GpuBackend` trait + a `NoGpu` stub that always reports "unavailable"
- [ ] Wire the active backend into `App` and render it in the layout
- [x] macOS backend via `ioreg` (parses `IOAccelerator` PerformanceStatistics for real-time `Device Utilization %`, no sudo required)
- [x] NVIDIA backend behind `--features gpu-nvidia` via `nvml-wrapper` (utilization, VRAM, per-process GPU%)
- [x] Trait extended with `processes()` so per-process GPU% can flow into the table when the backend supports it
- [x] CI builds with `gpu-nvidia` feature too (compile-check only; no NVIDIA hardware in runners)

## Running

```
cargo run --release
```

Options:

```
cargo run --release -- --refresh-ms 1000 --sort memory --focus cpu
```

Key bindings:

| Key | Action |
|---|---|
| `q` | Quit |
| `Esc` | Close help / quit |
| `?` | Toggle help overlay |
| `Tab` | Switch focused pane |
| `j` / `Down` | Next process |
| `k` / `Up` | Previous process |
| `s` | Toggle sort (CPU / Memory) |

## Testing the GPU widget

The macOS GPU backend is idle most of the time, so to confirm it's actually reading utilization, drive the GPU with a known workload and watch the bar move:

- WebGL aquarium: <https://webglsamples.org/aquarium/aquarium.html> — crank the fish count to 30k for a strong, steady load (the screenshot above was taken at ~63% GPU with this running).
- `ffmpeg` hardware encode: `ffmpeg -f lavfi -i testsrc=duration=60:size=4096x2160:rate=60 -c:v h264_videotoolbox -b:v 50M -f null -`
- Cross-check against the system reading with `sudo powermetrics --samplers gpu_power -i 1000` or Activity Monitor → Window → GPU History.

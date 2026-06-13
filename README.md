# prism

[![Version](https://img.shields.io/github/v/release/rene-coding/prism?display_name=tag&label=Version)](https://github.com/rene-coding/prism/releases)
[![Build Status](https://github.com/rene-coding/prism/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/rene-coding/prism/actions/workflows/ci.yml)
[![Coverage](https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fraw.githubusercontent.com%2Frene-coding%2Fprism%2Fmain%2Fcoverage.json&query=%24.coverage&label=Coverage)](https://github.com/rene-coding/prism/blob/main/coverage.json)

A cross-platform terminal UI system monitor written in Rust. A learning project to get familiar with Rust before tackling embedded SDK work — the "prism" name comes from splitting one machine into multiple live views (CPU, memory, processes).

Built with [`ratatui`](https://github.com/ratatui-org/ratatui) for the TUI layer and [`sysinfo`](https://github.com/GuillaumeGomez/sysinfo) for cross-platform system stats.

![prism running on macOS](screenshot.png)

## Install

Prebuilt binaries are published on the [Releases page](https://github.com/rene-coding/prism/releases) for macOS (Apple Silicon and Intel), Linux (x86_64 and aarch64), and Windows. No Rust toolchain required.

**macOS / Linux:**

```
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/rene-coding/prism/releases/latest/download/prism-installer.sh | sh
```

**Windows (PowerShell):**

```
powershell -ExecutionPolicy ByPass -c "irm https://github.com/rene-coding/prism/releases/latest/download/prism-installer.ps1 | iex"
```

Or grab a tarball/zip from the Releases page directly and drop the `prism` binary somewhere on `PATH`.

> On macOS, downloaded binaries may be quarantined by Gatekeeper. If `prism` won't launch, run `xattr -d com.apple.quarantine $(which prism)` once.

## Building from source

Only needed if you're hacking on prism or want to build for a target not in the release matrix.

### 1. Install Rust via Homebrew (macOS)

```
brew install rustup
```

The `rustup` formula is keg-only, so its binaries (`cargo`, `rustc`, `rustfmt`, `clippy`) install to `/opt/homebrew/opt/rustup/bin/` rather than the usual `/opt/homebrew/bin/`. The first time you invoke `cargo` or `rustup`, the stable toolchain installs on demand.

> On Linux/Windows, use the official installer at <https://rustup.rs> instead — the rest of this guide assumes `cargo` and `rustc` are reachable on `PATH` after that step.

### 2. Make `cargo` reachable

Pick one of these. They're equivalent in effect; option B keeps your global `PATH` clean.

**Option A — add to `PATH`** (brew's own recommendation):

```
echo 'export PATH="/opt/homebrew/opt/rustup/bin:$PATH"' >> ~/.zshrc
source ~/.zshrc
```

**Option B — alias `cargo`** (cargo-only scope, with subprocess support):

```
cat >> ~/.zshrc <<'EOF'
cargo() { PATH="/opt/homebrew/opt/rustup/bin:$PATH" command cargo "$@"; }
EOF
source ~/.zshrc
```

This is a shell function rather than a plain `alias cargo=...` because cargo spawns `rustc` (and `rustfmt`, `clippy`) as subprocesses, and subprocess lookup uses `PATH` directly — shell aliases don't propagate. The function prepends `PATH` for the duration of each `cargo` invocation so the toolchain resolves correctly without polluting the rest of the shell.

### 3. Clone and build

```
git clone <repo-url> prism
cd prism
cargo build --release
cargo run --release
```

For the NVIDIA backend (Linux/Windows hosts with the NVIDIA driver installed):

```
cargo build --release --features gpu-nvidia
```

## Cutting a release

Releases are built by [`dist`](https://opensource.axo.dev/cargo-dist/) on tag pushes. To ship a new version, bump the version in `Cargo.toml`, commit, then push a matching tag:

```
git tag v0.1.0
git push origin v0.1.0
```

The `Release` workflow then cross-builds for all configured targets, uploads tarballs/zips and SHA256 checksums to a GitHub Release, and publishes the shell/PowerShell installer scripts. Targets and build options live in `dist-workspace.toml`; regenerate `.github/workflows/release.yml` with `dist generate` after editing.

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
| `Esc` | Close modal / quit |
| `?` | Toggle help overlay |
| `Tab` | Switch focused pane |
| `j` / `Down` | Next process |
| `k` / `Up` | Previous process |
| `s` | Toggle sort (CPU / Memory) |
| `K` | Kill selected process (SIGTERM, with confirm) |

## Testing the GPU widget

The macOS GPU backend is idle most of the time, so to confirm it's actually reading utilization, drive the GPU with a known workload and watch the bar move:

- WebGL aquarium: <https://webglsamples.org/aquarium/aquarium.html> — crank the fish count to 30k for a strong, steady load (the screenshot above was taken at ~63% GPU with this running).
- `ffmpeg` hardware encode: `ffmpeg -f lavfi -i testsrc=duration=60:size=4096x2160:rate=60 -c:v h264_videotoolbox -b:v 50M -f null -`
- Cross-check against the system reading with `sudo powermetrics --samplers gpu_power -i 1000` or Activity Monitor → Window → GPU History.

## License

Licensed under the [MIT License](LICENSE). You may use, copy, modify, and distribute this project, including commercially, as long as the copyright notice and license text are included with copies or substantial portions of the software.

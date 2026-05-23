use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::widgets::{Block, Borders, Gauge};
use ratatui::{DefaultTerminal, Frame};
use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};

const TICK_RATE: Duration = Duration::from_millis(500);

struct App {
    system: System,
    last_tick: Instant,
}

impl App {
    fn new() -> Self {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram()),
        );
        system.refresh_cpu_usage();
        system.refresh_memory();
        Self {
            system,
            last_tick: Instant::now(),
        }
    }

    fn on_tick(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.last_tick = Instant::now();
    }
}

fn main() -> io::Result<()> {
    let mut terminal = ratatui::init();
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    let mut app = App::new();

    loop {
        terminal.draw(|frame| draw(frame, &app))?;

        let timeout = TICK_RATE
            .checked_sub(app.last_tick.elapsed())
            .unwrap_or(Duration::ZERO);

        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
            && matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
        {
            return Ok(());
        }

        if app.last_tick.elapsed() >= TICK_RATE {
            app.on_tick();
        }
    }
}

fn draw(frame: &mut Frame, app: &App) {
    let [cpu_area, cores_area, memory_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Min(3),
        Constraint::Length(3),
    ])
    .areas(frame.area());

    draw_overall_cpu(frame, app, cpu_area);
    draw_per_core_cpus(frame, app, cores_area);
    draw_memory(frame, app, memory_area);
}

fn draw_overall_cpu(frame: &mut Frame, app: &App, area: Rect) {
    let usage = app.system.global_cpu_usage();
    let gauge = Gauge::default()
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title("CPU (overall)"),
        )
        .gauge_style(Style::default().fg(Color::Cyan))
        .ratio(percent_to_ratio(usage))
        .label(format!("{:.1}%", usage));
    frame.render_widget(gauge, area);
}

fn draw_per_core_cpus(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title("CPU (per-core)");
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let cpus = app.system.cpus();
    if cpus.is_empty() || inner.height == 0 {
        return;
    }
    let row_count = (inner.height as usize).min(cpus.len());
    let constraints: Vec<Constraint> = (0..row_count).map(|_| Constraint::Length(1)).collect();
    let rows = Layout::vertical(constraints).split(inner);
    for (i, cpu) in cpus.iter().take(row_count).enumerate() {
        let usage = cpu.cpu_usage();
        let gauge = Gauge::default()
            .gauge_style(Style::default().fg(Color::Cyan))
            .ratio(percent_to_ratio(usage))
            .label(format!("cpu{:<2} {:>5.1}%", i, usage));
        frame.render_widget(gauge, rows[i]);
    }
}

fn draw_memory(frame: &mut Frame, app: &App, area: Rect) {
    let total = app.system.total_memory();
    let used = app.system.used_memory();
    let ratio = if total > 0 {
        (used as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let label = format!("{} / {}", format_bytes(used), format_bytes(total));
    let gauge = Gauge::default()
        .block(Block::default().borders(Borders::ALL).title("Memory"))
        .gauge_style(Style::default().fg(Color::Green))
        .ratio(ratio)
        .label(label);
    frame.render_widget(gauge, area);
}

fn percent_to_ratio(percent: f32) -> f64 {
    (percent as f64 / 100.0).clamp(0.0, 1.0)
}

fn format_bytes(bytes: u64) -> String {
    const KB: u64 = 1024;
    const MB: u64 = KB * 1024;
    const GB: u64 = MB * 1024;
    if bytes >= GB {
        format!("{:.1} GB", bytes as f64 / GB as f64)
    } else if bytes >= MB {
        format!("{:.1} MB", bytes as f64 / MB as f64)
    } else if bytes >= KB {
        format!("{:.1} KB", bytes as f64 / KB as f64)
    } else {
        format!("{} B", bytes)
    }
}

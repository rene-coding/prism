use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::widgets::{Block, Borders, Gauge, Row, Table, TableState};
use ratatui::{DefaultTerminal, Frame};
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    System,
};

const TICK_RATE: Duration = Duration::from_millis(500);
const MAX_VISIBLE_CORES: u16 = 10;

#[derive(Copy, Clone, PartialEq, Eq)]
enum SortBy {
    Cpu,
    Memory,
}

impl SortBy {
    fn label(self) -> &'static str {
        match self {
            SortBy::Cpu => "CPU",
            SortBy::Memory => "Memory",
        }
    }

    fn toggle(self) -> Self {
        match self {
            SortBy::Cpu => SortBy::Memory,
            SortBy::Memory => SortBy::Cpu,
        }
    }
}

struct ProcessRow {
    pid: Pid,
    name: String,
    cpu: f32,
    memory: u64,
}

struct App {
    system: System,
    last_tick: Instant,
    sort_by: SortBy,
    table_state: TableState,
}

impl App {
    fn new() -> Self {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram())
                .with_processes(ProcessRefreshKind::nothing().with_cpu().with_memory()),
        );
        system.refresh_cpu_usage();
        system.refresh_memory();
        system.refresh_processes(ProcessesToUpdate::All, true);
        let mut table_state = TableState::default();
        table_state.select(Some(0));
        Self {
            system,
            last_tick: Instant::now(),
            sort_by: SortBy::Cpu,
            table_state,
        }
    }

    fn on_tick(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.last_tick = Instant::now();
    }

    fn collect_processes(&self) -> Vec<ProcessRow> {
        let mut rows: Vec<ProcessRow> = self
            .system
            .processes()
            .iter()
            .map(|(pid, p)| ProcessRow {
                pid: *pid,
                name: p.name().to_string_lossy().into_owned(),
                cpu: p.cpu_usage(),
                memory: p.memory(),
            })
            .collect();
        match self.sort_by {
            SortBy::Cpu => rows.sort_by(|a, b| {
                b.cpu
                    .partial_cmp(&a.cpu)
                    .unwrap_or(std::cmp::Ordering::Equal)
            }),
            SortBy::Memory => rows.sort_by_key(|p| std::cmp::Reverse(p.memory)),
        }
        rows
    }

    fn select_next(&mut self, total: usize) {
        if total == 0 {
            return;
        }
        let i = self.table_state.selected().unwrap_or(0);
        let new = (i + 1).min(total.saturating_sub(1));
        self.table_state.select(Some(new));
    }

    fn select_prev(&mut self) {
        let i = self.table_state.selected().unwrap_or(0);
        self.table_state.select(Some(i.saturating_sub(1)));
    }

    fn toggle_sort(&mut self) {
        self.sort_by = self.sort_by.toggle();
        self.table_state.select(Some(0));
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
        terminal.draw(|frame| draw(frame, &mut app))?;

        let timeout = TICK_RATE
            .checked_sub(app.last_tick.elapsed())
            .unwrap_or(Duration::ZERO);

        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            match key.code {
                KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                KeyCode::Char('s') => app.toggle_sort(),
                KeyCode::Down | KeyCode::Char('j') => {
                    let total = app.system.processes().len();
                    app.select_next(total);
                }
                KeyCode::Up | KeyCode::Char('k') => app.select_prev(),
                _ => {}
            }
        }

        if app.last_tick.elapsed() >= TICK_RATE {
            app.on_tick();
        }
    }
}

fn draw(frame: &mut Frame, app: &mut App) {
    let cpu_count = app.system.cpus().len() as u16;
    let cores_height = cpu_count.min(MAX_VISIBLE_CORES) + 2;
    let [cpu_area, cores_area, memory_area, processes_area] = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(cores_height),
        Constraint::Length(3),
        Constraint::Min(5),
    ])
    .areas(frame.area());

    draw_overall_cpu(frame, app, cpu_area);
    draw_per_core_cpus(frame, app, cores_area);
    draw_memory(frame, app, memory_area);
    draw_processes(frame, app, processes_area);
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

fn draw_processes(frame: &mut Frame, app: &mut App, area: Rect) {
    let title = format!(
        " Processes (sort: {}, press s to toggle, j/k to scroll) ",
        app.sort_by.label()
    );
    let block = Block::default().borders(Borders::ALL).title(title);

    let procs = app.collect_processes();
    let total = procs.len();
    if let Some(selected) = app.table_state.selected()
        && selected >= total
        && total > 0
    {
        app.table_state.select(Some(total - 1));
    }

    let header = Row::new(vec!["PID", "NAME", "CPU%", "MEM"])
        .style(Style::default().add_modifier(Modifier::BOLD));

    let rows: Vec<Row> = procs
        .iter()
        .map(|p| {
            Row::new(vec![
                p.pid.to_string(),
                p.name.clone(),
                format!("{:.1}", p.cpu),
                format_bytes(p.memory),
            ])
        })
        .collect();

    let widths = [
        Constraint::Length(8),
        Constraint::Fill(1),
        Constraint::Length(8),
        Constraint::Length(12),
    ];
    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(Style::default().bg(Color::DarkGray));

    frame.render_stateful_widget(table, area, &mut app.table_state);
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

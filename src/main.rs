mod gpu;

use std::io;
use std::time::{Duration, Instant};

use clap::Parser;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::Line;
use ratatui::widgets::{Block, Borders, Clear, Gauge, Paragraph, Row, Table, TableState};
use ratatui::{DefaultTerminal, Frame};
use sysinfo::{
    CpuRefreshKind, MemoryRefreshKind, Pid, ProcessRefreshKind, ProcessesToUpdate, RefreshKind,
    Signal, System,
};

const MAX_VISIBLE_CORES: u16 = 10;

#[derive(Parser)]
#[command(name = "prism", about = "A terminal UI system monitor", version)]
struct Cli {
    /// Refresh interval in milliseconds
    #[arg(long, default_value_t = 500)]
    refresh_ms: u64,

    /// Initial sort mode for the processes list
    #[arg(long, value_enum, default_value_t = SortBy::Cpu)]
    sort: SortBy,

    /// Initial focused pane
    #[arg(long, value_enum, default_value_t = Pane::Processes)]
    focus: Pane,
}

struct Theme;
impl Theme {
    const CPU: Color = Color::Cyan;
    const RAM: Color = Color::Green;
    const SWAP: Color = Color::Magenta;
    const GPU: Color = Color::LightBlue;
    const FOCUS: Color = Color::Yellow;
    const SELECTION: Color = Color::DarkGray;
    const HEADER: Color = Color::White;
    const DANGER: Color = Color::Red;
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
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

#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
enum Pane {
    Cpu,
    Memory,
    Processes,
}

impl Pane {
    fn next(self) -> Self {
        match self {
            Pane::Cpu => Pane::Memory,
            Pane::Memory => Pane::Processes,
            Pane::Processes => Pane::Cpu,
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
    gpu: Box<dyn gpu::GpuBackend>,
    last_tick: Instant,
    tick_rate: Duration,
    sort_by: SortBy,
    table_state: TableState,
    focus: Pane,
    show_help: bool,
    kill_pending: Option<Pid>,
}

impl App {
    fn new(cli: &Cli) -> Self {
        let mut system = System::new_with_specifics(
            RefreshKind::nothing()
                .with_cpu(CpuRefreshKind::nothing().with_cpu_usage())
                .with_memory(MemoryRefreshKind::nothing().with_ram().with_swap())
                .with_processes(ProcessRefreshKind::nothing().with_cpu().with_memory()),
        );
        system.refresh_cpu_usage();
        system.refresh_memory();
        system.refresh_processes(ProcessesToUpdate::All, true);
        let mut table_state = TableState::default();
        table_state.select(Some(0));
        Self {
            system,
            gpu: gpu::detect(),
            last_tick: Instant::now(),
            tick_rate: Duration::from_millis(cli.refresh_ms),
            sort_by: cli.sort,
            table_state,
            focus: cli.focus,
            show_help: false,
            kill_pending: None,
        }
    }

    fn on_tick(&mut self) {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.system.refresh_processes(ProcessesToUpdate::All, true);
        self.gpu.refresh();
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

    fn cycle_focus(&mut self) {
        self.focus = self.focus.next();
    }

    fn toggle_help(&mut self) {
        self.show_help = !self.show_help;
    }

    fn start_kill(&mut self) {
        let procs = self.collect_processes();
        let idx = self.table_state.selected().unwrap_or(0);
        if let Some(p) = procs.get(idx) {
            self.kill_pending = Some(p.pid);
        }
    }

    fn confirm_kill(&mut self) {
        if let Some(pid) = self.kill_pending
            && let Some(process) = self.system.process(pid)
        {
            // SIGTERM lets the process clean up; SIGKILL would be forceful.
            process.kill_with(Signal::Term);
        }
        self.kill_pending = None;
    }

    fn cancel_kill(&mut self) {
        self.kill_pending = None;
    }
}

fn main() -> io::Result<()> {
    let cli = Cli::parse();
    let mut terminal = ratatui::init();
    let result = run(&mut terminal, &cli);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal, cli: &Cli) -> io::Result<()> {
    let mut app = App::new(cli);

    loop {
        terminal.draw(|frame| draw(frame, &mut app))?;

        let timeout = app
            .tick_rate
            .checked_sub(app.last_tick.elapsed())
            .unwrap_or(Duration::ZERO);

        if event::poll(timeout)?
            && let Event::Key(key) = event::read()?
            && key.kind == KeyEventKind::Press
        {
            if app.kill_pending.is_some() {
                match key.code {
                    KeyCode::Char('y') | KeyCode::Char('Y') => app.confirm_kill(),
                    KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => app.cancel_kill(),
                    _ => {}
                }
            } else {
                match key.code {
                    KeyCode::Char('q') => return Ok(()),
                    KeyCode::Esc => {
                        if app.show_help {
                            app.show_help = false;
                        } else {
                            return Ok(());
                        }
                    }
                    KeyCode::Char('?') => app.toggle_help(),
                    KeyCode::Tab => app.cycle_focus(),
                    KeyCode::Char('s') => app.toggle_sort(),
                    KeyCode::Char('K') => app.start_kill(),
                    KeyCode::Down | KeyCode::Char('j') => {
                        let total = app.system.processes().len();
                        app.select_next(total);
                    }
                    KeyCode::Up | KeyCode::Char('k') => app.select_prev(),
                    _ => {}
                }
            }
        }

        if app.last_tick.elapsed() >= app.tick_rate {
            app.on_tick();
        }
    }
}

fn draw(frame: &mut Frame, app: &mut App) {
    let visible_cores = (app.system.cpus().len() as u16).min(MAX_VISIBLE_CORES);
    // Top must fit either the CPU pane (visible_cores + overall + borders) or
    // the Memory pane (ram + swap + spacer + GPU lines + borders).
    let top_height = (visible_cores + 3).max(8);

    let [top, processes_area] =
        Layout::vertical([Constraint::Length(top_height), Constraint::Min(5)]).areas(frame.area());

    let [cpu_col, memory_col] =
        Layout::horizontal([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(top);

    draw_cpu_pane(frame, app, cpu_col, app.focus == Pane::Cpu);
    draw_memory_pane(frame, app, memory_col, app.focus == Pane::Memory);
    let processes_focused = app.focus == Pane::Processes;
    draw_processes(frame, app, processes_area, processes_focused);

    if app.show_help {
        draw_help(frame);
    }
    if app.kill_pending.is_some() {
        draw_kill_confirm(frame, app);
    }
}

fn pane_block(title: &'static str, focused: bool) -> Block<'static> {
    let block = Block::default().borders(Borders::ALL).title(title);
    if focused {
        block.border_style(
            Style::default()
                .fg(Theme::FOCUS)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        block
    }
}

fn draw_cpu_pane(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let block = pane_block("CPU", focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    let cpus = app.system.cpus();
    let visible = cpus.len().min(MAX_VISIBLE_CORES as usize);
    let total_rows = visible + 1;
    let rows_to_render = (inner.height as usize).min(total_rows);
    let constraints: Vec<Constraint> = (0..rows_to_render).map(|_| Constraint::Length(1)).collect();
    let rows = Layout::vertical(constraints).split(inner);

    if rows.is_empty() {
        return;
    }

    let overall = app.system.global_cpu_usage();
    let gauge = Gauge::default()
        .gauge_style(Style::default().fg(Theme::CPU))
        .ratio(percent_to_ratio(overall))
        .label(format!("total {:>5.1}%", overall));
    frame.render_widget(gauge, rows[0]);

    for (i, cpu) in cpus
        .iter()
        .take(rows_to_render.saturating_sub(1))
        .enumerate()
    {
        let usage = cpu.cpu_usage();
        let gauge = Gauge::default()
            .gauge_style(Style::default().fg(Theme::CPU))
            .ratio(percent_to_ratio(usage))
            .label(format!("cpu{:<2} {:>5.1}%", i, usage));
        frame.render_widget(gauge, rows[i + 1]);
    }
}

fn draw_memory_pane(frame: &mut Frame, app: &App, area: Rect, focused: bool) {
    let block = pane_block("Memory", focused);
    let inner = block.inner(area);
    frame.render_widget(block, area);

    if inner.height == 0 {
        return;
    }

    let mut y = inner.y;
    let bottom = inner.y + inner.height;
    let row = |y: u16| Rect {
        x: inner.x,
        y,
        width: inner.width,
        height: 1,
    };

    // ram
    if y >= bottom {
        return;
    }
    let total = app.system.total_memory();
    let used = app.system.used_memory();
    let ram_ratio = if total > 0 {
        (used as f64 / total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let mem = Gauge::default()
        .gauge_style(Style::default().fg(Theme::RAM))
        .ratio(ram_ratio)
        .label(format!(
            "ram  {} / {}",
            format_bytes(used),
            format_bytes(total)
        ));
    frame.render_widget(mem, row(y));
    y += 1;

    // swap
    if y >= bottom {
        return;
    }
    let swap_total = app.system.total_swap();
    let swap_used = app.system.used_swap();
    let swap_ratio = if swap_total > 0 {
        (swap_used as f64 / swap_total as f64).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let swap = Gauge::default()
        .gauge_style(Style::default().fg(Theme::SWAP))
        .ratio(swap_ratio)
        .label(format!(
            "swap {} / {}",
            format_bytes(swap_used),
            format_bytes(swap_total)
        ));
    frame.render_widget(swap, row(y));
    y += 1;

    // blank spacer between memory and GPU
    if y >= bottom {
        return;
    }
    y += 1;

    // GPU name
    if y >= bottom {
        return;
    }
    let gpu_label =
        Paragraph::new(format!("GPU: {}", app.gpu.name())).style(Style::default().fg(Theme::GPU));
    frame.render_widget(gpu_label, row(y));
    y += 1;

    // GPU usage (optional)
    if y < bottom
        && let Some(usage_pct) = app.gpu.usage()
    {
        let g = Gauge::default()
            .gauge_style(Style::default().fg(Theme::GPU))
            .ratio(percent_to_ratio(usage_pct))
            .label(format!("usage {:>5.1}%", usage_pct));
        frame.render_widget(g, row(y));
        y += 1;
    }

    // GPU memory (optional)
    if y < bottom
        && let Some((vram_used, vram_total)) = app.gpu.memory()
    {
        let ratio = if vram_total > 0 {
            (vram_used as f64 / vram_total as f64).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let g = Gauge::default()
            .gauge_style(Style::default().fg(Theme::GPU))
            .ratio(ratio)
            .label(format!(
                "vram  {} / {}",
                format_bytes(vram_used),
                format_bytes(vram_total)
            ));
        frame.render_widget(g, row(y));
    }
}

fn draw_processes(frame: &mut Frame, app: &mut App, area: Rect, focused: bool) {
    let base = Block::default().borders(Borders::ALL).title(format!(
        " Processes — sort: {} (press ? for help) ",
        app.sort_by.label()
    ));
    let block = if focused {
        base.border_style(
            Style::default()
                .fg(Theme::FOCUS)
                .add_modifier(Modifier::BOLD),
        )
    } else {
        base
    };

    let procs = app.collect_processes();
    let total = procs.len();
    if let Some(selected) = app.table_state.selected()
        && selected >= total
        && total > 0
    {
        app.table_state.select(Some(total - 1));
    }

    let gpu_per_pid: Option<std::collections::HashMap<u32, f32>> =
        app.gpu.processes().map(|v| v.into_iter().collect());

    let header_cells: Vec<&str> = if gpu_per_pid.is_some() {
        vec!["PID", "NAME", "CPU%", "GPU%", "MEM"]
    } else {
        vec!["PID", "NAME", "CPU%", "MEM"]
    };
    let header = Row::new(header_cells).style(
        Style::default()
            .fg(Theme::HEADER)
            .add_modifier(Modifier::BOLD),
    );

    let rows: Vec<Row> = procs
        .iter()
        .map(|p| {
            let mut cells = vec![p.pid.to_string(), p.name.clone(), format!("{:.1}", p.cpu)];
            if let Some(map) = gpu_per_pid.as_ref() {
                let g = map.get(&p.pid.as_u32()).copied().unwrap_or(0.0);
                cells.push(format!("{:.1}", g));
            }
            cells.push(format_bytes(p.memory));
            Row::new(cells)
        })
        .collect();

    let widths: Vec<Constraint> = if gpu_per_pid.is_some() {
        vec![
            Constraint::Length(8),
            Constraint::Fill(1),
            Constraint::Length(8),
            Constraint::Length(8),
            Constraint::Length(12),
        ]
    } else {
        vec![
            Constraint::Length(8),
            Constraint::Fill(1),
            Constraint::Length(8),
            Constraint::Length(12),
        ]
    };
    let table = Table::new(rows, widths)
        .header(header)
        .block(block)
        .row_highlight_style(Style::default().bg(Theme::SELECTION));

    frame.render_stateful_widget(table, area, &mut app.table_state);
}

fn draw_help(frame: &mut Frame) {
    let lines = vec![
        Line::from("q          quit"),
        Line::from("Esc        close modal / quit"),
        Line::from("?          toggle this help"),
        Line::from("Tab        switch focused pane"),
        Line::from("j / Down   next process"),
        Line::from("k / Up     previous process"),
        Line::from("s          toggle sort (CPU / Memory)"),
        Line::from("K          kill selected process (SIGTERM, with confirm)"),
    ];
    let height = (lines.len() as u16 + 2).min(frame.area().height);
    let width = 62u16.min(frame.area().width);
    let area = centered_rect(width, height, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Help — press ? or Esc to close ")
        .border_style(Style::default().fg(Theme::FOCUS));
    let paragraph = Paragraph::new(lines)
        .block(block)
        .alignment(Alignment::Left);
    frame.render_widget(paragraph, area);
}

fn draw_kill_confirm(frame: &mut Frame, app: &App) {
    let Some(pid) = app.kill_pending else {
        return;
    };
    let name = app
        .system
        .process(pid)
        .map(|p| p.name().to_string_lossy().into_owned())
        .unwrap_or_else(|| "<gone>".to_string());

    let prompt = format!("Send SIGTERM to {} (PID {})?", name, pid);
    let lines = vec![
        Line::from(""),
        Line::from(prompt.clone()).style(Style::default().fg(Theme::DANGER)),
        Line::from(""),
        Line::from("[y] confirm    [n / Esc] cancel"),
    ];

    let width = ((prompt.chars().count() as u16 + 4).max(40)).min(frame.area().width);
    let height = (lines.len() as u16 + 2).min(frame.area().height);
    let area = centered_rect(width, height, frame.area());
    frame.render_widget(Clear, area);
    let block = Block::default()
        .borders(Borders::ALL)
        .title(" Confirm kill ")
        .border_style(
            Style::default()
                .fg(Theme::DANGER)
                .add_modifier(Modifier::BOLD),
        );
    let paragraph = Paragraph::new(lines)
        .block(block)
        .alignment(Alignment::Center);
    frame.render_widget(paragraph, area);
}

fn centered_rect(width: u16, height: u16, area: Rect) -> Rect {
    let v_margin = area.height.saturating_sub(height) / 2;
    let h_margin = area.width.saturating_sub(width) / 2;
    Rect {
        x: area.x + h_margin,
        y: area.y + v_margin,
        width,
        height,
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_bytes_picks_the_right_unit() {
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(1024), "1.0 KB");
        assert_eq!(format_bytes(2 * 1024 * 1024), "2.0 MB");
        assert_eq!(format_bytes(3 * 1024 * 1024 * 1024), "3.0 GB");
    }

    #[test]
    fn sort_by_toggle_alternates() {
        assert_eq!(SortBy::Cpu.toggle(), SortBy::Memory);
        assert_eq!(SortBy::Memory.toggle(), SortBy::Cpu);
    }

    #[test]
    fn pane_next_cycles_in_order() {
        let order = [Pane::Cpu, Pane::Memory, Pane::Processes];
        let mut p = order[0];
        for expected in &order {
            assert_eq!(p, *expected);
            p = p.next();
        }
        // After cycling all three, we're back at Cpu
        assert_eq!(p, Pane::Cpu);
    }

    #[test]
    fn percent_to_ratio_clamps_to_unit_interval() {
        assert_eq!(percent_to_ratio(0.0), 0.0);
        assert_eq!(percent_to_ratio(50.0), 0.5);
        assert_eq!(percent_to_ratio(100.0), 1.0);
        assert_eq!(percent_to_ratio(150.0), 1.0);
        assert_eq!(percent_to_ratio(-10.0), 0.0);
    }

    #[test]
    #[ignore]
    fn dump_frame_for_visual_inspection() {
        use ratatui::Terminal;
        use ratatui::backend::TestBackend;

        let cli = Cli {
            refresh_ms: 500,
            sort: SortBy::Cpu,
            focus: Pane::Processes,
        };
        let mut app = App::new(&cli);
        let backend = TestBackend::new(100, 30);
        let mut terminal = Terminal::new(backend).unwrap();
        terminal.draw(|f| draw(f, &mut app)).unwrap();

        let buffer = terminal.backend().buffer();
        let area = buffer.area();
        for y in 0..area.height {
            let mut line = String::new();
            for x in 0..area.width {
                line.push_str(buffer.cell((x, y)).unwrap().symbol());
            }
            println!("{line}");
        }
    }
}

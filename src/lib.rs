pub const MAX_VISIBLE_CORES: u16 = 10;

#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum SortBy {
    Cpu,
    Memory,
}

impl SortBy {
    pub fn label(self) -> &'static str {
        match self {
            SortBy::Cpu => "CPU",
            SortBy::Memory => "Memory",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            SortBy::Cpu => SortBy::Memory,
            SortBy::Memory => SortBy::Cpu,
        }
    }
}

#[derive(Copy, Clone, Debug, PartialEq, Eq, clap::ValueEnum)]
pub enum Pane {
    Cpu,
    Memory,
    Processes,
}

impl Pane {
    pub fn next(self) -> Self {
        match self {
            Pane::Cpu => Pane::Memory,
            Pane::Memory => Pane::Processes,
            Pane::Processes => Pane::Cpu,
        }
    }
}

pub fn percent_to_ratio(percent: f32) -> f64 {
    (percent as f64 / 100.0).clamp(0.0, 1.0)
}

pub fn format_bytes(bytes: u64) -> String {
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

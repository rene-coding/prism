use std::io;
use std::time::Duration;

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::Alignment;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::{Block, Borders, Paragraph};
use ratatui::{DefaultTerminal, Frame};

fn main() -> io::Result<()> {
    let mut terminal = ratatui::init();
    let result = run(&mut terminal);
    ratatui::restore();
    result
}

fn run(terminal: &mut DefaultTerminal) -> io::Result<()> {
    loop {
        terminal.draw(draw)?;

        if event::poll(Duration::from_millis(250))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press {
                    match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => return Ok(()),
                        _ => {}
                    }
                }
            }
        }
    }
}

fn draw(frame: &mut Frame) {
    let block = Block::default()
        .borders(Borders::ALL)
        .title("prism")
        .title_alignment(Alignment::Center)
        .style(Style::default().add_modifier(Modifier::BOLD));
    let paragraph = Paragraph::new("Press q or Esc to quit")
        .block(block)
        .alignment(Alignment::Center);
    frame.render_widget(paragraph, frame.area());
}

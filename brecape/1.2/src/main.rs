mod app;
mod config;
mod provider;
mod ui;

use anyhow::Result;
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use crossterm::{execute, terminal};
use std::io::stdout;

fn restore_terminal() {
    let _ = execute!(stdout(), DisableBracketedPaste);
    let _ = terminal::disable_raw_mode();
    let _ = execute!(stdout(), terminal::LeaveAlternateScreen);
    let _ = execute!(stdout(), crossterm::cursor::Show);
}

#[tokio::main]
async fn main() -> Result<()> {
    let config_path = config::config_path();
    let config = match config::Config::load(&config_path) {
        Ok(config) => config,
        Err(error) => {
            eprintln!("decom-ia: {error:#}");
            eprintln!("Dica: ajuste ou remova o arquivo {}", config_path.display());
            std::process::exit(1);
        }
    };

    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        restore_terminal();
        default_hook(info);
    }));

    let (mut app, receiver) = app::App::new(config, config_path);

    terminal::enable_raw_mode()?;
    execute!(
        stdout(),
        terminal::EnterAlternateScreen,
        EnableBracketedPaste
    )?;
    let mut terminal = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(stdout()))?;

    let result = app::run(&mut terminal, &mut app, receiver).await;

    restore_terminal();

    if let Err(error) = result {
        eprintln!("decom-ia: {error:#}");
        std::process::exit(1);
    }
    Ok(())
}

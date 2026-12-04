mod app;
mod clipboard;
mod codes;
mod config;
mod provider;
mod ui;

use anyhow::Result;
// Colagem com marcadores: comando existente apenas no Unix (o Windows cola
// lendo o clipboard direto — ver app::read_clipboard).
#[cfg(unix)]
use crossterm::event::{DisableBracketedPaste, EnableBracketedPaste};
use crossterm::{execute, terminal};
use std::io::stdout;

fn restore_terminal() {
    // Colagem com marcadores (bracketed paste) só é implementada pelo
    // crossterm no Unix; no Windows o comando pode falhar no console legado.
    #[cfg(unix)]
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
    execute!(stdout(), terminal::EnterAlternateScreen)?;
    // Colagem com marcadores só existe no Unix. No Windows o crossterm nem
    // emite Event::Paste (o console entrega o texto como teclas soltas) e o
    // comando retorna erro no console legado, o que derrubaria o app logo na
    // inicialização. No Windows o colar é feito lendo o clipboard direto.
    #[cfg(unix)]
    let _ = execute!(stdout(), EnableBracketedPaste);
    let mut terminal = ratatui::Terminal::new(ratatui::backend::CrosstermBackend::new(stdout()))?;

    let result = app::run(&mut terminal, &mut app, receiver).await;

    restore_terminal();

    if let Err(error) = result {
        eprintln!("decom-ia: {error:#}");
        std::process::exit(1);
    }
    Ok(())
}

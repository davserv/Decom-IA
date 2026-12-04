use crate::app::{App, ChatEntry, Modal, ProviderDraft, Role};
use crate::codeblock::{split_segments, CodeBlock, Segment};
use crate::config::Tier;
use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Paragraph};
use ratatui::Frame;
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

const ACCENT: Color = Color::Rgb(96, 200, 255);
const OK: Color = Color::Rgb(120, 220, 140);
const WARN: Color = Color::Rgb(240, 200, 110);
const ERR: Color = Color::Rgb(240, 120, 120);
const MUTED: Color = Color::Rgb(140, 140, 150);
const PANEL: Color = Color::Rgb(24, 26, 33);
/// Cor do texto dentro dos blocos de código renderizados.
const CODE_FG: Color = Color::Rgb(150, 216, 186);
/// Cor da moldura dos blocos de código.
const CODE_BORDER: Color = Color::Rgb(86, 138, 118);

pub fn draw(frame: &mut Frame, app: &mut App) {
    let area = frame.area();
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(1),
            Constraint::Min(6),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .split(area);

    draw_header(frame, app, chunks[0]);
    draw_body(frame, app, chunks[1]);
    draw_input(frame, app, chunks[2]);
    draw_footer(frame, app, chunks[3]);
    draw_modal(frame, app, area);
}

fn draw_header(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![
        Span::styled(
            " decom-ia ",
            Style::default()
                .bg(Color::Rgb(30, 90, 120))
                .fg(Color::White)
                .add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ];

    match app.active_provider() {
        Some(provider) => {
            let dot_color = if provider.has_credentials() { OK } else { WARN };
            spans.push(Span::styled("●", Style::default().fg(dot_color)));
            spans.push(Span::styled(
                format!(" {} ", provider.name),
                Style::default()
                    .fg(Color::White)
                    .add_modifier(Modifier::BOLD),
            ));
            let tier_color = if provider.tier == Tier::Free {
                OK
            } else {
                Color::Rgb(220, 140, 220)
            };
            spans.push(Span::styled(
                format!("{} ", provider.tier.label()),
                Style::default().fg(tier_color),
            ));
            if !app.model.is_empty() {
                spans.push(Span::styled(
                    format!("· {}", app.model),
                    Style::default().fg(MUTED),
                ));
            }
            if !provider.has_credentials() {
                spans.push(Span::styled(
                    "  · sem chave — Ctrl+K conecta",
                    Style::default().fg(WARN),
                ));
            }
        }
        None => spans.push(Span::styled(
            "nenhum provedor ativo — F2 para configurar",
            Style::default().fg(WARN),
        )),
    }

    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn draw_body(frame: &mut Frame, app: &mut App, area: Rect) {
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Length(32), Constraint::Min(20)])
        .split(area);
    draw_sidebar(frame, app, chunks[0]);
    draw_chat(frame, app, chunks[1]);
}

fn draw_sidebar(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(60, 64, 78)))
        .title(Span::styled(
            " provedores ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width as usize;

    let mut lines: Vec<Line> = Vec::new();
    for (index, provider) in app.config.providers.iter().enumerate() {
        if !provider.enabled {
            continue;
        }
        let active = app.active == Some(index);
        let (dot, dot_color) = if provider.has_credentials() {
            ("●", OK)
        } else {
            ("◐", WARN)
        };
        let tier_color = if provider.tier == Tier::Free {
            OK
        } else {
            Color::Rgb(220, 140, 220)
        };
        let marker = if active { "▸ " } else { "  " };
        let name_width = width.saturating_sub(4 + provider.tier.label().width() + 1);
        let name = fit(&provider.name, name_width);
        let padding = name_width.saturating_sub(name.width());
        let name_style = if active {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        lines.push(Line::from(vec![
            Span::styled(marker, Style::default().fg(ACCENT)),
            Span::styled(dot, Style::default().fg(dot_color)),
            Span::raw(" "),
            Span::styled(name, name_style),
            Span::raw(" ".repeat(padding + 1)),
            Span::styled(provider.tier.label(), Style::default().fg(tier_color)),
        ]));
    }

    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            " nenhum habilitado",
            Style::default().fg(MUTED),
        )));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        " MODELOS",
        Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
    )));

    if let Some(provider) = app.active_provider() {
        if provider.models.is_empty() {
            lines.push(Line::from(Span::styled(
                "  (nenhum configurado)",
                Style::default().fg(MUTED),
            )));
        }
        for model in &provider.models {
            let current = model == &app.model;
            let label = fit(model, width.saturating_sub(4));
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled(
                    if current { "● " } else { "○ " },
                    Style::default().fg(if current { OK } else { MUTED }),
                ),
                Span::styled(
                    label,
                    if current {
                        Style::default()
                            .fg(Color::White)
                            .add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(MUTED)
                    },
                ),
            ]));
        }

        if let Some(note) = provider.notes.as_deref().filter(|n| !n.trim().is_empty()) {
            lines.push(Line::from(""));
            lines.push(Line::from(Span::styled(
                " SOBRE",
                Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
            )));
            for wrapped in wrap_text(note, width.saturating_sub(1)) {
                lines.push(Line::from(Span::styled(
                    format!(" {wrapped}"),
                    Style::default().fg(MUTED),
                )));
            }
        }
    }

    frame.render_widget(Paragraph::new(lines), inner);
}

fn draw_chat(frame: &mut Frame, app: &mut App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(Color::Rgb(60, 64, 78)))
        .title(Span::styled(
            " conversa ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let width = inner.width as usize;

    let mut lines = build_chat_lines(app, width);

    app.chat_len = lines.len();
    app.chat_view = inner.height as usize;
    let max_scroll = app.chat_len.saturating_sub(app.chat_view);
    if app.follow {
        app.scroll = max_scroll;
    } else if app.scroll >= max_scroll {
        app.scroll = max_scroll;
        app.follow = true;
    }

    let paragraph = Paragraph::new(std::mem::take(&mut lines))
        .style(Style::default().fg(Color::Gray))
        .scroll((app.scroll.min(u16::MAX as usize) as u16, 0));
    frame.render_widget(paragraph, inner);
}

fn build_chat_lines(app: &App, width: usize) -> Vec<Line<'static>> {
    let mut lines: Vec<Line<'static>> = Vec::new();

    if app.messages.is_empty() && !app.streaming {
        lines.extend(empty_state(app, width));
        return lines;
    }

    for entry in &app.messages {
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        push_entry(&mut lines, entry, width);
    }

    if app.streaming {
        if !lines.is_empty() {
            lines.push(Line::from(""));
        }
        let spinner = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];
        let glyph = spinner[(app.spinner / 2) % spinner.len()];
        let mut header = vec![Span::styled(
            format!("▌ {glyph} decom-ia"),
            Style::default().fg(OK).add_modifier(Modifier::BOLD),
        )];
        if let Some(provider) = app.active_provider() {
            header.push(Span::styled(
                format!("  · {} · {}", provider.name, app.model),
                Style::default().fg(MUTED),
            ));
        }
        lines.push(Line::from(header));
        let content = if app.streaming_text.is_empty() {
            "pensando…".to_string()
        } else {
            app.streaming_text.clone()
        };
        let style = if app.streaming_text.is_empty() {
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC)
        } else {
            Style::default().fg(Color::Gray)
        };
        push_markdown(&mut lines, &content, width, style);
        lines.push(Line::from(Span::styled(
            "  ▊",
            Style::default()
                .fg(ACCENT)
                .add_modifier(Modifier::SLOW_BLINK),
        )));
    }

    lines
}

fn empty_state(app: &App, width: usize) -> Vec<Line<'static>> {
    let mut lines = Vec::new();
    lines.push(Line::from(Span::styled(
        "Bem-vindo ao decom-ia",
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        "Um chat para todas as suas APIs de IA — grátis e pagas.",
        Style::default().fg(Color::Gray),
    )));
    lines.push(Line::from(""));
    let steps = [
        "1. Configure as chaves com F2 (ou use variáveis de ambiente).",
        "2. Troque de provedor com Tab.",
        "3. Escolha o modelo com F3.",
        "4. Escreva abaixo e pressione Enter.",
    ];
    for step in steps {
        for (i, part) in wrap_text(step, width.saturating_sub(2))
            .into_iter()
            .enumerate()
        {
            let prefix = if i == 0 { "  " } else { "     " };
            lines.push(Line::from(Span::styled(
                format!("{prefix}{part}"),
                Style::default().fg(Color::Gray),
            )));
        }
    }
    lines.push(Line::from(""));
    match app.active_provider() {
        Some(provider) => {
            let status = if provider.has_credentials() {
                Span::styled("pronto", Style::default().fg(OK))
            } else {
                Span::styled("falta a chave", Style::default().fg(WARN))
            };
            lines.push(Line::from(vec![
                Span::styled("  Ativo: ", Style::default().fg(MUTED)),
                Span::styled(
                    provider.name.clone(),
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw(" · "),
                status,
            ]));
        }
        None => lines.push(Line::from(Span::styled(
            "  Nenhum provedor configurado. Abra F2.",
            Style::default().fg(WARN),
        ))),
    }
    if let Some(provider) = app.active_provider() {
        if !provider.has_credentials() {
            lines.push(Line::from(vec![
                Span::styled("  Conecte a chave: ", Style::default().fg(WARN)),
                Span::styled(
                    "Ctrl+K",
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                ),
                Span::styled(" ou ", Style::default().fg(MUTED)),
                Span::styled("/connect", Style::default().fg(ACCENT)),
            ]));
        }
    }
    lines.push(Line::from(""));
    lines.push(Line::from(vec![
        Span::styled("  Dica: ", Style::default().fg(MUTED)),
        Span::styled("/help", Style::default().fg(ACCENT)),
        Span::styled(" lista todos os comandos.", Style::default().fg(MUTED)),
    ]));
    lines
}

fn push_entry(lines: &mut Vec<Line<'static>>, entry: &ChatEntry, width: usize) {
    match entry.role {
        Role::User => {
            lines.push(Line::from(Span::styled(
                "▌ você",
                Style::default()
                    .fg(Color::Rgb(120, 180, 255))
                    .add_modifier(Modifier::BOLD),
            )));
            for wrapped in wrap_text(&entry.content, width.saturating_sub(2)) {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(wrapped, Style::default().fg(Color::White)),
                ]));
            }
        }
        Role::Assistant => {
            let mut header = vec![Span::styled(
                "▌ decom-ia",
                Style::default().fg(OK).add_modifier(Modifier::BOLD),
            )];
            if !entry.meta.is_empty() {
                header.push(Span::styled(
                    format!("  · {}", entry.meta),
                    Style::default().fg(MUTED),
                ));
            }
            lines.push(Line::from(header));
            push_markdown(lines, &entry.content, width, Style::default().fg(Color::Gray));
        }
        Role::Note => {
            let lower = entry.content.to_lowercase();
            let (color, header) = if lower.starts_with("erro") {
                (ERR, "⚠ erro")
            } else if lower.starts_with("salvo")
                || lower.starts_with("código salvo")
                || lower.starts_with("exportado")
                || lower.starts_with("conectado")
            {
                (OK, "✔ ok")
            } else {
                (WARN, "⚠ aviso")
            };
            lines.push(Line::from(Span::styled(
                header,
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            )));
            for wrapped in wrap_text(&entry.content, width.saturating_sub(2)) {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled(wrapped, Style::default().fg(color)),
                ]));
            }
        }
    }
}

/// Renderiza o conteúdo de uma resposta da IA: prosa com `` `código` `` inline
/// destacado e blocos cercados (```lang) em moldura própria, com dica de salvar.
fn push_markdown(
    lines: &mut Vec<Line<'static>>,
    content: &str,
    width: usize,
    prose_style: Style,
) {
    let mut has_code = false;
    for segment in split_segments(content) {
        match segment {
            Segment::Text(text) => {
                for wrapped in wrap_text(&text, width.saturating_sub(2)) {
                    let mut spans = vec![Span::raw("  ")];
                    spans.extend(inline_code_spans(&wrapped, prose_style));
                    lines.push(Line::from(spans));
                }
            }
            Segment::Code(block) => {
                has_code = true;
                push_code_block(lines, &block, width);
            }
        }
    }
    if has_code {
        lines.push(Line::from(Span::styled(
            "  ↳ Ctrl+S salva o código em arquivo (ou /save nome.ext)",
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
        )));
    }
}

/// Destaca `` `código` `` inline: o texto entre crases recebe a cor de acento.
fn inline_code_spans(text: &str, base: Style) -> Vec<Span<'static>> {
    let mut spans: Vec<Span<'static>> = Vec::new();
    for (index, part) in text.split('`').enumerate() {
        if part.is_empty() {
            continue;
        }
        if index % 2 == 1 {
            spans.push(Span::styled(
                part.to_string(),
                Style::default()
                    .fg(ACCENT)
                    .add_modifier(Modifier::BOLD),
            ));
        } else {
            spans.push(Span::styled(part.to_string(), base));
        }
    }
    if spans.is_empty() {
        spans.push(Span::raw(String::new()));
    }
    spans
}

/// Desenha um bloco de código com moldura, título com a linguagem e o
/// conteúdo preservando a indentação (linhas longas quebram com recuo).
fn push_code_block(lines: &mut Vec<Line<'static>>, block: &CodeBlock, width: usize) {
    let border = Style::default().fg(CODE_BORDER);
    let code_style = Style::default().fg(CODE_FG);

    let title = if block.lang.is_empty() {
        "código".to_string()
    } else {
        format!("código · {}", block.lang)
    };
    let title = if block.closed {
        title
    } else {
        format!("{title} — recebendo…")
    };
    lines.push(Line::from(vec![
        Span::raw("  "),
        Span::styled("┌─ ", border),
        Span::styled(
            title,
            Style::default()
                .fg(ACCENT)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" ─", border),
    ]));

    // Prefixo "  │ " ocupa 4 colunas; sobra isso para o código.
    let inner_width = width.saturating_sub(6).max(8);
    for line in block.code.lines() {
        let line = line.trim_end();
        if line.is_empty() {
            lines.push(Line::from(vec![
                Span::raw("  "),
                Span::styled("│", border),
            ]));
            continue;
        }
        for (index, part) in wrap_code_line(line, inner_width).into_iter().enumerate() {
            if index == 0 {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled("│ ", border),
                    Span::styled(part, code_style),
                ]));
            } else {
                lines.push(Line::from(vec![
                    Span::raw("  "),
                    Span::styled("│   ", border),
                    Span::styled(part, code_style.add_modifier(Modifier::DIM)),
                ]));
            }
        }
    }
    if block.code.is_empty() {
        lines.push(Line::from(vec![
            Span::raw("  "),
            Span::styled("│  (vazio)", border),
        ]));
    }

    let footer = if block.closed {
        "└──── fim do código ────"
    } else {
        "└──── bloco ainda em streaming ────"
    };
    lines.push(Line::from(vec![Span::raw("  "), Span::styled(footer, border)]));
}

/// Quebra uma linha de código por caracteres, preservando a indentação exata
/// (o wrap_text comum colapsa os espaços do início, o que estraga o código).
fn wrap_code_line(line: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    if line.width() <= width {
        return vec![line.to_string()];
    }
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    let mut used = 0usize;
    for ch in line.chars() {
        let char_width = ch.width().unwrap_or(0);
        if used + char_width > width && used > 0 {
            parts.push(std::mem::take(&mut current));
            used = 0;
        }
        current.push(ch);
        used += char_width;
    }
    if !current.is_empty() {
        parts.push(current);
    }
    parts
}

fn draw_input(frame: &mut Frame, app: &App, area: Rect) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(if app.streaming {
            WARN
        } else {
            Color::Rgb(60, 64, 78)
        }))
        .title(Span::styled(
            if app.streaming {
                " aguardando resposta… "
            } else {
                " mensagem "
            },
            Style::default().fg(if app.streaming { WARN } else { ACCENT }),
        ))
        .style(Style::default().bg(PANEL));
    let inner = block.inner(area);
    frame.render_widget(block, area);

    let avail = inner.width.saturating_sub(2) as usize;
    let mut start = app.cursor;
    let mut used = 0;
    while start > 0 {
        let char_width = app.input[start - 1].width().unwrap_or(0);
        if used + char_width > avail {
            break;
        }
        used += char_width;
        start -= 1;
    }
    let cursor_width: usize = app.input[start..app.cursor]
        .iter()
        .map(|c| c.width().unwrap_or(0))
        .sum();

    let mut shown = String::new();
    let mut shown_width = 0;
    for ch in &app.input[start..] {
        let char_width = ch.width().unwrap_or(0);
        if shown_width + char_width > avail {
            break;
        }
        shown.push(*ch);
        shown_width += char_width;
    }

    let mut spans = vec![Span::styled(
        "› ",
        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
    )];
    if shown.is_empty() {
        spans.push(Span::styled(
            "Digite sua mensagem ou /help",
            Style::default().fg(MUTED).add_modifier(Modifier::ITALIC),
        ));
    } else {
        spans.push(Span::styled(shown, Style::default().fg(Color::White)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), inner);

    if matches!(app.modal, Modal::None) {
        let x = inner.x + 2 + cursor_width.min(avail) as u16;
        frame.set_cursor_position((x, inner.y));
    }
}

fn draw_footer(frame: &mut Frame, app: &App, area: Rect) {
    if let Some(status) = app.visible_status() {
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(" ✓ ", Style::default().fg(OK)),
                Span::styled(status.to_string(), Style::default().fg(WARN)),
            ])),
            area,
        );
        return;
    }

    let hint = match &app.modal {
        Modal::None => {
            if app.streaming {
                "Esc cancelar · Tab trocar provedor · F2 gerenciar · Ctrl+C sair"
            } else {
                "Enter enviar · Ctrl+K conectar chave · Tab provedor · F3 modelo · F2 gerenciar · F1 ajuda"
            }
        }
        Modal::Help => "qualquer tecla fecha",
        Modal::Onboarding { .. } => "↑/↓ escolher · Enter confirmar · Esc pular",
        Modal::KeyInput { .. } => {
            if app.validating {
                "testando a conexão com a API… aguarde · Esc cancelar"
            } else {
                "digite ou cole a chave · Ctrl+R mostrar · Enter salvar e testar · Esc cancelar"
            }
        }
        Modal::ProviderPicker { .. } => "↑/↓ escolher · Enter ativar/conectar · Esc fechar",
        Modal::ModelPicker { .. } => {
            "↑/↓ escolher · Enter confirmar · c personalizado · Esc fechar"
        }
        Modal::CustomModel { .. } => "digite o nome do modelo · Enter confirmar · Esc cancelar",
        Modal::ModelBrowser { .. } => {
            "↑/↓ escolher · Enter usar · c personalizado · r atualizar · Esc fechar"
        }
        Modal::Manager { .. } => {
            "a adicionar · e editar · c chave · d remover · espaço habilitar · Enter ativar · Esc fechar"
        }
        Modal::Form(_) => "Tab próximo campo · ←/→ alterar opção · Enter salvar · Esc cancelar",
        Modal::ConfirmDelete { .. } => "y remover · n cancelar",
    };
    frame.render_widget(
        Paragraph::new(Line::from(Span::styled(
            format!(" {hint}"),
            Style::default().fg(MUTED),
        ))),
        area,
    );
}

fn draw_modal(frame: &mut Frame, app: &App, area: Rect) {
    match &app.modal {
        Modal::None => {}
        Modal::Help => draw_help(frame, app, area),
        Modal::Onboarding { cursor } => draw_onboarding(frame, area, *cursor),
        Modal::KeyInput {
            provider,
            input,
            reveal,
            error,
        } => draw_key_input(frame, app, area, provider, input, *reveal, error.as_deref()),
        Modal::ProviderPicker { cursor } => draw_provider_picker(frame, app, area, *cursor),
        Modal::ModelPicker { cursor } => draw_model_picker(frame, app, area, *cursor),
        Modal::ModelBrowser { cursor } => draw_model_browser(frame, app, area, *cursor),
        Modal::CustomModel { input } => draw_custom_model(frame, area, input),
        Modal::Manager { cursor } => draw_manager(frame, app, area, *cursor),
        Modal::Form(draft) => draw_form(frame, area, draft),
        Modal::ConfirmDelete { name } => draw_confirm_delete(frame, area, name),
    }
}

fn modal_rect(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(2)).max(20);
    let height = height.min(area.height.saturating_sub(2)).max(5);
    Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    }
}

fn panel_block(title: &str) -> Block<'static> {
    Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(ACCENT))
        .title(Span::styled(
            format!(" {title} "),
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ))
        .style(Style::default().bg(PANEL))
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let mut lines: Vec<Line> = Vec::new();
    let dim = Style::default().fg(MUTED);
    let text = Style::default().fg(Color::Gray);

    let sections: [(&str, &[(&str, &str)]); 3] = [
        (
            "ENTRADA",
            &[
                ("Enter", "envia a mensagem"),
                ("Tab", "troca de provedor"),
                ("F3", "escolhe o modelo"),
                ("F2", "gerencia provedores"),
                ("PgUp/PgDn", "rola a conversa"),
                ("Esc", "cancela resposta / limpa entrada"),
                ("Ctrl+K", "conecta a chave de uma API"),
                ("Ctrl+N", "nova conversa"),
                ("Ctrl+E", "exporta a conversa em Markdown"),
                ("Ctrl+S", "salva o código da resposta em arquivo"),
                ("Ctrl+U / Ctrl+W", "limpa / apaga palavra"),
                ("Ctrl+C", "sai"),
            ],
        ),
        (
            "COMANDOS",
            &[
                ("/help", "esta ajuda"),
                ("/new", "começa uma conversa nova"),
                ("/providers", "lista os provedores configurados"),
                ("/provider <nome>", "ativa um provedor"),
                ("/connect [provedor]", "conecta ou troca a chave de API"),
                ("/model <nome>", "define o modelo"),
                ("/models", "busca os modelos disponíveis na API"),
                ("/export [arquivo]", "exporta a conversa"),
                ("/save [arquivo]", "salva os blocos de código em arquivos editáveis"),
                ("/quit", "sai"),
            ],
        ),
        (
            "GERENCIAMENTO",
            &[
                ("a / e / d", "adicionar / editar / remover provedor"),
                ("c", "conecta a chave do provedor"),
                ("espaço", "habilita ou desabilita"),
                ("Enter", "define como provedor ativo"),
            ],
        ),
    ];

    for (title, entries) in sections {
        lines.push(Line::from(Span::styled(
            title,
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        )));
        for (key, description) in entries {
            lines.push(Line::from(vec![
                Span::styled(format!("  {key:<18}"), Style::default().fg(OK)),
                Span::styled(*description, text),
            ]));
        }
        lines.push(Line::from(""));
    }
    lines.push(Line::from(vec![
        Span::styled("  Config: ", dim),
        Span::styled(app.config_path.display().to_string(), dim),
    ]));
    lines.push(Line::from(Span::styled(
        "  Chaves: prefira api_key_env (GROQ_API_KEY, GEMINI_API_KEY, ...).",
        dim,
    )));

    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = modal_rect(area, 84, height);
    frame.render_widget(Clear, rect);
    frame.render_widget(Paragraph::new(lines).block(panel_block("ajuda")), rect);
}

fn draw_onboarding(frame: &mut Frame, area: Rect, cursor: usize) {
    let dim = Style::default().fg(MUTED);
    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            "Conecte uma API de IA para começar.",
            Style::default().fg(Color::Gray),
        )),
        Line::from(Span::styled(
            "As chaves ficam salvas apenas neste computador.",
            dim,
        )),
        Line::from(""),
    ];
    let options = [
        "Conectar uma API com chave (Groq, Gemini, OpenAI...)",
        "Usar Ollama local (sem chave)",
        "Usar llamafile local (sem chave)",
        "Configurar depois",
    ];
    for (index, option) in options.iter().enumerate() {
        let selected = index == cursor;
        lines.push(Line::from(vec![
            Span::styled(
                if selected { "▸ " } else { "  " },
                Style::default().fg(ACCENT),
            ),
            Span::styled(
                *option,
                if selected {
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                },
            ),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Ctrl+K conecta uma chave a qualquer momento · Tab troca de provedor",
        dim,
    )));
    lines.push(Line::from(Span::styled(
        "F2 gerencia provedores · F3 escolhe o modelo · F1 mostra a ajuda",
        dim,
    )));
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Também funciona com variáveis de ambiente: GROQ_API_KEY,",
        dim,
    )));
    lines.push(Line::from(Span::styled(
        "GEMINI_API_KEY, OPENAI_API_KEY, ANTHROPIC_API_KEY, ...",
        dim,
    )));

    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = modal_rect(area, 76, height);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(panel_block("bem-vindo ao decom-ia")),
        rect,
    );
}

fn draw_key_input(
    frame: &mut Frame,
    app: &App,
    area: Rect,
    provider_name: &str,
    input: &str,
    reveal: bool,
    error: Option<&str>,
) {
    let provider = app
        .config
        .providers
        .iter()
        .find(|p| p.name == provider_name);
    let mut lines: Vec<Line> = vec![
        Line::from(Span::styled(
            "Cole ou digite sua chave de API. Enter salva.",
            Style::default().fg(Color::Gray),
        )),
        Line::from(""),
    ];
    let shown = if reveal {
        input.to_string()
    } else {
        "•".repeat(input.chars().count())
    };
    lines.push(Line::from(vec![
        Span::styled(
            "› ",
            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
        ),
        Span::styled(fit(&shown, 58), Style::default().fg(Color::White)),
        Span::styled("▊", Style::default().fg(ACCENT)),
    ]));
    // Contagem visível: com a chave oculta, é assim que dá para conferir se colou tudo.
    let chars = input.chars().count();
    if chars > 0 {
        let label = if chars == 1 {
            "1 caractere".to_string()
        } else {
            format!("{chars} caracteres")
        };
        lines.push(Line::from(Span::styled(label, Style::default().fg(MUTED))));
    }
    lines.push(Line::from(""));

    if let Some(provider) = provider {
        if let Some(env_name) = provider
            .api_key_env
            .as_deref()
            .filter(|e| !e.trim().is_empty())
        {
            lines.push(Line::from(vec![
                Span::styled("variável de ambiente: ", Style::default().fg(MUTED)),
                Span::styled(env_name.to_string(), Style::default().fg(OK)),
                Span::styled(" (fallback)", Style::default().fg(MUTED)),
            ]));
        }
        if provider.api_key.is_some() {
            lines.push(Line::from(Span::styled(
                "já existe uma chave salva; digitar substitui",
                Style::default().fg(WARN),
            )));
        }
    }
    if app.validating {
        lines.push(Line::from(Span::styled(
            "⟳ testando a conexão com a API…",
            Style::default().fg(WARN),
        )));
    } else if let Some(error) = error {
        lines.push(Line::from(Span::styled(
            format!("✗ {}", fit(error, 72)),
            Style::default().fg(Color::Rgb(230, 110, 110)),
        )));
    }
    lines.push(Line::from(Span::styled(
        "Ctrl+R mostrar/ocultar · Ctrl+U limpar · Esc cancelar",
        Style::default().fg(MUTED),
    )));

    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = modal_rect(area, 78, height.max(8));
    frame.render_widget(Clear, rect);
    let tier = provider
        .filter(|p| p.tier == Tier::Free)
        .map(|_| " · GRÁTIS")
        .unwrap_or("");
    let title = format!("conectar chave · {provider_name}{tier}");
    frame.render_widget(Paragraph::new(lines).block(panel_block(&title)), rect);
}

fn draw_provider_picker(frame: &mut Frame, app: &App, area: Rect, cursor: usize) {
    let mut lines: Vec<Line> = Vec::new();
    let enabled = app.enabled_providers();
    for (position, index) in enabled.iter().enumerate() {
        let provider = &app.config.providers[*index];
        let selected = position == cursor;
        let active = app.active == Some(*index);
        let key_state = if provider.has_credentials() {
            Span::styled("chave ok", Style::default().fg(OK))
        } else {
            Span::styled("sem chave", Style::default().fg(WARN))
        };
        let tier_color = if provider.tier == Tier::Free {
            OK
        } else {
            Color::Rgb(220, 140, 220)
        };
        let name_style = if selected {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default().fg(Color::Gray)
        };
        let prefix = if selected {
            "▸ "
        } else if active {
            "● "
        } else {
            "  "
        };
        lines.push(Line::from(vec![
            Span::styled(
                prefix,
                Style::default().fg(if selected { ACCENT } else { OK }),
            ),
            Span::styled(fit(&provider.name, 26), name_style),
            Span::raw("  "),
            Span::styled(
                format!("{:<7}", provider.tier.label()),
                Style::default().fg(tier_color),
            ),
            Span::raw(" "),
            key_state,
        ]));
        lines.push(Line::from(Span::styled(
            format!(
                "    {} · {} modelos",
                provider.flavor.label(),
                provider.models.len()
            ),
            Style::default().fg(MUTED),
        )));
    }
    if lines.is_empty() {
        lines.push(Line::from(Span::styled(
            "nenhum provedor habilitado — use F2",
            Style::default().fg(WARN),
        )));
    }
    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = modal_rect(area, 62, height.max(6));
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(panel_block("trocar provedor")),
        rect,
    );
}

fn draw_model_picker(frame: &mut Frame, app: &App, area: Rect, cursor: usize) {
    let models = app
        .active_provider()
        .map(|p| p.models.clone())
        .unwrap_or_default();
    let mut lines: Vec<Line> = Vec::new();
    for (position, model) in models.iter().enumerate() {
        let selected = position == cursor;
        let current = model == &app.model;
        let prefix = if selected {
            "▸ "
        } else if current {
            "● "
        } else {
            "  "
        };
        lines.push(Line::from(vec![
            Span::styled(
                prefix,
                Style::default().fg(if selected { ACCENT } else { OK }),
            ),
            Span::styled(
                model.clone(),
                if selected {
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                },
            ),
        ]));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "c — digitar um modelo personalizado",
        Style::default().fg(MUTED),
    )));
    let name = app
        .active_provider()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = modal_rect(area, 64, height.max(6));
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(panel_block(&format!("modelo · {name}"))),
        rect,
    );
}

fn draw_model_browser(frame: &mut Frame, app: &App, area: Rect, cursor: usize) {
    let models = &app.fetched_models;
    let total = models.len();
    let max_rows = area.height.saturating_sub(6).max(1) as usize;
    let start = cursor
        .saturating_sub(max_rows / 2)
        .min(total.saturating_sub(max_rows));
    let end = (start + max_rows).min(total);

    let mut lines: Vec<Line> = vec![Line::from(Span::styled(
        format!("{total} modelos disponíveis na API"),
        Style::default().fg(MUTED),
    ))];
    for (position, model) in models.iter().enumerate().take(end).skip(start) {
        let selected = position == cursor;
        let current = model == &app.model;
        let prefix = if selected {
            "▸ "
        } else if current {
            "● "
        } else {
            "  "
        };
        lines.push(Line::from(vec![
            Span::styled(
                prefix,
                Style::default().fg(if selected { ACCENT } else { OK }),
            ),
            Span::styled(
                model.clone(),
                if selected {
                    Style::default()
                        .fg(Color::White)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(Color::Gray)
                },
            ),
        ]));
    }
    if start > 0 || end < total {
        lines.push(Line::from(Span::styled(
            format!("{}/{} · role para ver mais", cursor + 1, total),
            Style::default().fg(MUTED),
        )));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "c — digitar um modelo personalizado · r — atualizar lista",
        Style::default().fg(MUTED),
    )));
    let name = app
        .active_provider()
        .map(|p| p.name.clone())
        .unwrap_or_default();
    let height = (lines.len() as u16 + 2).min(area.height.saturating_sub(2));
    let rect = modal_rect(area, 72, height.max(6));
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(panel_block(&format!("modelos da API · {name}"))),
        rect,
    );
}

fn draw_custom_model(frame: &mut Frame, area: Rect, input: &str) {
    let rect = modal_rect(area, 66, 6);
    frame.render_widget(Clear, rect);
    let lines = vec![
        Line::from(vec![
            Span::styled("› ", Style::default().fg(ACCENT)),
            Span::styled(input.to_string(), Style::default().fg(Color::White)),
            Span::styled("▊", Style::default().fg(ACCENT)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "Ex.: gpt-4o-mini, claude-sonnet-4-5, gemini-2.0-flash",
            Style::default().fg(MUTED),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines).block(panel_block("modelo personalizado")),
        rect,
    );
}

fn draw_manager(frame: &mut Frame, app: &App, area: Rect, cursor: usize) {
    let mut lines: Vec<Line> = Vec::new();
    lines.push(Line::from(Span::styled(
        format!(
            "{} {:<18} {:<10} {:<8} {:<10} {}",
            "  ", "NOME", "FORMATO", "CATEG.", "CHAVE", "BASE URL"
        ),
        Style::default().fg(MUTED).add_modifier(Modifier::BOLD),
    )));
    lines.push(Line::from(Span::styled(
        "─".repeat(84),
        Style::default().fg(Color::Rgb(60, 64, 78)),
    )));

    for (index, provider) in app.config.providers.iter().enumerate() {
        let selected = index == cursor;
        let active = app.active == Some(index);
        let prefix = if selected {
            "▸"
        } else if active {
            "●"
        } else {
            " "
        };
        let state = if provider.enabled { "●" } else { "○" };
        let key = if !provider.requires_key {
            "local".to_string()
        } else if provider.has_credentials() {
            "ok".to_string()
        } else {
            "ausente".to_string()
        };
        let row = format!(
            "{} {} {:<18} {:<10} {:<8} {:<10} {}",
            prefix,
            state,
            fit(&provider.name, 18),
            provider.flavor.label(),
            provider.tier.label(),
            key,
            fit(&provider.base_url, 30),
        );
        let style = if selected {
            Style::default()
                .fg(Color::White)
                .add_modifier(Modifier::BOLD)
        } else if !provider.enabled {
            Style::default().fg(Color::Rgb(100, 100, 110))
        } else if provider.requires_key && !provider.has_credentials() {
            Style::default().fg(WARN)
        } else {
            Style::default().fg(Color::Gray)
        };
        lines.push(Line::from(Span::styled(row, style)));
    }

    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "Ocultos da lista de conversa: provedores desabilitados (○).",
        Style::default().fg(MUTED),
    )));

    let height = (app.config.providers.len() as u16 + 6)
        .min(area.height.saturating_sub(2))
        .max(8);
    let rect = modal_rect(area, 90, height);
    frame.render_widget(Clear, rect);
    frame.render_widget(
        Paragraph::new(lines).block(panel_block("gerenciar provedores")),
        rect,
    );
}

fn draw_form(frame: &mut Frame, area: Rect, draft: &ProviderDraft) {
    let mut lines: Vec<Line> = Vec::new();
    for field in 0..ProviderDraft::count() {
        let focused = field == draft.focus;
        let label = ProviderDraft::label(field);
        let value = if field == 4 && focused {
            draft.api_key.clone()
        } else {
            draft.display_value(field)
        };
        let value = if value.is_empty() {
            if ProviderDraft::is_toggle(field) {
                value
            } else {
                "—".to_string()
            }
        } else {
            value
        };
        let mut spans = vec![
            Span::styled(
                if focused { "▸ " } else { "  " },
                Style::default().fg(ACCENT),
            ),
            Span::styled(
                format!("{label:<32}"),
                Style::default().fg(if focused { Color::White } else { MUTED }),
            ),
            Span::styled(fit(&value, 36), Style::default().fg(Color::White)),
        ];
        if focused && ProviderDraft::is_toggle(field) {
            spans.push(Span::styled("  ←/→", Style::default().fg(ACCENT)));
        }
        lines.push(Line::from(spans));
    }
    lines.push(Line::from(""));
    lines.push(Line::from(Span::styled(
        "A chave também pode vir de api_key_env; ela tem prioridade sobre a literal.",
        Style::default().fg(MUTED),
    )));

    let title = if draft.original.is_some() {
        "editar provedor"
    } else {
        "adicionar provedor"
    };
    let rect = modal_rect(
        area,
        86,
        (lines.len() as u16 + 2)
            .min(area.height.saturating_sub(2))
            .max(12),
    );
    frame.render_widget(Clear, rect);
    frame.render_widget(Paragraph::new(lines).block(panel_block(title)), rect);
}

fn draw_confirm_delete(frame: &mut Frame, area: Rect, name: &str) {
    let rect = modal_rect(area, 60, 7);
    frame.render_widget(Clear, rect);
    let lines = vec![
        Line::from(vec![
            Span::styled("Remover o provedor ", Style::default().fg(Color::Gray)),
            Span::styled(
                format!("'{name}'"),
                Style::default().fg(WARN).add_modifier(Modifier::BOLD),
            ),
            Span::styled("?", Style::default().fg(Color::Gray)),
        ]),
        Line::from(""),
        Line::from(Span::styled(
            "y — remover     n — cancelar",
            Style::default().fg(MUTED),
        )),
    ];
    frame.render_widget(
        Paragraph::new(lines)
            .alignment(Alignment::Left)
            .block(panel_block("confirmar")),
        rect,
    );
}

fn fit(text: &str, width: usize) -> String {
    if width == 0 {
        return String::new();
    }
    if text.width() <= width {
        return text.to_string();
    }
    if width == 1 {
        return "…".to_string();
    }
    let mut output = String::new();
    let mut used = 0;
    for ch in text.chars() {
        let char_width = ch.width().unwrap_or(0);
        if used + char_width + 1 > width {
            break;
        }
        output.push(ch);
        used += char_width;
    }
    output.push('…');
    output
}

/// Quebra o texto em linhas de largura máxima, respeitando palavras e novas linhas.
pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut output: Vec<String> = Vec::new();

    for raw in text.split('\n') {
        if raw.trim_end().is_empty() {
            output.push(String::new());
            continue;
        }
        let mut line = String::new();
        let mut line_width = 0usize;

        for word in raw.split(' ') {
            let word_width = word.width();
            if line_width == 0 {
                if word_width <= width {
                    line.push_str(word);
                    line_width = word_width;
                } else {
                    push_long_word(&mut output, &mut line, &mut line_width, word, width);
                }
            } else if line_width + 1 + word_width <= width {
                line.push(' ');
                line.push_str(word);
                line_width += 1 + word_width;
            } else {
                output.push(std::mem::take(&mut line));
                line_width = 0;
                if word_width <= width {
                    line.push_str(word);
                    line_width = word_width;
                } else {
                    push_long_word(&mut output, &mut line, &mut line_width, word, width);
                }
            }
        }
        output.push(line);
    }

    if output.is_empty() {
        output.push(String::new());
    }
    output
}

fn push_long_word(
    output: &mut Vec<String>,
    line: &mut String,
    line_width: &mut usize,
    word: &str,
    width: usize,
) {
    for ch in word.chars() {
        let char_width = ch.width().unwrap_or(0);
        if *line_width + char_width > width {
            output.push(std::mem::take(line));
            *line_width = 0;
        }
        line.push(ch);
        *line_width += char_width;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wraps_by_words_and_newlines() {
        assert_eq!(wrap_text("hello world", 5), vec!["hello", "world"]);
        assert_eq!(wrap_text("a\n\nb", 10), vec!["a", "", "b"]);
        assert_eq!(wrap_text("", 10), vec![""]);
    }

    #[test]
    fn wraps_long_words_by_character() {
        assert_eq!(wrap_text("abcdefgh", 3), vec!["abc", "def", "gh"]);
    }

    #[test]
    fn fit_truncates_with_ellipsis() {
        assert_eq!(fit("abcdef", 4), "abc…");
        assert_eq!(fit("abc", 4), "abc");
    }

    #[test]
    fn wrap_code_line_preserves_indentation() {
        // Indentação não pode ser engolida pelo quebra de linha do código.
        assert_eq!(wrap_code_line("    let x = 1;", 20), vec!["    let x = 1;"]);
    }

    #[test]
    fn wrap_code_line_breaks_long_lines() {
        assert_eq!(wrap_code_line("abcdef", 4), vec!["abcd", "ef"]);
        // Linha vazia e largura mínima não travam (0 vira 1 coluna).
        assert_eq!(wrap_code_line("", 1), vec![""]);
        assert_eq!(wrap_code_line("ab", 0), vec!["a", "b"]);
    }
}

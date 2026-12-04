//! Blocos de código nas mensagens da conversa.
//!
//! A IA responde em Markdown; o código vem cercado por ``` (fences). Este
//! módulo encontra esses blocos para três coisas:
//!
//! 1. renderizar o código com formato próprio na conversa (`ui.rs`);
//! 2. copiar um bloco direto para o clipboard (`Ctrl+Y`, `/copiar`);
//! 3. salvar um bloco como arquivo editável na máquina (`/salvar`).
//!
//! Copiar e salvar usam sempre o texto ORIGINAL, nunca as linhas renderizadas
//! (que sofrem quebra e recorte conforme a largura do terminal).

use crate::app::{ChatEntry, Role};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    /// Linguagem declarada após o ``` (ex.: "js", "python"); ausente quando
    /// o fence não declara nada.
    pub language: Option<String>,
    /// Código original, sem as linhas de fence.
    pub code: String,
    /// Falso quando o fence ainda não foi fechado (resposta em andamento).
    pub complete: bool,
}

impl CodeBlock {
    /// Rótulo curto da linguagem para a interface.
    pub fn lang_label(&self) -> &str {
        self.language.as_deref().unwrap_or("texto")
    }

    pub fn line_count(&self) -> usize {
        self.code.lines().count()
    }

    /// Primeira linha não vazia, cortada — serve de prévia na lista de blocos.
    pub fn preview(&self) -> String {
        const MAX: usize = 56;
        let first = self
            .code
            .lines()
            .find(|line| !line.trim().is_empty())
            .unwrap_or("")
            .trim();
        if first.chars().count() <= MAX {
            first.to_string()
        } else {
            let cut: String = first.chars().take(MAX).collect();
            format!("{cut}…")
        }
    }

    /// Nome sugerido ao salvar: codigo-N.ext, com a extensão da linguagem.
    pub fn default_filename(&self, number: usize) -> String {
        let extension = extension_for(self.language.as_deref().unwrap_or(""));
        format!("codigo-{number}.{extension}")
    }
}

/// Um trecho de mensagem: texto comum ou um bloco de código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Text(String),
    Code(CodeBlock),
}

/// Divide o conteúdo de uma mensagem em segmentos de texto e de código.
///
/// Regras do parser (mesmo comportamento do Markdown comum):
/// - abre fence: linha que, ignorando espaços à esquerda, começa com ```;
///   o que vier depois na mesma linha é a linguagem ("```js corte" → "js");
/// - fecha fence: qualquer linha ``` enquanto um bloco está aberto;
/// - fence sem par de fechamento vira um bloco incompleto (útil enquanto a
///   resposta está sendo gerada);
/// - linhas dentro do bloco mantêm a indentação original.
pub fn split_segments(text: &str) -> Vec<Segment> {
    if !text.contains("```") {
        return vec![Segment::Text(text.to_string())];
    }

    let mut segments: Vec<Segment> = Vec::new();
    let mut text_buffer = String::new();
    let mut open: Option<CodeBlock> = None;
    let mut code_started = false;

    for line in text.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            if let Some(mut block) = open.take() {
                block.complete = true;
                segments.push(Segment::Code(block));
            } else {
                if !text_buffer.is_empty() {
                    segments.push(Segment::Text(std::mem::take(&mut text_buffer)));
                }
                let info = trimmed.trim_start_matches('`').trim();
                let language = info
                    .split_whitespace()
                    .next()
                    .map(|lang| lang.to_lowercase())
                    .filter(|lang| !lang.is_empty());
                open = Some(CodeBlock {
                    language,
                    code: String::new(),
                    complete: false,
                });
                code_started = false;
            }
            continue;
        }

        if let Some(block) = open.as_mut() {
            if code_started {
                block.code.push('\n');
            }
            block.code.push_str(line);
            code_started = true;
        } else {
            text_buffer.push_str(line);
            text_buffer.push('\n');
        }
    }

    match open {
        Some(block) => segments.push(Segment::Code(block)),
        None if !text_buffer.is_empty() => segments.push(Segment::Text(text_buffer)),
        _ => {}
    }

    segments
}

/// Todos os blocos de código de um texto.
pub fn collect_code_blocks(text: &str) -> Vec<CodeBlock> {
    split_segments(text)
        .into_iter()
        .filter_map(|segment| match segment {
            Segment::Code(block) => Some(block),
            Segment::Text(_) => None,
        })
        .collect()
}

/// Blocos de código da conversa inteira, em ordem: mensagens do usuário e da
/// IA (na ordem em que aparecem) e, por último, o texto ainda em streaming.
pub fn from_conversation(messages: &[ChatEntry], streaming_text: &str) -> Vec<CodeBlock> {
    let mut blocks = Vec::new();
    for entry in messages {
        if matches!(entry.role, Role::User | Role::Assistant) {
            blocks.extend(collect_code_blocks(&entry.content));
        }
    }
    if !streaming_text.is_empty() {
        blocks.extend(collect_code_blocks(streaming_text));
    }
    blocks
}

/// Extensão de arquivo para salvar um bloco, a partir da linguagem declarada.
pub fn extension_for(language: &str) -> &'static str {
    match language.trim().to_lowercase().as_str() {
        "js" | "javascript" | "node" | "nodejs" => "js",
        "jsx" => "jsx",
        "ts" | "typescript" => "ts",
        "tsx" => "tsx",
        "py" | "python" => "py",
        "rs" | "rust" => "rs",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" | "sass" => "scss",
        "json" => "json",
        "yaml" | "yml" => "yml",
        "toml" => "toml",
        "sh" | "bash" | "shell" | "zsh" | "console" | "terminal" => "sh",
        "powershell" | "pwsh" | "ps1" => "ps1",
        "bat" | "batch" | "cmd" => "bat",
        "java" => "java",
        "kt" | "kotlin" => "kt",
        "swift" => "swift",
        "c" => "c",
        "cpp" | "c++" => "cpp",
        "cs" | "csharp" | "c#" => "cs",
        "go" | "golang" => "go",
        "rb" | "ruby" => "rb",
        "php" => "php",
        "sql" => "sql",
        "xml" | "svg" => "xml",
        "md" | "markdown" => "md",
        "lua" => "lua",
        "dart" => "dart",
        _ => "txt",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(language: Option<&str>, code: &str, complete: bool) -> CodeBlock {
        CodeBlock {
            language: language.map(str::to_string),
            code: code.to_string(),
            complete,
        }
    }

    #[test]
    fn parses_block_with_language() {
        let blocks = collect_code_blocks("olha isso:\n```js\nconst a = 1;\n```\nfim");
        assert_eq!(blocks, vec![block(Some("js"), "const a = 1;", true)]);
    }

    #[test]
    fn parses_multiple_blocks_in_order() {
        let text = "um\n```py\nprint(1)\n```\nmeio\n```html\n<p>oi</p>\n```\nfim";
        let blocks = collect_code_blocks(text);
        assert_eq!(
            blocks,
            vec![
                block(Some("py"), "print(1)", true),
                block(Some("html"), "<p>oi</p>", true),
            ]
        );
    }

    #[test]
    fn unclosed_fence_is_incomplete() {
        let blocks = collect_code_blocks("gerando:\n```py\nprint(1)");
        assert_eq!(blocks, vec![block(Some("py"), "print(1)", false)]);
    }

    #[test]
    fn keeps_indentation_and_empty_lines() {
        let text = "```\nfunction a() {\n  return 1;\n\n}\n```";
        let blocks = collect_code_blocks(text);
        assert_eq!(blocks[0].code, "function a() {\n  return 1;\n\n}");
        assert!(blocks[0].language.is_none());
    }

    #[test]
    fn language_takes_first_word_only() {
        let blocks = collect_code_blocks("```Rust edition2021\nfn main() {}\n```");
        assert_eq!(blocks[0].language.as_deref(), Some("rust"));
    }

    #[test]
    fn indented_fence_works() {
        let blocks = collect_code_blocks("  ```js\n  let x = 1;\n  ```");
        assert_eq!(blocks[0].language.as_deref(), Some("js"));
        assert_eq!(blocks[0].code, "  let x = 1;");
    }

    #[test]
    fn text_without_fences_stays_whole() {
        let segments = split_segments("apenas texto com `crase simples`");
        assert_eq!(
            segments,
            vec![Segment::Text("apenas texto com `crase simples`".to_string())]
        );
    }

    #[test]
    fn split_segments_preserves_text_and_code() {
        let segments = split_segments("antes\n```js\na()\n```\ndepois");
        assert_eq!(segments.len(), 3);
        assert!(matches!(&segments[0], Segment::Text(t) if t == "antes\n"));
        assert!(matches!(&segments[1], Segment::Code(b) if b.code == "a()"));
        assert!(matches!(&segments[2], Segment::Text(t) if t == "depois\n"));
    }

    #[test]
    fn from_conversation_includes_user_and_assistant_but_not_notes() {
        let messages = vec![
            ChatEntry {
                role: Role::User,
                content: "me dá um css\n```css\nbody{}\n```".to_string(),
                meta: String::new(),
            },
            ChatEntry {
                role: Role::Note,
                content: "```js\nfalso()\n```".to_string(),
                meta: String::new(),
            },
            ChatEntry {
                role: Role::Assistant,
                content: "aqui vai\n```html\n<h1>oi</h1>\n```".to_string(),
                meta: "Groq · llama".to_string(),
            },
        ];
        let blocks = from_conversation(&messages, "");
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].lang_label(), "css");
        assert_eq!(blocks[1].lang_label(), "html");
    }

    #[test]
    fn from_conversation_includes_streaming() {
        let blocks = from_conversation(&[], "```json\n{\"a\": 1}\n```");
        assert_eq!(blocks.len(), 1);
        assert!(blocks[0].complete);
    }

    #[test]
    fn extension_mapping() {
        assert_eq!(extension_for("js"), "js");
        assert_eq!(extension_for("JavaScript"), "js");
        assert_eq!(extension_for("typescript"), "ts");
        assert_eq!(extension_for("python"), "py");
        assert_eq!(extension_for("rust"), "rs");
        assert_eq!(extension_for("shell"), "sh");
        assert_eq!(extension_for("powershell"), "ps1");
        assert_eq!(extension_for("html"), "html");
        assert_eq!(extension_for("yaml"), "yml");
        assert_eq!(extension_for(""), "txt");
        assert_eq!(extension_for("linguagem-inventada"), "txt");
    }

    #[test]
    fn default_filename_uses_extension() {
        let html = block(Some("html"), "", true);
        assert_eq!(html.default_filename(3), "codigo-3.html");
        let unknown = block(None, "", true);
        assert_eq!(unknown.default_filename(1), "codigo-1.txt");
    }

    #[test]
    fn preview_picks_first_non_empty_line() {
        let b = block(Some("js"), "\n\nconst contatos = [];\nsegunda", true);
        assert_eq!(b.preview(), "const contatos = [];");
        let long = block(
            None,
            "uma linha bem comprida que passa do limite de cinquenta e seis caracteres",
            true,
        );
        assert_eq!(long.preview().chars().count(), 57);
        assert!(long.preview().ends_with('…'));
    }

    #[test]
    fn line_counts() {
        assert_eq!(block(Some("js"), "a\nb\nc", true).line_count(), 3);
        assert_eq!(block(None, "", true).line_count(), 0);
    }
}

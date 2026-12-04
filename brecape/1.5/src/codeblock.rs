//! Blocos de código cercados (```` ```lang ... ``` ````) nas respostas da IA.
//!
//! Usado em dois lugares:
//! - `ui.rs` renderiza os trechos de código com destaque (moldura, cor e
//!   linguagem) no chat, inclusive enquanto a resposta está em streaming;
//! - `app.rs` salva cada bloco em um arquivo editável na máquina
//!   (`Ctrl+S` ou `/save [nome]`), usando a extensão certa para a linguagem.

/// Um bloco de código cercado por ```` ``` ````.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeBlock {
    /// Linguagem declarada na cerca (vazia se não informada).
    pub lang: String,
    /// Conteúdo entre as cercas, verbatim (tab preservado), `\n` como separador.
    pub code: String,
    /// `true` quando a cerca de fechamento foi encontrada. Durante o streaming
    /// o último bloco costuma estar aberto.
    pub closed: bool,
}

/// Um pedaço da resposta: prosa normal ou um bloco de código.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Segment {
    Text(String),
    Code(CodeBlock),
}

/// Divide a resposta em segmentos de prosa e blocos de código.
///
/// Regras (perdoa variações comuns da saída dos modelos):
/// - A cerca pode ter até espaços de indentação; reconhece ```` ``` ````,
///   ```` ```` ```` e linhas que começam com mais crases.
/// - A linguagem é o primeiro token após as crases (`rust ignore` → `rust`).
/// - Bloco sem cerca de fechamento (fim do texto no meio do streaming) é
///   retornado como `closed: false`.
/// - Remove `\r` de linhas CRLF e desindenta as linhas se a cerca estiver
///   indentada (listas no markdown).
pub fn split_segments(text: &str) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    let mut prose = String::new();
    let mut in_code = false;
    let mut code_lang = String::new();
    let mut code_lines: Vec<String> = Vec::new();
    let mut fence_indent = String::new();

    for raw in text.lines() {
        let line = raw.strip_suffix('\r').unwrap_or(raw);
        if in_code {
            // Cerca de fechamento: linha que começa (com a mesma indentação
            // tolerada) com crases e não tem conteúdo além delas.
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") && trimmed.trim_end_matches('`').trim().is_empty() {
                segments.push(Segment::Code(CodeBlock {
                    lang: std::mem::take(&mut code_lang),
                    code: dedent(code_lines.join("\n"), &fence_indent),
                    closed: true,
                }));
                in_code = false;
                code_lines = Vec::new();
                fence_indent = String::new();
            } else {
                code_lines.push(line.to_string());
            }
        } else {
            let indent_len = line.len() - line.trim_start().len();
            let trimmed = line.trim_start();
            if trimmed.starts_with("```") {
                // Fecha a prosa acumulada antes do bloco.
                let flushed = std::mem::take(&mut prose);
                if !flushed.trim().is_empty() {
                    segments.push(Segment::Text(flushed.trim_end().to_string()));
                }
                let after = trimmed.trim_start_matches('`');
                code_lang = after
                    .trim()
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .trim_matches('`')
                    .trim_matches(|c| c == '\'' || c == '"')
                    .to_lowercase();
                in_code = true;
                fence_indent = " ".repeat(indent_len.min(3));
            } else {
                prose.push_str(line);
                prose.push('\n');
            }
        }
    }

    if in_code {
        // Texto acabou no meio do bloco (resposta cortada ou streaming).
        segments.push(Segment::Code(CodeBlock {
            lang: code_lang,
            code: dedent(code_lines.join("\n"), &fence_indent),
            closed: false,
        }));
    } else if !prose.trim().is_empty() {
        segments.push(Segment::Text(prose.trim_end().to_string()));
    }

    segments
}

/// Extrai todos os blocos de código de um texto (mesma regra da renderização).
pub fn parse_code_blocks(text: &str) -> Vec<CodeBlock> {
    split_segments(text)
        .into_iter()
        .filter_map(|segment| match segment {
            Segment::Code(block) => Some(block),
            Segment::Text(_) => None,
        })
        .collect()
}

/// Remove o prefixo de indentação da cerca (quando todas as linhas o têm).
fn dedent(code: String, prefix: &str) -> String {
    if prefix.is_empty() {
        return code;
    }
    code.lines()
        .map(|line| line.strip_prefix(prefix).unwrap_or(line))
        .collect::<Vec<_>>()
        .join("\n")
}

/// Extensão de arquivo adequada para a linguagem do bloco.
pub fn lang_extension(lang: &str) -> &'static str {
    let lang = lang.trim().trim_start_matches('.').to_lowercase();
    match lang.as_str() {
        "rust" | "rs" => "rs",
        "python" | "py" | "python3" => "py",
        "javascript" | "js" | "node" | "nodejs" => "js",
        "typescript" | "ts" => "ts",
        "jsx" => "jsx",
        "tsx" => "tsx",
        "html" | "htm" => "html",
        "css" => "css",
        "scss" | "sass" => "scss",
        "json" => "json",
        "yaml" | "yml" => "yml",
        "toml" => "toml",
        "ini" => "ini",
        "sh" | "bash" | "zsh" | "shell" | "console" | "terminal" => "sh",
        "powershell" | "ps" | "ps1" => "ps1",
        "bat" | "batch" | "cmd" => "bat",
        "c" => "c",
        "cpp" | "c++" | "cxx" => "cpp",
        "csharp" | "cs" | "c#" => "cs",
        "java" => "java",
        "kotlin" | "kt" => "kt",
        "go" | "golang" => "go",
        "php" => "php",
        "ruby" | "rb" => "rb",
        "swift" => "swift",
        "dart" => "dart",
        "lua" => "lua",
        "sql" => "sql",
        "xml" => "xml",
        "markdown" | "md" => "md",
        "diff" | "patch" => "diff",
        "dockerfile" | "docker" => "dockerfile",
        _ => "txt",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(lang: &str, code: &str, closed: bool) -> CodeBlock {
        CodeBlock {
            lang: lang.to_string(),
            code: code.to_string(),
            closed,
        }
    }

    #[test]
    fn extrai_bloco_simples_com_linguagem() {
        let text = "Aqui vai:\n```rust\nfn main() {}\n```\nPronto.";
        assert_eq!(
            split_segments(text),
            vec![
                Segment::Text("Aqui vai:".to_string()),
                Segment::Code(block("rust", "fn main() {}", true)),
                Segment::Text("Pronto.".to_string()),
            ]
        );
    }

    #[test]
    fn bloco_sem_linguagem_e_sem_prosa() {
        let text = "```\nlinha1\nlinha2\n```";
        assert_eq!(
            parse_code_blocks(text),
            vec![block("", "linha1\nlinha2", true)]
        );
    }

    #[test]
    fn bloco_aberto_no_fim_conta_como_codigo() {
        let text = "```python\nprint(1)\nprint(2)";
        let blocks = parse_code_blocks(text);
        assert_eq!(blocks.len(), 1);
        assert!(!blocks[0].closed);
        assert_eq!(blocks[0].lang, "python");
        assert_eq!(blocks[0].code, "print(1)\nprint(2)");
    }

    #[test]
    fn varios_blocos_e_linguagem_com_token_extra() {
        let text = "a\n```rust ignore\nlet a = 1;\n```\nb\n```json\n{\"x\": 1}\n```";
        let blocks = parse_code_blocks(text);
        assert_eq!(blocks.len(), 2);
        assert_eq!(blocks[0].lang, "rust");
        assert_eq!(blocks[0].code, "let a = 1;");
        assert_eq!(blocks[1].lang, "json");
        assert_eq!(blocks[1].code, "{\"x\": 1}");
    }

    #[test]
    fn crlf_e_cercas_indentadas() {
        let text = "- item:\r\n  ```js\r\n  if (a) {\r\n    b();\r\n  }\r\n  ```\r\n";
        let blocks = parse_code_blocks(text);
        assert_eq!(blocks.len(), 1);
        assert_eq!(blocks[0].lang, "js");
        assert_eq!(blocks[0].code, "if (a) {\n  b();\n}");
    }

    #[test]
    fn texto_sem_codigo_vira_um_segmento_so() {
        let text = "só uma frase normal";
        assert_eq!(
            split_segments(text),
            vec![Segment::Text("só uma frase normal".to_string())]
        );
        assert!(parse_code_blocks(text).is_empty());
    }

    #[test]
    fn texto_vazio_nada_de_segmentos() {
        assert!(split_segments("").is_empty());
    }

    #[test]
    fn linguagens_tem_a_extensao_certa() {
        assert_eq!(lang_extension("rust"), "rs");
        assert_eq!(lang_extension("Rust"), "rs");
        assert_eq!(lang_extension("python"), "py");
        assert_eq!(lang_extension("javascript"), "js");
        assert_eq!(lang_extension("typescript"), "ts");
        assert_eq!(lang_extension("bash"), "sh");
        assert_eq!(lang_extension("powershell"), "ps1");
        assert_eq!(lang_extension("c++"), "cpp");
        assert_eq!(lang_extension("c#"), "cs");
        assert_eq!(lang_extension("golang"), "go");
        assert_eq!(lang_extension(""), "txt");
        assert_eq!(lang_extension("linguagem-desconhecida"), "txt");
        assert_eq!(lang_extension(".json"), "json");
    }
}

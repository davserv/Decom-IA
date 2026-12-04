//! Copiar texto para a área de transferência a partir do app de terminal.
//!
//! Duas rotas, em ordem:
//!
//! 1. **Clipboard nativo** (arboard) — funciona no Windows, Linux e macOS;
//!    é a rota preferida porque o texto fica no clipboard do sistema de
//!    verdade (cole com Ctrl+V em qualquer editor).
//! 2. **OSC 52** — sequência de escape que pede ao PRÓPRIO terminal para
//!    guardar o texto. Fallback quando o clipboard nativo falha (sessões
//!    Wayland sem XWayland, acesso por SSH, ambientes sem serviço de
//!    clipboard). Suportado pelo Windows Terminal, WezTerm, kitty,
//!    alacritty, foot, tmux (com configuração) e outros.
//!
//! Se as duas falharem, o app sugere `/salvar`, que grava o código em
//! arquivo — sem depender de clipboard nenhum.

use std::time::Duration;

/// Por qual rota o texto chegou ao clipboard — usado na mensagem de status.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CopiedVia {
    /// Clipboard nativo do sistema (arboard).
    Clipboard,
    /// Sequência OSC 52 interpretada pelo próprio terminal.
    Osc52,
}

/// Copia `text` para o clipboard.
///
/// Devolve `Ok(CopiedVia)` indicando por onde o texto chegou ou
/// `Err(motivo)` para exibir ao usuário.
pub fn copy_text(text: &str) -> Result<CopiedVia, String> {
    if text.trim().is_empty() {
        return Err("nada para copiar".to_string());
    }

    // O clipboard é um recurso compartilhado: se outro programa o mantiver
    // aberto por um instante, a tentativa falha. Repetir por até ~0,75 s
    // elimina quase todos os falsos negativos (mesma tática do colar no
    // Windows — ver app::read_clipboard).
    for attempt in 0..6 {
        match arboard::Clipboard::new() {
            Ok(mut clip) => {
                if clip.set_text(text.to_owned()).is_ok() {
                    // Alguns backends (X11/Wayland) servem o conteúdo enquanto
                    // a instância vive: um respiro antes de descartar evita que
                    // o clipboard fique "vazio" logo após o copiar.
                    std::thread::sleep(Duration::from_millis(120));
                    return Ok(CopiedVia::Clipboard);
                }
            }
            Err(_) if attempt + 1 < 6 => std::thread::sleep(Duration::from_millis(125)),
            Err(_) => break,
        }
    }

    if osc52_copy(text) {
        return Ok(CopiedVia::Osc52);
    }

    Err(
        "o terminal não repassou o clipboard — use /salvar para gravar o código em um arquivo"
            .to_string(),
    )
}

/// Fallback OSC 52: escreve a sequência de escape direto no stdout. O
/// terminal interpreta e guarda o texto no clipboard dele. Não imprime nada
/// visível, então não interfere no desenho da interface.
fn osc52_copy(text: &str) -> bool {
    use std::io::Write;

    let encoded = base64_encode(text.as_bytes());
    // Terminais limitam o tamanho do OSC 52; acima disso nem tentar — o
    // código gerado em conversa normal fica muito abaixo desse limite.
    if encoded.len() > 100_000 {
        return false;
    }

    let mut stdout = std::io::stdout();
    if write!(stdout, "\x1b]52;c;{encoded}\x07").is_err() {
        return false;
    }
    stdout.flush().is_ok()
}

const BASE64_ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Base64 padrão (RFC 4648, com padding) para o payload do OSC 52.
fn base64_encode(data: &[u8]) -> String {
    let mut output = String::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = chunk.get(1).copied().unwrap_or(0) as u32;
        let b2 = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        output.push(BASE64_ALPHABET[(n >> 18) as usize & 63] as char);
        output.push(BASE64_ALPHABET[(n >> 12) as usize & 63] as char);
        output.push(if chunk.len() > 1 {
            BASE64_ALPHABET[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        output.push(if chunk.len() > 2 {
            BASE64_ALPHABET[n as usize & 63] as char
        } else {
            '='
        });
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc_4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn base64_handles_utf8_and_long_input() {
        // "código" em UTF-8, verificado contra referência conhecida.
        assert_eq!(base64_encode("código".as_bytes()), "Y8OzZGlnbw==");
        let long: String = "decom-ia ".repeat(100);
        let encoded = base64_encode(long.as_bytes());
        assert_eq!(encoded.len(), long.len().div_ceil(3) * 4);
    }

    #[test]
    fn copy_text_rejects_empty() {
        assert!(copy_text("").is_err());
        assert!(copy_text("   ").is_err());
    }
}

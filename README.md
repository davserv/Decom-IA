# decom-ia

Chat de IA no terminal (TUI) para **gerenciar e conversar com várias APIs** — grátis e pagas — em um só lugar.

Feito em Rust, com streaming de respostas, troca rápida de provedor/modelo e um gerenciador de chaves integrado.

```
┌ decom-ia ─ ● Groq  GRÁTIS  · llama-3.3-70b-versatile ────────────────┐
│ provedores                 │ conversa                                │
│  ▸● Groq        GRÁTIS     │ ▌ você                                  │
│   ● Ollama      GRÁTIS     │   Explique ownership em Rust...          │
│   ◐ Gemini      GRÁTIS     │                                          │
│                            │ ▌ decom-ia  · Groq · llama-3.3-70b      │
│  MODELOS                   │   Ownership é o sistema de ...           │
│   ● llama-3.3-70b-versatile│                                          │
│   ○ llama-3.1-8b-instant   │                                          │
└────────────────────────────┴──────────────────────────────────────────┘
```

## Recursos

- **9 provedores pré-configurados**, com etiqueta `GRÁTIS` ou `PAGO`:
  Ollama (local), Groq, OpenRouter, Google Gemini, fireworks, Mistral, OpenAI, Anthropic e DeepSeek.
- **Três formatos de API**: OpenAI-compatível (`/chat/completions`), Anthropic (`/messages`) e Gemini (`streamGenerateContent`).
- **Streaming em tempo real** das respostas, com cancelamento por `Esc`.
- **Código em formato próprio**: os blocos que a IA responde aparecem com cabeçalho (`┌─ código · js`), régua lateral e rodapé (`╰─ fim do código · N linhas`).
- **Copiar código sem depender da seleção do terminal**: `Ctrl+Y` copia o último código gerado direto para a área de transferência (clipboard nativo; se indisponível, via OSC 52) e `Ctrl+G` abre a lista de todos os códigos da conversa.
- **Salvar código como arquivo**: `/salvar [n] arquivo` grava qualquer bloco em um arquivo editável na máquina, com extensão deduzida da linguagem (`codigo-1.js`, `codigo-2.py`…).
- **Gerenciamento dentro do app** (`F2`): adicionar, editar, habilitar/desabilitar, remover e ativar provedores — além de escolher o modelo (`F3`).
- **Chaves por variável de ambiente** (recomendado) ou direto na configuração.
- **Comandos rápidos**: `/new`, `/providers`, `/provider`, `/model`, `/models`, `/codigo`, `/copiar`, `/salvar`, `/export`, `/help`.
- **Teste de conexão**: ao salvar a chave, o app consulta a API e só grava se ela responder.
- **Modelos da API**: `/models` busca a lista real de modelos e permite escolher um.
- **Exportação da conversa** para Markdown.
- **Config persistente** em TOML.

## Instalação

### Releases prontas

Baixe o pacote do seu sistema na página de releases:

| Sistema | Arquivo |
| --- | --- |
| Linux x86_64 | `decom-ia-<versão>-linux-x86_64.tar.gz` |
| macOS (Intel + Apple Silicon) | `decom-ia-<versão>-macos-universal.zip` |
| Windows x86_64 | `decom-ia-<versão>-windows-x86_64.zip` |

No Linux:

```bash
tar -xzf decom-ia-*.tar.gz
cd decom-ia-*
sudo install -m755 decom-ia /usr/local/bin/decom-ia
# atalho com ícone (opcional)
install -Dm644 decom-ia.png ~/.local/share/icons/hicolor/1024x1024/apps/decom-ia.png
install -m644 decom-ia.desktop ~/.local/share/applications/decom-ia.desktop
```

No macOS, o zip traz o binário `decom-ia` e o `decom-ia.app` com ícone. Para usar no terminal:

```bash
./decom-ia
```

No Windows, extraia o zip e execute `decom-ia.exe` no Windows Terminal (recomendado).

### Compilando do código

Requer Rust estável (1.75+):

```bash
cargo build --release
./target/release/decom-ia
```

## Configuração

Na primeira execução o app cria:

- Linux: `~/.config/decom-ia/config.toml`
- macOS: `~/Library/Application Support/decom-ia/config.toml`
- Windows: `%APPDATA%\decom-ia\config.toml`

Ou defina `DECOMIA_CONFIG=/caminho/config.toml`.

### Conectar uma chave (jeito mais fácil)

Na primeira execução, o app abre uma tela de boas-vindas. Escolha **Conectar uma API com chave** e selecione o provedor. Depois disso, a qualquer momento:

1. Pressione `Ctrl+K` (ou digite `/connect`).
2. Escolha o provedor (ex.: Groq, Google Gemini, OpenAI).
3. Cole a chave com `Ctrl+V`/`Ctrl+Shift+V` (ou botão direito do mouse) e pressione `Enter`. Abaixo do campo aparece a contagem de caracteres, para conferir se colou tudo.
4. O app testa a conexão na hora consultando `/models`; se a chave for recusada, a tela mostra o erro e a chave **não** é salva — corrija e tente de novo.
5. Com a chave válida, o provedor fica ativo automaticamente. Use `/models` para escolher um modelo da lista real da API.

A chave fica salva no `config.toml` local, com permissão restrita (`600` no Linux/macOS). Na tela de gerenciamento (`F2`), `c` também conecta/troca a chave do provedor selecionado.

> No Windows (cmd, PowerShell ou Windows Terminal), `Ctrl+V` e `Shift+Insert` leem o clipboard do sistema diretamente (com novas tentativas por até 1,5 s se outro programa estiver usando a área de transferência) — o console de lá entrega texto colado como teclas soltas e podia cortar a chave. O texto colado é limpo automaticamente: espaços, quebras de linha, aspas das pontas e caracteres invisíveis copiados de páginas web são removidos. Se o atalho não responder, use o menu **Colar** do terminal (botão direito).

### Chaves por variável de ambiente

Se preferir não gravar a chave no config, use as variáveis de ambiente (o app lê `api_key_env`).

No Linux/macOS (bash/zsh):

```bash
export GROQ_API_KEY="..."
export GEMINI_API_KEY="..."
export OPENROUTER_API_KEY="..."
export OPENAI_API_KEY="..."
export ANTHROPIC_API_KEY="..."
export DEEPSEEK_API_KEY="..."
export MISTRAL_API_KEY="..."
export FIREWORKS_API_KEY="..."
```

No Windows (PowerShell), apenas na sessão atual:

```powershell
$env:GROQ_API_KEY = "gsk_..."
```

Ou de forma permanente (o valor só é visível para programas abertos **depois** do comando — feche e reabra o terminal):

```powershell
[Environment]::SetEnvironmentVariable("GROQ_API_KEY", "gsk_...", "User")
```

No cmd, de forma permanente (também exige reabrir o terminal):

```bat
setx GROQ_API_KEY "gsk_..."
```

A chave digitada no app (`Ctrl+K`/`F2`) tem prioridade; a variável de ambiente é usada quando não há chave salva. Você também pode usar `api_key` direto no TOML.

> Ollama roda localmente e não exige chave: inicie com `ollama serve` e selecione um modelo já baixado.

### Copiar e salvar o código que a IA gerar

Código de terminal não é selecionável como numa página: em modo de tela
alternativa o console suspende a seleção com o mouse. Por isso o decom-ia
copia o código por dentro — sempre o texto original, sem as quebras da tela:

1. Peça o código à IA normalmente. Ele aparece num bloco com cabeçalho
   `┌─ código · js`, régua `│` e rodapé `╰─ fim do código · N linhas`.
2. **Copiar**: `Ctrl+Y` copia o último código; cole em qualquer lugar com
   `Ctrl+V`. Vários códigos? `Ctrl+G` (ou `/codigo`) abre a lista de todos
   os blocos da conversa — `↑/↓` escolhe, `Enter`/`c` copia, `Esc` fecha.
3. **Salvar como arquivo editável**: `/salvar 2 pagina.html` grava o bloco
   nº 2 nesse arquivo; `/salvar` sozinho usa o último bloco com nome
   sugerido (`codigo-1.js`, extensão conforme a linguagem). No modal
   (`Ctrl+G`), a tecla `s` faz o mesmo. O status mostra o caminho completo
   do arquivo criado — abra no VS Code, no Bloco de Notas, em qualquer
   editor.
4. `/copiar [n]` copia o bloco nº n (sem número, o último) pelo comando.

> Se o terminal não repassar o clipboard (casos raros: Wayland sem XWayland,
> SSH sem suporte), o copiar cai automaticamente para a sequência OSC 52
> (suportada pelo Windows Terminal, WezTerm, kitty, alacritty, foot, tmux).
> Não funcionou? `/salvar` grava o código em arquivo sem depender de clipboard.

### Exemplo de config

```toml
system_prompt = "Você é um assistente útil, direto e preciso."
active = "Groq"

[model_overrides]
Groq = "llama-3.3-70b-versatile"

[[providers]]
name = "Groq"
flavor = "openai"
base_url = "https://api.groq.com/openai/v1"
api_key_env = "GROQ_API_KEY"
models = ["llama-3.3-70b-versatile", "llama-3.1-8b-instant"]
tier = "free"
requires_key = true
enabled = true
```

Para adicionar um provedor novo, use `F2` → `a` ou acrescente um bloco `[[providers]]`. Formatos aceitos em `flavor`: `openai`, `anthropic`, `gemini`.

## Atalhos

| Tecla | Ação |
| --- | --- |
| `Enter` | enviar mensagem |
| `Ctrl+K` | conectar/trocar a chave de API |
| `Tab` | trocar de provedor |
| `F3` | escolher modelo (ou `c` para digitar um) |
| `F2` | gerenciar provedores |
| `F1` | ajuda |
| `PgUp` / `PgDn` | rolar a conversa |
| `Esc` | cancelar resposta / fechar modal / limpar entrada |
| `Ctrl+N` | nova conversa |
| `Ctrl+E` | exportar conversa em Markdown |
| `Ctrl+Y` | copiar o último código gerado |
| `Ctrl+G` | listar os códigos da conversa (copiar/salvar) |
| `Ctrl+U` / `Ctrl+W` | limpar entrada / apagar palavra |
| `Ctrl+C` | sair |

No gerenciador (`F2`): `a` adicionar, `e` editar, `c` conectar chave, `d` remover, `espaço` habilitar/desabilitar, `Enter` ativar.

Na lista de códigos (`Ctrl+G`): `↑/↓` escolher, `Enter`/`c` copiar, `s` salvar em arquivo, `Esc` fechar.

## Comandos

```
/help                  ajuda
/new                   nova conversa
/providers             lista provedores e status das chaves
/provider <nome>       ativa um provedor (busca parcial)
/connect [provedor]    conecta ou troca a chave de API
/model <nome>          define o modelo
/models                busca os modelos disponíveis na API do provedor
/codigo                lista os códigos da conversa (copiar/salvar)
/copiar [n]            copia o código nº n para o clipboard (padrão: o último)
/salvar [n] arquivo    salva o código como arquivo editável (ex.: /salvar 2 pagina.html)
/export [arquivo]      exporta a conversa em Markdown
/quit                  sai
```

## Releases automáticas

Dois workflows cuidam do Windows, Linux e macOS (guia passo a passo:
[`COMO-GERAR-OS-ARQUIVOS.md`](COMO-GERAR-OS-ARQUIVOS.md)):

- [`.github/workflows/ci.yml`](.github/workflows/ci.yml) — em **todo push
  (qualquer branch)** e em PRs: `cargo check`, `cargo test` e `cargo build`
  rodando em **ubuntu-latest, macos-latest e windows-latest**.
- [`.github/workflows/release.yml`](.github/workflows/release.yml) — **cria
  os arquivos prontos**. Dispara em **todo push (qualquer branch)**,
  manualmente (botão *Run workflow*) e por tags `v*`; gera:

  - Linux: `.tar.gz` com binário, README, ícone PNG e `.desktop`.
  - macOS: `.zip` com binário universal (arm64 + Intel), `decom-ia.app` com `AppIcon.icns` e assinatura ad-hoc.
  - Windows: `.zip` com `decom-ia.exe` e **ícone embutido** no executável via `build.rs` (`icons/decom-ia.ico`).
  - Checksums SHA-256 de cada pacote.

  Em push/manual, os pacotes ficam nos **Artifacts** da execução (aba
  Actions → abrir a execução → seção *Artifacts*, disponíveis por 30 dias).
  Em push de tag `v*`, além disso, um **GitHub Release** é publicado com os
  3 pacotes anexados permanentemente.

Para publicar uma release oficial:

```bash
git tag v0.1.0
git push origin v0.1.0
```

Ou pelo site: **Releases → Draft a new release → Choose a tag**.

Os ícones ficam em [`icons/`](icons): `decom-ia.png` (1024), `decom-ia.ico` e `decom-ia.icns`.

## Desenvolvimento

```bash
cargo check
cargo test
cargo run
```

Testes cobrem normalização de configuração, presets, parsing dos eventos SSE dos três formatos de API, os blocos de código (parser, extensões, nomes sugeridos) e a renderização da interface (incluindo os modais de copiar/salvar) com terminal virtual `TestBackend`.

## Limitações

- Sem tool calling, imagens ou anexos — foco em conversa por texto.
- A conversa não é salva automaticamente entre execuções; use `Ctrl+E` para exportar.
- A validação ao salvar usa o endpoint `/models`; provedores customizados que não o implementam precisam de ajuste manual na chave.
- Provedores que exigem assinatura/headers extras além dos três formatos suportados precisam de adaptação no código.

Licença MIT.

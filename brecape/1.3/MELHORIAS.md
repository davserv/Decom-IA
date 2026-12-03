# Melhorias aplicadas nesta versão

## Windows — chave de API

1. **App podia sair logo na inicialização (`src/main.rs`).**
   O `EnableBracketedPaste` do crossterm 0.28 não é implementado no console
   legado do Windows (`execute_winapi` retorna erro "Bracketed paste not
   implemented in the legacy Windows API"). Com o `?` no `execute!`, qualquer
   terminal sem suporte a ANSI derrubava o app antes de desenhar a tela.
   Além disso, o crossterm **só emite `Event::Paste` no Unix** — o comando era
   inútil no Windows. Agora o modo de colagem com marcadores é ligado apenas
   no Unix e, se falhar, o app continua funcionando.

2. **`Ctrl+V`/`Shift+Insert` falhava sem motivo aparente (`src/app.rs`).**
   O clipboard do Windows é um recurso compartilhado: se outro programa o
   mantiver aberto por um instante (o próprio terminal, gerenciadores de área
   de transferência, RDP), a leitura falha. `read_clipboard()` fazia **uma
   única tentativa**. Agora tenta por até ~1,5 s antes de mostrar
   "não consegui ler o clipboard".

3. **Chave colada podia vir "suja" e ser recusada pela API (`src/app.rs`).**
   Chaves copiadas de páginas web ou de arquivos podem trazer espaços não
   separáveis, caracteres invisíveis (zero-width) e aspas nas pontas — a API
   responde 401 com uma chave visualmente correta. A nova `normalize_key()`
   remove espaços, quebras, caracteres de controle/invisíveis e aspas das
   pontas, tanto no colar (`Ctrl+V`, menu Colar) quanto ao digitar e dar Enter.
   Testes unitários cobrem os casos (`cargo test`).

## GitHub Actions

1. **`.github/workflows/release.yml` corrigido:**
   - Gatilho agora inclui a branch `main` (antes só `app`/`master`; em
     repositórios cuja branch padrão é `main`, o workflow nunca rodava por
     push).
   - `ubuntu-22.04` → `ubuntu-latest` (a imagem 22.04 entrou em deprecação em
     setembro/2026).
   - `LICENSE` → `LICENSE.txt` nos três empacotamentos (o arquivo real do
     projeto é `LICENSE.txt`; antes cada release soltava um warning e o pacote
     saía sem a licença).
   - `actions/download-artifact@v7` → `@v8` (par atual com
     `upload-artifact@v7`).
   - `softprops/action-gh-release@v2` → `@v3` (v2 roda no runtime Node 20,
     descontinuado pelo GitHub Actions).
   - Mantidos: `actions/checkout@v7`, `actions/upload-artifact@v7`,
     `Swatinem/rust-cache@v2`, `dtolnay/rust-toolchain@stable`.
   - `-Force` no `Compress-Archive` para não falhar em re-execuções.

2. **Novo `.github/workflows/ci.yml`:** em todo push/PR para `main`, `master`
   ou `app`, roda `cargo check --all-targets`, `cargo test` e `cargo build`
   em **ubuntu-latest, macos-latest e windows-latest** — antes nada testava o
   projeto nos três sistemas.

3. **`workflows/release.yml` da raiz do repositório removido:** o GitHub só lê
   workflows dentro de `.github/workflows/`; a cópia solta (com versões
   antigas das actions) não fazia nada e só confundia a manutenção.

## GitHub Actions — ajuste funcional (2ª rodada)

**Sintoma relatado:** "o Actions roda, fica verde, mas não cria os
arquivos". A execução visível era do workflow de teste antigo ("Matrix
test"), disparado só por pull request — ele nunca gera pacotes, e o
`release.yml` (que gera) não estava no repositório.

1. **Gatilhos sem armadilha de branch:** ambos os workflows agora disparam
   em **todo push, de qualquer branch** (antes: só `main`/`master`/`app` —
   se a branch padrão tivesse outro nome, o workflow nunca rodava por push).
   Continuam aceitando `workflow_dispatch` (botão *Run workflow*) e tags
   `v*` (que publicam release).
2. **Sem `--locked`:** `cargo build`/`test` não travam mais se o
   `Cargo.lock` ficar desalinhado do `Cargo.toml` (o cargo ajusta o lock
   sozinho no CI).
3. **Job "Resumo" novo:** em execuções por push/manual, um job final
   escreve na aba *Summary* da execução a tabela de onde baixar cada
   pacote (seção **Artifacts**) e como publicar uma release por tag.
4. **Avisos nos logs:** cada empacotamento emite `::notice` com o nome do
   pacote gerado.
5. **`retention-days: 30`** nos artifacts (antes: padrão de 90 dias).
6. **Versões das actions conferidas** contra as releases oficiais:
   `actions/checkout@v7`, `actions/upload-artifact@v7`,
   `actions/download-artifact@v8`, `softprops/action-gh-release@v3`,
   `dtolnay/rust-toolchain@stable`, `Swatinem/rust-cache@v2` — todas
   vigentes; nada de versão inexistente quebra o workflow na etapa de
   checkout/upload.
7. **Validação local:** os scripts de empacotamento do `release.yml` foram
   executados aqui (Linux) com os dois cenários — push em branch (versão do
   `Cargo.toml`) e tag `v0.2.3` (versão da tag) — confirmando pacote,
   checksum SHA-256, permissões e conteúdo; o template do `Info.plist` do
   macOS foi validado como plist/XML correto.
8. **Guia novo:** [`COMO-GERAR-OS-ARQUIVOS.md`](COMO-GERAR-OS-ARQUIVOS.md)
   explica os 3 jeitos de gerar/baixar os arquivos, como colocar os
   workflows pelo site (evitando o problema da pasta `.github` oculta ao
   copiar do zip no Windows), solução dos erros comuns e a regra de que o
   GitHub só lê `.github/workflows/` da raiz (a cópia dentro de
   `brecape/1.1/` é ignorada).

## Organização

- `.gitignore` criado (o conteúdo antigo estava em `gitignore.txt`, que o Git
  não lê): `/target`, `/dist`, `*.md.tmp`.
- `README.md` atualizado: como definir variáveis de ambiente no Windows
  (PowerShell e cmd, com aviso de reabrir o terminal), comportamento novo do
  colar e a seção de releases cobrindo os dois workflows.
- A pasta `brecape/1.1` (backup de uma versão anterior) foi mantida intacta;
  recomenda-se movê-la para fora do repositório para não pesar no clone e no
  cache de CI.

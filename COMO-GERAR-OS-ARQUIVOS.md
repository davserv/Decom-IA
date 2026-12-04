# Como fazer o GitHub Actions gerar os arquivos (Windows, Linux e macOS)

Este guia resolve o problema "**o Actions roda os testes mas não cria os
arquivos**". São 3 passos: (1) colocar os workflows no repositório,
(2) disparar, (3) baixar os arquivos no lugar certo.

---

## 1. Por que não estava criando arquivos

O repositório tinha apenas um workflow de **teste** (`ci.yml` com o job
"Matrix test"), que roda só em *pull request* e só executa `cargo test` —
ele nunca gera arquivos. E o workflow que **cria** os pacotes
(`release.yml`) não estava no repositório.

Regras do GitHub que explicam o comportamento:

- O GitHub só lê workflows de **`.github/workflows/` na raiz do
  repositório**. Arquivo solto fora dali ou `.github` dentro de subpasta
  (ex.: `brecape/1.1/.github/`) é **ignorado**.
- `.github` é uma **pasta oculta**: ao copiar os arquivos do zip no Windows
  Explorer, ela pode não ser copiada sem querer. Ative **Exibir → Itens
  ocultos** ou use o método pelo site (passo 2, Jeito 1) que não depende
  disso.
- Um workflow só aparece na aba **Actions** depois que o arquivo existir no
  repositório (commitado na branch).

---

## 2. Colocar os workflows no repositório

São 2 arquivos (estão na pasta `actions-corrigido/` deste pacote e também
dentro do zip em `Decom-IA-app/.github/workflows/`):

| Arquivo | O que faz |
| --- | --- |
| `ci.yml` | Testa (`cargo check` + `cargo test` + `cargo build`) em ubuntu-latest, macos-latest e windows-latest |
| `release.yml` | **Cria os arquivos**: compila em release nos 3 sistemas, monta os pacotes `.zip`/`.tar.gz` + checksum e publica release em tag |

### Jeito 1 — pelo site do GitHub (recomendado, ~5 minutos)

1. Abra `github.com/SEU-USUARIO/SEU-REPOSITORIO`.
2. Clique em **Add file → Create new file**.
3. No campo de nome, digite o caminho completo — as barras criam as pastas:
   `.github/workflows/ci.yml`
4. Cole o conteúdo inteiro de `ci.yml`.
5. Clique em **Commit changes** (commit direto na branch padrão).
6. Repita os passos 2–5 para `.github/workflows/release.yml`.

> Se você já tem um `ci.yml` no repositório: abra o arquivo na aba Code,
> clique no ícone de **lápis** (Edit), apague todo o conteúdo, cole o novo e
> faça o commit. Faça o mesmo se existir um `release.yml` antigo.

### Jeito 2 — pelo computador (Git)

1. Extraia o zip completo (`Decom-IA-app-corrigido-v2.zip`).
2. Copie a pasta `.github` inteira para a **raiz** do seu repositório
   (mesmo nível de `Cargo.toml`), substituindo o que existir.
   - No Windows Explorer, ative **Exibir → Itens ocultos** antes de copiar;
   - Ou pelo **cmd** (mais garantido):

     ```bat
     xcopy /E /I /Y "Decom-IA-app\.github" "SEU-REPO\.github"
     ```
3. No terminal, dentro da pasta do repositório:

   ```bash
   git add .github
   git commit -m "CI: testes nos 3 sistemas + release com arquivos"
   git push
   ```

---

## 3. Gerar e baixar os arquivos — três jeitos

Com os dois workflows commitados, o `release` passa a gerar sempre:

| Sistema | Arquivo gerado |
| --- | --- |
| Windows x86_64 | `decom-ia-0.1.0-windows-x86_64.zip` (exe com ícone embutido) |
| macOS Intel + Apple Silicon | `decom-ia-0.1.0-macos-universal.zip` (binário universal + `decom-ia.app` assinado) |
| Linux x86_64 | `decom-ia-0.1.0-linux-x86_64.tar.gz` (binário + ícone + `.desktop`) |

Cada pacote vem com um `.sha256` para conferir a integridade.

### A. Automático — todo push já gera

O `release.yml` novo dispara em **qualquer push, de qualquer branch** (sem
filtro de branch — era um dos motivos de "nunca rodar"). Também roda em
*pull request* fechado via merge, e o `ci.yml` roda em todo push e PR.

**Onde ficam os arquivos:** aba **Actions** → clique na execução → role até
o fim da página → seção **Artifacts** → baixe `windows-x86_64`,
`macos-universal` ou `linux-x86_64`. Ao descompactar o artifact, o pacote
`.zip`/`.tar.gz` está dentro. Os artifacts ficam disponíveis por **30 dias**.

Ao final de cada execução o workflow escreve um **resumo** (aba *Summary*)
com a tabela de downloads — é só clicar na execução e ler.

### B. Manual — botão "Run workflow"

Aba **Actions** → no menu lateral esquerdo escolha **release** → à direita
clique em **Run workflow** → Branch: `main` → **Run workflow**.
Em ~5–10 minutos os 3 pacotes aparecem nos Artifacts dessa execução.

### C. Release oficial (arquivos permanentes na aba Releases)

Os artifacts do Actions expiram em 30 dias; para ter os arquivos
permanentemente anexados a uma release, publique uma **tag** começada com
`v`:

- **Pelo site:** aba **Releases** → **Draft a new release** → **Choose a
  tag** → digite `v0.1.0` → criar nova tag → **Publish release**.
  O workflow `release` roda, compila os 3 sistemas e **anexa os pacotes à
  release automaticamente** (com notas geradas).
- **Ou pelo terminal:**

  ```bash
  git tag v0.1.0
  git push origin v0.1.0
  ```

> Dica: use no tag a mesma versão do `Cargo.toml` (`version = "0.1.0"` →
> tag `v0.1.0`). Se a tag for diferente, é só uma questão de nome do
> arquivo — nada quebra.

---

## 4. Como conferir que está funcionando

1. Aba **Actions** deve listar **dois** workflows no menu lateral esquerdo:
   `ci` e `release`.
2. Faça qualquer push (ou clique em **Run workflow**).
3. Na execução do `release`, os três jobs devem ficar verdes:
   **Linux x86_64**, **macOS universal**, **Windows x86_64**
   (+ o job **Resumo — onde baixar os arquivos**).
4. No fim da página da execução, a seção **Artifacts** tem os 3 downloads.

---

## 5. Se algo der errado

| Sintoma | Causa provável | O que fazer |
| --- | --- | --- |
| O workflow `release` não aparece na aba Actions | O arquivo não está em `.github/workflows/` na raiz do repositório (caminho errado, pasta oculta não copiada, ou commit não feito) | Refaça o passo 2 pelo site (Jeito 1), que evita o problema da pasta oculta |
| `unable to resolve action ...` no log | Versão de action inexistente (arquivo antigo/modificado) | Use exatamente os arquivos deste pacote |
| Job falha em "Compilar" | Erro de código Rust (não é problema do Actions) | Abra o log do job; a linha do erro aparece no final |
| macOS demora a começar | Fila dos runners Apple (aviso normal do GitHub) | Aguarde; geralmente é questão de minutos |
| `Compress-Archive ... -Force` erro | Arquivo aberto/re-execução | Reexecute o job (Re-run jobs) |
| Artifact vem vazio | Não deve ocorrer: os uploads usam `if-no-files-found: error` | Se aparecer, abra o log do job de empacotamento |
| Cargo.lock "desatualizado" | Lock desalinhado do Cargo.toml | Os workflows não usam `--locked` de propósito; se quiser travar versões, rode `cargo update -p <crate>` localmente e commit |

---

## 6. Notas

- A pasta `brecape/1.1/` (backup de versão anterior) contém um `.github`
  próprio — o GitHub **ignora** `.github` dentro de subpastas, então ela não
  interfere em nada. Recomenda-se movê-la para fora do repositório para não
  pesar no clone e no cache de CI.
- **Nenhuma chave de API é necessária para compilar.** As chaves ficam no
  app, na máquina de quem usa (`Ctrl+K`). Não coloque chaves nos arquivos do
  repositório; se um dia um workflow precisar de um segredo, use
  **Settings → Secrets and variables → Actions**.
- Windows: o `decom-ia.exe` do pacote já tem o ícone embutido (via
  `build.rs`) e o app lê a chave colada com `Ctrl+V`/`Shift+Insert`
  diretamente do clipboard do sistema.

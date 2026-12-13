# TechCraft — atualizador automático

Decisão do David (2026-12-12): *"Sim, coloca o atualizador automático"*,
hospedado em **GitHub Releases**.

## Estado

- ✅ Conta do David: **DavidSantos-44** (conectada e verificada).
- ✅ Repositório público criado pelo David: `github.com/DavidSantos-44/techcraft`
  (com README; ainda sem releases).
- ✅ Código do atualizador: `jogo/src/updater.rs` + testes em
  `jogo/tests/atualizador.rs`.
- ⏳ **Falta só publicar a primeira release** (manifesto + exe pelo
  script abaixo) depois desta build, **com confirmação do David**.
  Ele baixa manualmente **só essa primeira versão com atualizador**;
  daí em diante, atualização é automática dentro do jogo.
- ⚠️ Enquanto não houver release, a consulta ao manifesto falha
  graciosamente (404), o jogo registra no `jogo.log` e segue na
  versão atual — nada quebra.

## Como funciona

1. Na abertura, em thread de fundo, o jogo baixa
   `https://github.com/DavidSantos-44/techcraft/releases/latest/download/techcraft-manifest.json`
   (seguindo os redirects 302 do GitHub para o CDN, validando cada
   salto: só HTTPS; HTTP só em localhost, para teste).
2. Manifesto: `{version, label, url, sha256, size, notes}`. Se
   `version` for maior que a da build atual, o menu oferece atualizar.
   Versão igual/menor é recusada (nunca downgrade).
3. Ao aceitar: baixa o `techcraft.exe` da release para um temporário
   ao lado do exe atual (com progresso), confere **tamanho + SHA-256
   antes de qualquer troca**, renomeia o exe atual para
   `techcraft-backup.exe`, move o novo para o nome do atual e relança.
   Se falhar no meio, restaura o backup. **Só o exe troca** — mundos,
   config, `textures.zip` e sons ficam intactos.
4. Qualquer falha (rede, hash, tamanho): continua na versão atual e
   registra no `jogo.log`.

Transporte: `ureq` + `rustls` (raízes webpki embutidas, sem OpenSSL);
cross-compila para `x86_64-pc-windows-gnu` (verificado). JSON e
SHA-256 são implementações próprias em `updater.rs`, sem dep pesada.

## Configuração (opcional)

Ordem de precedência da URL do manifesto:

1. Variável de ambiente `TECHCRAFT_UPDATE_URL`;
2. Arquivo `atualizador.txt` ao lado do exe (primeira linha útil: a
   URL, ou `off`/`desligado` para desligar o atualizador);
3. Padrão embutido (URL do GitHub acima).

## Publicar uma release nova

1. Suba `CURRENT_VERSION` (inteiro crescente, nunca reusar) e
   `CURRENT_LABEL` em `jogo/src/updater.rs` e recompile o exe Windows.
2. Rode o script (gera `techcraft.exe` + `techcraft-manifest.json`
   com hash/tamanho reais e imprime/executa o `gh release create`):

   ```sh
   ./publicar-release.sh <caminho-do-exe> <version> <label> "notas da versão"
   # ex.: ./publicar-release.sh jogo/target/x86_64-pc-windows-gnu/release/jogo-voxel-david.exe 2 v-sons "Sons e tela cheia"
   ```

3. A release sobe **só dois assets**: `techcraft.exe` e
   `techcraft-manifest.json`. **Nunca** subir `textures.zip`, sons ou
   qualquer arquivo do Minecraft do David — o repo é público; esses
   arquivos continuam locais, ao lado do exe dele, e o atualizador
   não os toca.

## Rollback manual

Se uma versão nova der problema, o exe anterior fica como
`techcraft-backup.exe` na mesma pasta: é só fechar o jogo e renomear
de volta (ou abrir o backup direto).

## Quem publica o quê (atualizado 2026-12-12, autorização do David)

O David autorizou publicar no GitHub se acelerar. Limite prático das
ferramentas daqui:

- **Automatizável daqui (texto UTF-8):** README, manifesto JSON,
  scripts e notas de release — via conector GitHub.
- **Não automatizável daqui:** criar a release e subir o binário
  `techcraft.exe` (o conector não cria release nem faz upload de
  binário). Esse passo é **manual do David**: na página
  `github.com/DavidSantos-44/techcraft/releases`, "Draft a new
  release", tag `v<version>-<label>`, anexar os dois arquivos gerados
  pelo `publicar-release.sh` (`techcraft.exe` +
  `techcraft-manifest.json`) e publicar. Alternativa: rodar o
  `gh release create ...` que o script imprime, numa máquina com o
  `gh` logado na conta dele.
- **Nunca subir:** texturas, sons ou dados da Mojang, nem o
  código-fonte sem necessidade — o repo é só para releases do
  TechCraft (exe + manifesto).

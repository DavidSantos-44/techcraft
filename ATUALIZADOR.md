# TechCraft — atualizador automático

Decisão do David (2026-12-12): *"Sim, coloca o atualizador automático"*,
hospedado em **GitHub Releases**.

## Estado

- ✅ Conta do David: **DavidSantos-44**; repositório público
  `github.com/DavidSantos-44/techcraft`.
- ✅ **Atualizador provado ao vivo (2026-12-12 23:21)**: David
  publicou a release v7 manualmente (último upload manual), o jogo
  v6 detectou, baixou, trocou o exe com backup e reabriu na
  v-visual. Bug achado no caminho: o botão ATUALIZAR não aparecia na
  tela inicial porque o poll só rodava jogando — corrigido na v8
  (poll todo frame em qualquer tela, botão dourado pulsante no topo
  da pilha, pílula de dica abaixo dos botões, teste de regressão).
- ✅ **Release automática via GitHub Actions a partir da v8**: o
  código-fonte mora no repo (`jogo/`, só arquivos nossos — nenhum
  arquivo do Minecraft), push de tag `vN` compila o exe Windows no
  runner, gera o manifesto com hash/tamanho reais e cria a release.
  David não sobe mais nada manualmente.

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

## Publicar uma release nova (automático, desde a v8)

1. Subir `CURRENT_VERSION` (inteiro crescente, nunca reusar) e
   `CURRENT_LABEL` em `jogo/src/updater.rs` — **fonte única** da
   versão: rodapé do jogo e manifesto leem daí.
2. Push do código + tag `v<CURRENT_VERSION>` (ex.: `v8`) para
   `DavidSantos-44/techcraft`.
3. O workflow `.github/workflows/release.yml` roda no
   `windows-latest`: confere tag × versão do código (divergiu =
   para), recusa release duplicada da mesma versão, roda os testes
   do núcleo, compila `cargo build --release --features render,audio`
   (MSVC), monta `techcraft.exe` + `techcraft-manifest.json`
   (SHA-256/tamanho reais) e cria a release com só esses dois
   assets. O jogo do David detecta e se atualiza sozinho.
4. **Nunca** subir `textures.zip`, sons ou qualquer arquivo do
   Minecraft do David — o repo é público; esses arquivos continuam
   locais, ao lado do exe dele, e o atualizador não os toca. O
   `.gitignore` e o `preparar-publicacao-github.sh` barram isso.

Plano B se o Actions falhar: `publicar-release.sh` continua gerando
`techcraft.exe` + manifesto localmente para upload manual daquela
versão (o erro do workflow fica visível na aba Actions do repo).

## Rollback manual

Se uma versão nova der problema, o exe anterior fica como
`techcraft-backup.exe` na mesma pasta: é só fechar o jogo e renomear
de volta (ou abrir o backup direto).

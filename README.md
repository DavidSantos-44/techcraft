# TechCraft

Jogo voxel offline, singleplayer, em Rust, feito para o PC do David
(Ryzen 5 5600H, GTX 1650 4 GB, monitor 180 Hz). Mecânicas no estilo
Minecraft + sistemas tech unificados (energia, máquinas, tubulação
única, armazenamento digital) e geografia fiel à realidade (rios com
nascente, afluentes, meandros, cachoeiras, lagos e foz no mar,
cordilheiras, clima por latitude/altitude), com desempenho em
primeiro lugar.

## Para que serve este repositório

Aqui mora o **código-fonte** (`jogo/`) e é daqui que saem as
**releases do atualizador automático** — sem upload manual: um push
de tag `vN` dispara o workflow `.github/workflows/release.yml`, que
compila o executável Windows no GitHub Actions, gera
`techcraft-manifest.json` com SHA-256/tamanho reais e cria a release
com `techcraft.exe` + manifesto. O jogo consulta o manifesto da
release mais recente, compara a versão, baixa o executável novo,
confere tamanho e SHA-256 antes de trocar qualquer coisa, guarda
backup da versão anterior e relança sozinho. Mundos, configurações e
arquivos locais não são tocados.

**Nenhum arquivo do Minecraft é publicado neste repositório.**
Texturas, sons e dados que o jogo lê em runtime vêm da cópia local do
próprio jogador, colocada ao lado do executável; sem esses arquivos,
o jogo usa texturas, sons e dados próprios e funciona igual.

## Publicar uma versão nova (automático)

1. Subir `CURRENT_VERSION` (inteiro crescente, nunca reusar) e
   `CURRENT_LABEL` em `jogo/src/updater.rs` — fonte única da versão;
   o rodapé do jogo e o manifesto leem daí.
2. Push do código e da tag `v<CURRENT_VERSION>` (ex.: `v8`).
3. O Actions compila, testa o núcleo, monta exe + manifesto e cria a
   release. Tag que não bate com a versão do código, ou versão que já
   tem release, é recusada — sem release duplicada nem manifesto
   divergente do exe.

Detalhes, configuração (`atualizador.txt`, variável de ambiente) e
rollback manual: ver `ATUALIZADOR.md`.

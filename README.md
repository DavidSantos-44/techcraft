# TechCraft

Jogo voxel offline, singleplayer, em Rust, feito para o PC do David
(Ryzen 5 5600H, GTX 1650 4 GB, monitor 180 Hz). Mecânicas no estilo
Minecraft + sistemas tech unificados (energia, máquinas, tubulação
única, armazenamento digital), com desempenho em primeiro lugar.

## Para que serve este repositório

Este repositório público existe **só para as releases do atualizador
automático**: cada release traz dois arquivos, `techcraft.exe` e
`techcraft-manifest.json`. O jogo consulta o manifesto da release mais
recente, compara a versão, baixa o executável novo, confere tamanho e
SHA-256 antes de trocar qualquer coisa, guarda backup da versão
anterior e relança sozinho. Mundos, configurações e arquivos locais
não são tocados.

O código-fonte não mora aqui, e **nenhum arquivo do Minecraft é
publicado neste repositório**. Texturas, sons e dados que o jogo lê
em runtime vêm da cópia local do próprio jogador, colocada ao lado do
executável; sem esses arquivos, o jogo usa texturas, sons e dados
próprios e funciona igual.

## Estado

- Versão mais recente preparada: **v-modelos-bloco** (versão do
  atualizador: 5).
- A primeira release ainda precisa ser publicada com o binário
  (upload manual pela página de releases ou com o `gh` logado — ver
  `ATUALIZADOR.md`). Até lá, o jogo registra a falha de consulta no
  `jogo.log` e segue na versão atual, sem quebrar nada.
- `techcraft-manifest.example.json` mostra o formato do manifesto
  (com os valores reais da v-modelos-bloco); o manifesto que o jogo
  lê é o asset `techcraft-manifest.json` da release, não este arquivo.

## Publicar uma versão nova

1. Subir `CURRENT_VERSION` (inteiro crescente, nunca reusar) e o
   rótulo da build no código e recompilar o executável Windows.
2. Rodar `./publicar-release.sh <exe> <version> <label> "notas"` —
   gera `techcraft.exe` + `techcraft-manifest.json` com hash e
   tamanho reais e imprime o comando de publicação.
3. Criar a release com **só esses dois assets**. Nunca subir
   texturas, sons ou qualquer arquivo do Minecraft.

Detalhes, configuração (`atualizador.txt`, variável de ambiente) e
rollback manual: ver `ATUALIZADOR.md`.

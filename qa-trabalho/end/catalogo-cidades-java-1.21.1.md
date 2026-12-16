# Moldes locais das cidades do End

O cliente Java 1.21.1 com SHA1 `30c73b1c5da787909b2f73340419fdf13b9def88` contém 20 moldes gzip NBT em `data/minecraft/structure/end_city/`. Utilize `cargo run --example dot_audita_modelos_end -- caminho/da/instalacao/1.21.1.jar` para conferir em uma instalação local. Os moldes não estão no repositório, nem são distribuídos pelo jogo.

Auditoria: 20 peças, 21.441 células e 16 nomes de blocos. O navio tem tamanho 13×24×29 e 9.048 células, contando a máscara de ar. Os pontos de shulker, baú e élitros são marcadores de estrutura (`Sentry`, `Chest`, `Elytra`), não entidades prontas nos moldes 1.21.1. O código preserva estados, posições e marcadores para o gerador e testa limite, CRC e truncamento.

Este passo só importa peças. Ainda faltam encaixe procedural e rotação dos estados, bloco/forma equivalentes, spawn e persistência dos marcadores, e progressão de élitros no navio. Não altere baús antigos até existir uma fonte jogável.

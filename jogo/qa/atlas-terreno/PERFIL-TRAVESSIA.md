# CPU de streaming durante uma travessia

Na raiz do repositório:

    cargo run --locked --release --manifest-path jogo/Cargo.toml --example dot_perfil_travessia -- 20261217 6

O ensaio parte do spawn seco da seed, aquece o raio, cruza onze pontos em
chunks e volta ao início. O perfil usa o planejador, a geração, a
inserção iluminada e os snapshots do jogo. Cronometra por unidade:
planejamento, geração, inserção com relight, snapshot, malha e conectividade. O resumo inclui pedidos, descarregamentos e uma
impressão do terreno/luz residente no final para comparar o mesmo trabalho.

A chegada dos pedidos tem atraso lógico fixo. A geração e o mesher são
executados inline só para medir cada etapa separadamente. O perfil não
inclui callbacks do App, threads concorrentes, GPU, texturas externas ou
gravação. Não some percentis nem converta tempos em FPS. A sonda A/B do
Acer é a que mede os quadros de verdade.

## Iluminação de borda: comparação em Linux

Duas sementes, raio 6, três travessias por versão, alternando a ordem
A/B. Cada travessia mediu 117 inserções com luz. Tempos em milissegundos,
mediana dos percentis das três repetições:

| Seed | P50 anterior | P50 bordas | P95 anterior | P95 bordas |
| --- | ---: | ---: | ---: | ---: |
| 20261217 | 1,072 | 0,880 | 1,350 | 1,196 |
| 10972397103727567392 | 1,152 | 0,939 | 1,539 | 1,177 |

As duas versões preservaram contagens e a impressão final do terreno e
dos dois canais de luz: 1118303101425971031 e 11459782116925383638,
respectivamente. O rascunho síncrono guarda apenas as interfaces que
outro chunk do lote vai ler; não muda os dois passes. Num lote em cruz
com cinco chunks, o conteúdo temporário de luz cai de 640 KiB para 64
KiB, sem contar alocações do mapa. O relight orçado de fluido continua
lendo os rascunhos completos. Reusar a saída da primeira passagem mostrou
ganho no P50, mas elevou o P95 de uma seed na sonda e ficou de fora.

Para auditar uma alteração no mesher, acrescente `--malha-exata` depois
do raio. O resumo extra inclui posição, normal, cor/AO, UV, material,
luz e índices de cada malha opaca/translúcida da travessia; roda fora do
cronômetro da etapa. Não compare desempenho nesse modo: percorre os
buffers e pode alterar a pressão de cache nas etapas seguintes.

A primeira experiência (reusar os quatro vizinhos de AO entre cantos)
preservou os resumos nas duas rotas, mas piorou o P50 em ambas. O
mesher ficou inalterado. Use o modo só para testar novos candidatos,
com as mesmas seeds e a mesma configuração de modelos.

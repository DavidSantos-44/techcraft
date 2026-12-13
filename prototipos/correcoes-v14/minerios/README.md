# Exposição de minérios no subsolo da v12 (#7)

Linha de base para comparar a correção, sem alterar o jogo. Executada com o gerador real da v12 (4bd59bd, mesmo código de jogo de 4d51b90), Linux/Rust 1.100.1, release sem render.

- 16 seeds (0–15), 256 chunks centrais em X/Z −32..31, 576 chunks gerados contando o halo, 6.088.997 blocos hospedeiros examinados. Só Y ao menos 8 blocos abaixo da superfície da coluna; bordas usam chunks reais. A seleção inclui rocha, ardósia e minérios, e exclui terra, cascalho e outros materiais. As seis faces são contadas; teto e chão também entram. "Ao ar" exclui água e lava; contato com água foi contado separadamente.
- O CSV apresenta bandas no **Y exibido** (interno menos 64). Denominador de abundância = blocos hospedeiros; denominador de visibilidade = as 128.340 faces de hospedeiros ao ar. Pico por chunk só entre chunks com pelo menos 500 dessas faces.

| Mineral | Blocos | Blocos com face ao ar | Faces ao ar | % do hospedeiro em volume | % das faces ao ar | Pico de faces ao ar por chunk |
|---|---:|---:|---:|---:|---:|---:|
| Carvão | 94.124 | 2.127 | 3.108 | 1,55% | 2,42% | 5,92% (seed 15, chunk 1, −1) |
| Cobre | 67.400 | 1.649 | 2.355 | 1,11% | 1,83% | 4,15% (seed 3, chunk −1, −1) |
| Lápis | 40.548 | 389 | 547 | 0,67% | 0,43% | 2,80% (seed 0, chunk 0, −2) |

Não houve ocorrência fora das faixas atualmente codificadas nessa amostra. Isso não valida as faixas como design nem identifica a caverna das capturas. A faixa Y exibido 32–63 concentrou 4.442 das 6.010 faces de minério ao ar. Abaixo de Y exibido 32 há zero faces ao ar na amostra, mas 463.380 faces de hospedeiro junto à água; não equivale a falta de cavernas ou minério. Limites: uma região X/Z por seed, sem cavernas selecionadas por bioma, sem visualização, sem confirmar a seed/coord do relato. Os picos são médias de chunk e não tetos por câmara.

Para a revisão: medir **fração de faces ao ar e hotspots**, não apenas volume bruto. Separar redução de minério exposto de mudanças no lençol; mexer nos dois juntos impede atribuir melhora. Nenhum teto nem alteração de distribuição é aprovado por esta sonda.

## Reproduzir

Em um checkout de teste, a partir da raiz:

```sh
cp prototipos/correcoes-v14/minerios/sonda_minerios_v12.rs jogo/src/bin/
(cd jogo && cargo +stable run --locked --release --bin sonda_minerios_v12) > medida.csv
```

Tempo total da sonda após compilação: 2,521 s na VM, incluindo geração do halo e contagem. Material de auditoria, não executado no jogo: nenhuma alocação ou custo por frame na build. GTX 1650 e 180 FPS não medidos.

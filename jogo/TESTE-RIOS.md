# Rios gerados: continuidade e corrente

Para conferir numa prévia isolada, abra um mundo **Criativo novo**, seed
`10972397103727567392`. Coordenadas de teste obtidas por geração, não
extraídas das fotos:

1. **X 379, Z −231:** siga o trecho alto da cachoeira até o patamar.
   O eixo deve permanecer molhado inclusive na divisa de chunks.
2. **X −3592, Z −753:** observe o rio frio. A superfície deve mover-se no
   sentido do trecho e as faces marcadas da queda devem animar para baixo.
3. **X −250, Z −380:** confira o gelo e a visão submersa já aprovados.
   Em terreno seco, água de balde deve continuar com a mesma mecânica.

Teste automatizado na raiz de `jogo`:

```sh
cargo test --locked --release --lib --test dot_rio_continuidade \
  --test dot_rio_proveniencia --test dot_agua_gelo_juntos --test agua_vanilla \
  --test geografia_v8 --test dot_gelo_continuo --test migracao_v16 --test visual_ceu
cargo test --locked --release --lib custo -- --ignored --nocapture
cargo run --locked --release --example dot_custo_rio
```

Na sonda física Linux, quatro seeds e 22 janelas sobrepostas: 196 de
1.008 colunas do eixo secas viraram zero, e 45 pares desconectados viraram
zero. O A/B de 14 chunks verificou 891.648 voxels protegidos sem trocar
mar, lago, gelo ou subsolo. P95 de custo extra de geração pareada:
0,18 ms/chunk com cache aquecido, 0,77 ms com cache frio. São medições
na VM, não por frame nem na GTX 1650.

Cada chunk com direção usa até 512 B para as colunas (mais um ponteiro
por chunk e snapshot). Os bits do tile carregam a direção sem aumentar
o vértice. Água parada/balde não herdam marca de rio no mesmo voxel
após remoção. Saves v16/v17 preservam marcas novas numa seção opcional;
trechos já gravados sem marca não são reclassificados. A geração não
reescreve terrenos guardados. Não inclui medição em janela ou promessa
de paridade em todos os trechos.

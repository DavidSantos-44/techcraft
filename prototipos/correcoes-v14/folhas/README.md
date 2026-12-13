# Folhas apenas sob copa carregada

Proposta isolada para #7. Base: 4bd59bdbf13803129bc2afaad86b7186e196c841. Não altera a build por si só.

Na v12, a origem era Y da câmera + 3–10 e X/Z aleatórios. O patch elimina o nascimento implícito: uma âncora representa um bloco de folhas com ar imediatamente abaixo, por coordenadas inteiras. Clima dosa; a copa determina a origem. Sem âncora há zero folhas. O teto é min(dose, 160, 4 × quantidade de âncoras). Os outros cinco tipos mantêm a API e a lógica. O limite esférico de 26 blocos cessa emissão de fontes distantes da câmera; a posição de uma fonte visível não usa Y da câmera.

## Reproduzir sem aplicar no jogo

A partir da raiz deste PR, com Rust instalado:

```sh
d=$(mktemp -d)
git show 4bd59bd:jogo/src/ambience.rs > "$d/ambience.rs"
patch "$d/ambience.rs" < prototipos/correcoes-v14/folhas/copa.patch
cp prototipos/correcoes-v14/folhas/bench.rs "$d/"
rustc --edition=2021 -O --test "$d/ambience.rs" -o "$d/testes"
"$d/testes" --nocapture
rustc --edition=2021 -O "$d/bench.rs" -o "$d/bench"
"$d/bench"
```

16/16 testes passaram. Em 64 amostras houve 507 folhas com duas copas sintéticas, zero sem âncoras e zero com câmera 52 blocos acima da copa. Posições iguais entre duas alturas próximas da mesma copa.

VM Linux, Rust 1.85.1, 100 lotes após 10 de aquecimento, cada lote de 1.000 consultas: P50 0,01752 e P99 0,03368 ms/consulta (percentis de médias de lotes), com até 160 candidatas e 40 âncoras. Memória: 480 B para as 40 âncoras, mais 25.600 B do buffer de saída completo, já reutilizado na medição. Sem GPU, render, coleta de âncoras, execução Windows ou teste de 180 FPS.

## Contrato para integração (proposta)

Passe uma lista única e determinística de âncoras locais para `particulas_com_copas` (mundo real, só chunks carregados; rejeitar voxel sem ar imediatamente abaixo). A lista deve ser recalculada ao mudar residência/revisão de chunk, sem varredura de voxels na thread de render. A API antiga deliberadamente não emite folhas; enquanto o render não chamar a nova API, não haverá folhas ambientes. Evitar aplicar a correção parcialmente. Reutilizar o buffer de saída; em v12 há um Vec novo a cada coleta de drawables. Mudanças de lista podem reposicionar partículas em curso e a deriva é visual, sem colisão com galhos; validar na prévia. Não há índice de âncoras, captura visual nem alteração de terreno, rio ou minério neste PR.

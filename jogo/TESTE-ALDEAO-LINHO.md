# Aldeão Linho

A partir de `jogo`, gere o mundo em um diretório novo. O exemplo recusa sobrescrever uma pasta existente.

```sh
cargo run --locked --example astra_linho -- /tmp/linho
export ASTRA_STAGE=/tmp/linho
cargo test --locked --lib --features render,visual-enderman-astra linho -- --include-ignored --nocapture --test-threads=1
ASTRA_PORTRAIT=1 ASTRA_RGBA=/tmp/linho.rgba cargo test --locked --lib --features render,visual-enderman-astra linho_offscreen -- --ignored --nocapture
```

Os dois testes gráficos usam o adaptador padrão do wgpu. O segundo comando de teste salva uma imagem RGBA8 sRGB de 2112 × 1792. A instrumentação usa o pipeline original da entidade como referência, sem o atlas experimental de entidades. A opção de retrato fixa luz e olhar para comparar as roupas.

## Galeria

Coloque o diretório `mundos` gerado ao lado do executável em uma instalação de teste. Abra **Jogar → Astra Linho → Abrir**. A galeria é ativada pela combinação do identificador `astra-linho` com a seed 430077. Apenas o palco e o jogador criativo ficam no save. Os manequins não participam da simulação.

- Os IDs de região 0 a 6 seguem pelas fileiras de cinco em cinco blocos, a partir de Z = 8 em direção a Z negativo. A ordem é planície, deserto, savana, taiga, neve, pântano e selva.
- Os IDs de traje 0 a 9 seguem da esquerda para a direita. A ordem é fazendeiro, bibliotecário, ferreiro, clérigo, açougueiro, pescador, cartógrafo, desempregado, sem profissão e nitwit. A última coluna mostra o bebê com o traje 8.
- Cada ciclo de 24 segundos mostra repouso, trabalho, troca, recusa, pânico, sono e caminhada. Aproxime-se a menos de 14 blocos para ver todos os gestos. Confira o encaixe das mangas e do nariz de perfil, o movimento do livro e do martelo e a prioridade dos chapéus. Recue além de 18 e 38 blocos e retorne abaixo de 32 e 14 para conferir a histerese.
- Em uma vila comum, negocie com um adulto, clique na saída sem pagamento, conclua uma troca válida, salve e reabra. Confira as ofertas e o estoque. Os quatro ofícios comerciais da simulação usam os trajes 0 a 3. A ausência de ofício usa 8.

## Medição

O ensaio carrega a mesma seed e desenha uma vila simplificada com piso, três volumes de construção e 24 aldeões em seis colunas e quatro fileiras. Move a câmera e verifica a quantidade de instâncias no nível esperado. Cada série alterna o desenho anterior e o novo quatro vezes, com 16 quadros por amostra. Descarte o primeiro par de aquecimento e obtenha a mediana das três médias de tempo restantes para cada versão. O FPS equivalente é 1000 dividido pela mediana em ms.

Inclui montagem dos vértices ou instâncias, transferência, desenho e espera pela GPU em alvo 512 × 512. Não inclui apresentação da janela, IA, HUD nem streaming de chunks. Para validar 180 FPS, meça também o jogo completo na GTX 1650 com a resolução e as opções gráficas do jogador. O orçamento é 5,56 ms por quadro.

## Estabilidade das superfícies

Com `ASTRA_STAGE` definido como acima, compare a mesma pose desenhada nas duas ordens de peças. A inversão existe apenas no binário de testes. Execute em um único adaptador e mantenha a câmera fixa dentro de cada par.

```sh
export ASTRA_PORTRAIT=1
for yaw in 0 0.12 0.14; do
    export ASTRA_YAW="$yaw"
    unset ASTRA_REVERSE
    ASTRA_RGBA=/tmp/frente.rgba cargo test --locked --lib --features render,visual-enderman-astra linho_offscreen -- --ignored || exit 1
    ASTRA_REVERSE=1 ASTRA_RGBA=/tmp/inversa.rgba cargo test --locked --lib --features render,visual-enderman-astra linho_offscreen -- --ignored || exit 1
    cmp /tmp/frente.rgba /tmp/inversa.rgba || exit 1
done
unset ASTRA_PORTRAIT ASTRA_YAW
```

O teste detecta empates de profundidade que mudam a cor final conforme a ordem de desenho. Para conferir a trama do tecido em movimento, ande de lado diante das mangas e do avental, depois se afaste devagar.

No Vulkan llvmpipe, a galeria de 77 figuras tinha 104.350, 64.340 e 68.924 pixels divergentes nos três pares, respectivamente. Com a prioridade de profundidade e a filtragem da trama, cada par ficou idêntico byte a byte.

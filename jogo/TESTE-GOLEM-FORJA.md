# Forja · Golem de ferro

![Repouso, dano, papoula e arremesso](docs/forja-poses.jpg)

## Prévia Windows x64

Extraia o ZIP completo para uma pasta nova, execute `INICIAR.cmd` e escolha Jogar. Os dois mundos são de sobrevivência. Para voltar ao estado inicial, extraia outra cópia.

1. Em **Astra Forja**, aproxime-se do golem com o lingote selecionado. Ele começa com 25 de vida. Observe a ferrugem e as rachaduras nos braços, tronco, pernas e rosto.
2. Use o botão direito três vezes a menos de quatro blocos, sem obstáculos. Cada reparo consome um lingote, recupera 25 de vida e reduz um estágio. Um quarto clique com vida cheia não deve consumir ferro.
3. Aguarde em segurança. Fora de combate, o golem pode erguer uma papoula durante uma janela de cinco segundos por ciclo de 29 segundos quando estiver quase parado. O dano interrompe a oferta.
4. Em **Forja Dez**, confira o grupo a 11, 36 e 70 blocos. Os mundos permitem movimento normal. Para as medições reproduzíveis use o teste abaixo.
5. Observe a defesa contra um hostil durante a noite. O golem prepara o arremesso e lança para cima o alvo que sofreu dano. Confira se a papoula é recolhida e os olhos ficam mais intensos.

## Reprodução no diretório jogo

O teste gráfico usa Vulkan e uma pasta descartável gerada pelo exemplo. O PNG aprovado está incluído no binário. A opção visual-golem-astra é habilitada por main-consolidada.

```sh
export ASTRA_STAGE="$(mktemp -d)/forja"
cargo run --locked --profile test --example astra_forja -- "$ASTRA_STAGE"
cargo test --locked --features visual-golem-astra --lib -- 'render::forja::' 'golem_' --include-ignored --nocapture --test-threads=1
cargo test --locked --lib --features main-consolidada -- 'render::forja::' golem 'render::umbra::tests' --test-threads=1
```

Para os retratos, defina também `ASTRA_PORTRAIT=1` e `ASTRA_RGBA=/tmp/forja-front.rgba` no teste forja_offscreen. Troque front por crack, offer ou attack. A saída é RGBA de 1152 × 1152.

## Comparação

O teste abre Forja Dez, seed 430111, área gerada com raio de um chunk. Congela a posição de um golem ou duas fileiras de cinco a 75 de vida. A câmera fica a 11, 36 ou 70 blocos horizontais do centro da primeira fileira. Desenha a mesma plataforma em 768 × 480. Para cada condição, alterna o desenho antigo e o novo em quatro pares de 16 quadros. Descarte o primeiro par e compare a mediana das três médias restantes.

O tempo inclui animação, montagem e envio dos dados, desenho e espera pela fila. Exclui geração inicial das malhas, simulação, apresentação na tela, HUD e carregamento contínuo do terreno. A taxa equivalente é 1000 dividido pelo tempo em milissegundos. A verificação na GTX 1650 deve usar a mesma resolução, preset, distância de renderização e câmera para ambas as versões.

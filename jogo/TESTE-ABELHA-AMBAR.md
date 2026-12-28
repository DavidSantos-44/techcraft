## Âmbar • Abelha

Base de main `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`, branch `astra/abelha-visual`. Draft para revisão do David, sem merge.

![Frente, três quartos, perfil, voo, pólen, brava, brava no escuro e repouso](docs/ambar.jpg)

### Integração e escopo

- `ambar` → Abelha. O registro `visual-abelha-astra` entra em `main-consolidada`. As combinações de `nectar` e `Phase::Angry` correspondem a Abelha, Abelha com pólen, Abelha brava e Abelha brava com pólen. Escala juvenil de 0,5. `Stung` oculta o ferrão e `Inside` oculta a abelha.
- Atlas RGBA original incorporado. As constantes de pose vêm do JSON. O pacote traz poses e contagens, sem a lista de voxels. Os volumes foram reconstruídos pelos renders. Os números diferem dos 13.938 / 15.972 / 18.108 triângulos de referência, inclusive pelo uso de uma superfície única por asa.
- A posição da colônia controla o voo. A velocidade estimada entre quadros inclina o corpo, a mudança de rumo controla a rolagem e o atraso da cabeça. A batida chega a ±35° e cerca de 13,7 Hz. O borrão acompanha o extremo oposto e some longe e no pouso. A variante brava tem olhos emissivos, sobrancelhas, listras salpicadas e giro do ferrão para a aproximação do jogador.
- O pouso usa `Pollinate` e a proximidade da colmeia em `Return`. É uma aproximação visual, sem cálculo de contato dos pés. Pólen e ferroada usam o estado real. Grãos e partículas amarelas reutilizam o sistema existente. Golpes do jogador disparam o flash e a queda em caso de morte. Após ferroar, a queda usa os últimos ticks do temporizador existente.
- Renderização local das asas depois dos opacos e do céu. Ordenação por distância do centro de cada asa, dupla face, teste de profundidade ativo e escrita desligada. Alpha do atlas próximo de 0,5, fantasma 0,22. A ordenação é entre asas, sem intercalar os polígonos de água e vidro. O emissivo não ilumina o mundo.
- Malhas pré-calculadas por grade, variantes no shader e camadas opcionais. Buffers reservados, até 128 abelhas por nível antes do desenho anterior. As asas reutilizam as malhas por instância com chamadas ordenadas. Sem alterações de IA, save, inventário ou CI.

### Triângulos por abelha adulta

| Distância | Grade | Base | Voo com borrão | Pólen sem borrão | Pólen e borrão |
|---|---|---:|---:|---:|---:|
| <16 | 1/32 | 12.814 | 13.838 | 14.630 | 15.654 |
| 16–32 | 1/16 | 1.504 | 1.756 | 1.836 | 2.088 |
| >32 | 1/8 | 554 | 554 | 700 | 700 |

### Desempenho

Vulkan offscreen via CPU llvmpipe, Mesa 25.0.7, perfil test, 768 × 480, terreno de seed 20261212 e câmera a 14 blocos do centro. Variantes alternadas. O teste exige quatro superfícies translúcidas por indivíduo, incluindo o borrão. Cada grupo tem dez quadros de aquecimento e vinte medidos com sincronização. Inclui animação, envio e desenho. Exclui IA, partículas, interface e apresentação. A GTX 1650 não estava disponível.

| Rodada | Abelhas | FPS | Média em ms | Pior em ms |
|---|---:|---:|---:|---:|
| 1 | 1 | 525,18 | 1,904 | 4,281 |
| 1 | 10 | 42,50 | 23,528 | 222,832 |
| 1 | 50 | 22,64 | 44,164 | 69,702 |
| 2 | 1 | 489,05 | 2,045 | 3,077 |
| 2 | 10 | 77,06 | 12,978 | 17,879 |
| 2 | 50 | 21,32 | 46,915 | 84,059 |

A segunda rodada repetiu a configuração devido ao pico de 222,832 ms na primeira. A causa do pico não foi isolada. Com 10 e 50 abelhas as duas rodadas ficaram abaixo de 180 FPS.

### Testes e revisão

- Biblioteca com `visual-abelha-astra`, quatro threads, sem filtro — 1.082 aprovados, 0 falhas, 50 ignorados.
- Filtros `ambar bee:: abelha` — 11 aprovados nas duas configurações, 0 falhas. Dois ignorados na visual e um na consolidada. Casos repetidos. Incluem variantes, pouso, ferrão, morte, LOD, coleta e persistência.
- `ambar_offscreen` e `geral_abelhas_coleta_e_cria_mesmo_save` passaram separadamente. O segundo usou o cenário criado com `cargo run --locked --example dot_qa_abelhas_geral -- /tmp/ambar-world`. Confirmou favo, mel, alimentação de duas adultas, filhote e reabertura.
- As capturas usam o pipeline novo. A revisão em jogo deve verificar a transparência contra céu e vidro, o pouso na flor, o retorno com néctar e a reação a um golpe. A aprovação estética fica com David.

## Brejo • frente visual do sapo

Base `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551` de main. Branch `astra/sapo-visual`. Draft para revisão, sem merge.

![Frente, três quartos, frio, quente, salto, remada, língua e girino](docs/brejo.jpg)

### Como revisar

Em `jogo`, iniciar com `TECHCRAFT_BREJO=1 cargo run --locked --features main-consolidada`. No PowerShell, definir `$env:TECHCRAFT_BREJO="1"` antes do comando Cargo. Abrir um mundo em área plana, olhar na direção de Z negativo e procurar a fileira a cinco blocos da posição inicial. A cena fica fixa. Para desativar, remover a variável e reiniciar.

A base não registra sapos nem girinos. A cena é opcional e mostra cinco atores visuais. Não há spawn natural, IA, captura de presa real ou persistência. O teste de língua usa um alvo simulado alinhado com a boca e verifica o caminho no mundo. A remada e o girino também são exibidos em terreno seco para revisão. Sobre água, o modelo é posicionado a partir da superfície e usa o sistema de partículas para gotas.

### Modelo e movimento

- IDs de paleta do módulo `brejo` — 0 → Sapo temperado, 1 → Sapo frio, 2 → Sapo quente, 3 → Girino.
- Atlas original incorporado. Pivôs e rotações das quatro poses adultas convertidos do JSON em constantes. O arquivo indica altura 0,85 e não contém posições de voxels. A escultura é uma reconstrução procedural pelos renders. O alvo de 19.212 triângulos na base não foi reproduzido exatamente.
- Corpo, cabeça, olhos, membros e língua articulados. Cauda do girino separada para ondulação. A presa de demonstração tem malha própria. Gotas ficam fora da malha.
- Salto vertical em ciclo, compressão, remada alternada, pulso de garganta, olhar lateral em direção à câmera e piscar por compressão dos olhos. A língua estica e traz o alvo visual à boca. Não há deslocamento autônomo nem perseguição.
- Malhas geradas uma vez por nível. O shader aplica a variante à mesma geometria. Instâncias agrupadas por parte e nível com limite de 64 por lote, buffers reutilizados. Longe, olhos e extremidades simplificados e língua voxelizada sem detalhe fino.

| Distância | Grade | Temperado | Frio | Quente | Língua adicional | Girino |
|---|---|---:|---:|---:|---:|---:|
| <16 | 1/32 | 16.188 | 16.188 | 16.188 | 144 | 820 |
| 16–32 | 1/16 | 2.046 | 2.046 | 2.046 | 36 | 232 |
| >32 | 1/8 | 648 | 648 | 648 | 20 | 72 |

### Desempenho

Ensaio offscreen Vulkan em CPU llvmpipe Mesa 25.0.7, 768 × 480, perfil test, terreno de seed 20261212, câmera a 14 blocos do centro. Um temperado saltando no primeiro caso. Os grupos alternam as três paletas, salto, remada e repouso. Dez quadros de aquecimento e vinte medidos com sincronização por quadro.

| Sapos | FPS | Média em ms | Pior em ms |
|---:|---:|---:|---:|
| 1 | 548,86 | 1,822 | 2,550 |
| 10 | 99,61 | 10,039 | 12,629 |
| 50 | 23,63 | 42,321 | 60,171 |

Os grupos de 10 e 50 ficaram abaixo de 180 FPS neste ambiente. A GTX 1650 não estava disponível. O ensaio inclui poses, upload e desenho, excluindo simulação do mundo, água, partículas, UI e apresentação da janela.

### Testes

- Biblioteca com `visual-sapo-astra`, executável de testes com quatro threads, sem filtro — 1.081 aprovados, 0 falhas, 50 ignorados.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- brejo` — 2 aprovados, 0 falhas. São os mesmos testes de movimento e LOD da suíte anterior, cobrindo 300 amostras, valores finitos, visibilidade, limiares e contagens.
- `cargo test --locked --features visual-sapo-astra --lib -- brejo_offscreen --ignored --nocapture` — 1 aprovado separadamente. Oito capturas adicionais aprovadas no teste visual de presença de pixels. A revisão estética fica com David.

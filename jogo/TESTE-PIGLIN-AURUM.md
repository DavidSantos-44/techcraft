# Aurum · Família do Piglin

Base da main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A opção `visual-piglin-astra` entra em `main-consolidada`. A alteração usa os três tipos existentes e mantém IA, dano, colisão, drops, spawn e save.

![Comum, bruto, troca de ouro, armadura, besta, bebê, zumbificado, ataque e três quartos](docs/aurum.jpg)

## Identificadores e modelo

| Identificador existente | Nome de exibição |
|---|---|
| MobKind::Piglin | piglin |
| MobKind::PiglinBrute | piglin bruto |
| MobKind::PigZombie | porco-zumbi |

O módulo `aurum` segue a ordem das 21 peças do pacote. Cabeça e torso usam 0–1, braços 2–5, pernas 6–9, espada, besta, machado e lingote 10–13, capacete, peitoral e grevas 14–17, faixa e munhequeiras 18–20.

O atlas enviado está embutido. O JSON fornece pivôs, escalas, poses e totais, sem mapa de ocupação dos voxels. A geometria foi esculpida por código com os renders como guia. A granulação foi calibrada para os totais da referência. As distribuições por peça e o desenho de cada detalhe são aproximações. O bruto tem apoio das pernas um pouco mais largo para acomodar a escala do corpo.

## Animações e limites

A fase de caminhada movimenta pernas e braços em oposição. A cabeça olha ao redor, o corpo respira, e a orelha caída e a franja oscilam no shader. O ataque usa o tempo de recuperação do golpe nativo, com arco mais lento no bruto. A troca usa `escambando()` para substituir a arma pelo lingote e aproximar as mãos. Dano e brilho espectral conservam a indicação por cor.

A base não guarda armadura nem arma individual de Piglin. A escolha cosmética é estável pelo identificador da entidade. Cerca de um terço dos comuns recebe a besta e um quinto dos adultos recebe a armadura completa. A besta mira com dois braços, recua e volta à posição usando o ciclo do ataque existente. Não há disparo real de projétil, evento próprio de recarga ou bônus de defesa. O bebê usa o indicador juvenil existente, escala 0,80 para a cabeça e 0,52 para o corpo e não exibe equipamentos. A captura e o benchmark exercitam essa pose explicitamente. Não foi acrescentado nascimento de bebês à geração natural.

## Malhas

As três grades são geradas ao inicializar o renderizador. Cada peça usa um lote de instâncias com transformações e paleta. O total de catálogo soma opções mutuamente exclusivas. A grade distante omite presas, cicatriz e braceletes da pele.

| Distância | Grade | Comum com espada | Catálogo |
|---|---|---:|---:|
| Menos de 24 blocos | 1/32 | 10.936 | 19.410 |
| 24 a 48 | 1/16 | 3.424 | 6.236 |
| Acima de 48 | 1/8 | 1.030 | 2.086 |

## Desempenho

| Piglins | FPS médio | Média em ms | Pior quadro em ms |
|---:|---:|---:|---:|
| 1 | 119,04 | 8,400 | 62,554 |
| 10 | 33,39 | 29,952 | 176,618 |
| 50 | 14,17 | 70,592 | 167,261 |

Vulkan por CPU com llvmpipe, Mesa 25.0.7, LLVM 19.1.7. Ensaio fora da tela em 768 × 480 com seed 20261212, câmera a 14 blocos, detalhe próximo, entidades em posições fixas acima do terreno com movimentos defasados. Um comum na primeira carga. As demais alternam comum, bruto, zumbificado, bebê, armadura, besta e troca. Dez quadros de aquecimento e vinte medidos por carga, com sincronização. Inclui animação, envio de buffers e desenho do chunk e das entidades. Exclui IA, interface e apresentação em janela.

As três médias ficaram abaixo de 180 FPS. A amostra é curta e apresenta picos. Faltam medição em jogo com a configuração normal e validação na GTX 1650 de 4 GB, indisponível aqui.

## Testes

Na pasta `jogo`

```sh
cargo test --locked --features visual-piglin-astra --lib -- aurum:: piglin infernal --nocapture
cargo test --locked --features visual-piglin-astra --lib aurum_offscreen -- --ignored --nocapture
cargo test --locked --features main-consolidada --lib -- aurum:: piglin infernal --nocapture
```

Na configuração isolada passaram 13 testes com 0 falhas. O benchmark manual ignorado pelo filtro passou em execução separada. Os quatro testes novos cobrem combinações de equipamento, ancoragem das peças, escalas, troca de ouro, dano, brilho e níveis de detalhe.

A configuração consolidada passou nos mesmos 13 testes com 0 falhas, 0 ignorados e 1.396 filtrados. A primeira tentativa de link falhou com pouco espaço livre. A nova execução passou após limpeza de cache temporário. A suíte completa não foi executada.

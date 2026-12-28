# Lebre • Coelho

Branch `astra/coelho-visual` sobre `main` em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Rascunho para revisão visual do David.

![Frente, lado e três quartos](docs/lebre-vistas.jpg)
![Marrom, branco, preto, malhado e dourado](docs/lebre-cores.jpg)
![Adulto e filhote, assassino na luz e no escuro](docs/lebre-familia.jpg)
![Compressão, salto e pouso](docs/lebre-salto.jpg)

Capturas do renderizador em poses controladas. A última sequência mostra as fases separadamente.

## Integração e diferenças

- `MobKind::Rabbit` → coelho, ID 3 no registro de fazenda existente. `lebre` identifica o visual. A feature `visual-coelho-astra` integra `main-consolidada`. Mantidos o salto físico, IA, hitbox, criação, drops e formato de save.
- O JSON lista pivôs e poses, sem a matriz de voxels nem fatores individuais da cabeça. Reconstrução procedural em 11 partes com os renders como guia e RGB extraído do atlas próprio. Filhote com escala 0,55 e conjunto da cabeça ampliado 26% em relação ao corpo.
- A base não tem um campo de pelagem para o coelho. Atribuição visual estável pelo ID da entidade módulo 5, com 0 marrom, 1 branco, 2 preto, 3 malhado e 4 dourado. IDs múltiplos de 101 recebem a variante visual 5, assassino. A investida, os dentes, a sobrancelha e os olhos emissivos são visuais. A variante preserva o comportamento passivo. Um novo ID pode mudar a aparência.
- O shader aplica manchas por vértice em coordenadas locais, usando o ID para a semente, e reaproveita a geometria. Respiração, focinho pulsante, olhar e orelhas com mola. A velocidade vertical controla a extensão do salto. A física inicia o salto imediatamente, então a compressão começa na detecção do impulso ou do pouso, sem atrasar a simulação.

## Geometria e desempenho

| Grade | Entrada inicial em blocos | Base | Com dentes |
|---|---|---:|---:|
| 1/32 | abaixo de 6,5 | 13.364 | 13.482 |
| 1/16 | 6,5 até 9,5 | 1.306 | 1.384 |
| 1/8 | acima de 9,5 | 454 | 496 |

Referência de 13.370 triângulos em repouso. Malhas geradas uma vez, células agrupadas em 2³ e 4³, orelhas simplificadas ao longe. Histerese de meio bloco em cada sentido. Lotes pré-alocados de até 128 coelhos por nível, excedentes usam o desenho da base. Histerese evita alternância repetida no limite, sem interpolação entre malhas.

Vulkan via llvmpipe em CPU, perfil de teste, 768 × 480, seed 20261212. Grade suspensa sobre terreno gerado, distância ao centro da grade, câmera fixa e mesma configuração. Dez quadros de aquecimento, vinte cronometrados com espera da GPU. Inclui poses, envio e desenho. O teste usa trajetórias sintéticas, sem simulação completa nem apresentação da janela. Alguns animais podem se sobrepor na grade.

| Distância | Coelhos | Parados FPS / ms | Pulando FPS / ms |
|---|---:|---:|---:|
| 6 | 1 | 359.51 / 2.782 | 396.64 / 2.521 |
| 8 | 1 | 796.36 / 1.256 | 772.04 / 1.295 |
| 8 | 10 | 227.51 / 4.395 | 245.04 / 4.081 |
| 8 | 50 | 68.89 / 14.516 | 84.68 / 11.809 |
| 10 | 1 | 119.91 / 8.340 | 484.63 / 2.063 |
| 10 | 10 | 240.48 / 4.158 | 207.57 / 4.818 |
| 10 | 50 | 96.86 / 10.324 | 86.02 / 11.625 |
| 15 | 1 | 761.08 / 1.314 | 587.19 / 1.703 |
| 15 | 10 | 378.47 / 2.642 | 402.84 / 2.482 |
| 15 | 50 | 141.73 / 7.056 | 132.58 / 7.543 |
| 26 | 1 | 875.05 / 1.143 | 924.59 / 1.082 |
| 26 | 10 | 651.10 / 1.536 | 579.49 / 1.726 |
| 26 | 50 | 198.77 / 5.031 | 201.39 / 4.965 |

Antes de antecipar o nível distante, 50 coelhos a 10 blocos deram 61,58 FPS parados e 61,83 pulando. Na medição final, um único coelho parado a 10 blocos teve um quadro de 106,284 ms, puxando a média para baixo. Amostras curtas apresentam variação. A meta de 180 FPS em partida na GTX 1650 permanece sem validação.

## Testes dirigidos

- Visual isolado — test result: ok. 17 passed; 0 failed; 2 ignored; 0 measured; 1114 filtered out; finished in 31.26s
- Configuração consolidada — test result: ok. 17 passed; 0 failed; 1 ignored; 0 measured; 1391 filtered out; finished in 30.48s
- Medição manual — test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1132 filtered out; finished in 7.48s

Em `jogo/`

```sh
cargo test --locked --features visual-coelho-astra --lib -- lebre rabbit coelho --nocapture
cargo test --locked --no-default-features --features main-consolidada --lib -- lebre rabbit coelho save::tests:: --nocapture
cargo test --locked --features visual-coelho-astra --lib -- lebre_offscreen --ignored --nocapture
```

Para os retratos, definir `ASTRA_PORTRAIT=1 ASTRA_RGBA=/tmp/lebre-jump.rgba` no último comando. Chaves 0 a 5, front, side, family, dark, prep, jump e land. Saída RGBA 1152 × 1152. A cozinha de QA descartável não foi preparada. Suíte completa e validação em partida pendentes.

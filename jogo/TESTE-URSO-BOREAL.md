# Boreal • Urso polar

Base `main` em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/urso-polar-visual`, em revisão pelo David. Sem merge.

![Adulto, filhote, marcha, postura defensiva, rugido, ataque e nado](docs/boreal.jpg)

Da esquerda para a direita, adulto frontal, ¾ e perfil. Depois filhote, passo e defesa frontal. Na última linha, rugido, patada e remada. Capturas do renderizador em poses controladas, com enquadramento próprio por vista e sem água no retrato de nado.

## Integração

- `MobKind::PolarBear` → urso polar. `boreal` identifica o visual. A feature `visual-urso-polar-astra` entra em `main-consolidada`. Sem mudança em IA, dano, spawn, colisão ou save.
- As 11 partes anatômicas usam 21 grupos de desenho. 0 é o corpo, 1 a cabeça, 2 o focinho, 3 a mandíbula, 4–5 as orelhas e 6 a cauda. 7–10, 11–14 e 15–18 são os segmentos superiores, inferiores e patas na ordem dianteira esquerda, direita, traseira esquerda, direita. 19–20 são o interior da boca e dentes, omitidos com a boca fechada.
- O JSON traz contagens e poses, sem coordenadas de cada voxel. Escultura procedural reconstruída com as referências do ZIP e cores amostradas do atlas original. Funciona sem arquivos externos. O filhote usa fator 0,55 com cabeça e orelhas ampliadas em 27% sobre essa escala. O JSON descreve a proporção em texto.
- Passos diagonais, flexão, patas planas em solo nivelado, oscilação do tronco, farejo, respiração, orelhas, nado, elevação gradual e golpe. A recarga marca o contato. Como a IA pode aplicar dano imediatamente, a antecipação pela distância da câmera pode falhar no primeiro golpe ou contra outra criatura. A remada usa água na altura do tronco. A física existente controla a altura na água.

## Geometria

| Grade | Base | Rugido |
|---|---:|---:|
| 1/32 | 25.286 | 25.378 |
| 1/16 | 2.802 | 2.898 |
| 1/8 | 656 | 656 |

Contagens por instância visível. Referência de 25.742 na base. Agrupamento de células 2³ e 4³ com prioridade para detalhes escuros. Mandíbula integrada ao focinho ao longe. Limiares de 12 e 32 blocos com histerese de um bloco. Malhas geradas uma vez e lotes de até 128 por nível com buffers de pose reutilizados. Excedentes usam o desenho anterior. Sem medição das alocações internas do driver.

## Comparativo local

Vulkan via llvmpipe em CPU, Mesa 25.0.7, perfil test, 768 × 480, seed 20261212. Mesmo terreno, câmera e disposição em grade suspensa para os dois desenhos. Dez quadros de aquecimento e vinte medidos com espera da GPU. Inclui preparação de poses, envio e desenho. Sem simulação completa nem apresentação da janela. A distância é até o centro da grade. A referência anterior usa o caminho original `mob_vertices` no mesmo binário.

| Distância | Ursos | Antes FPS / ms | Boreal FPS / ms |
|---:|---:|---:|---:|
| 8 | 1 | 505.68 / 1.978 | 212.63 / 4.703 |
| 8 | 10 | 164.70 / 6.072 | 32.63 / 30.643 |
| 8 | 50 | 71.29 / 14.028 | 8.54 / 117.104 |
| 14 | 1 | 687.00 / 1.456 | 577.65 / 1.731 |
| 14 | 10 | 365.33 / 2.737 | 190.85 / 5.240 |
| 14 | 50 | 107.29 / 9.320 | 41.45 / 24.126 |

A carga aumenta sobretudo com 50 ursos próximos. A meta de 180 FPS na GTX 1650 continua sem validação. Verificar na máquina do David antes de aprovar.

## Verificação dirigida

- Visual isolado — test result: ok. 10 passed; 0 failed; 1 ignored; 0 measured; 1122 filtered out; finished in 34.95s
- Main consolidada — test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 1399 filtered out; finished in 34.17s
- Benchmark manual — test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1132 filtered out; finished in 13.17s

Comandos em `jogo/`

```sh
cargo test --locked --features visual-urso-polar-astra --lib -- boreal urso:: urso_profile --nocapture
cargo test --locked --no-default-features --features main-consolidada --lib -- boreal urso:: urso_profile --nocapture
cargo test --locked --features visual-urso-polar-astra --lib -- boreal_offscreen --ignored --nocapture
```

O teste manual usa o dispositivo Vulkan disponível. Para um retrato, definir `ASTRA_PORTRAIT=1 ASTRA_RGBA=/tmp/boreal-roar.rgba` no último comando. Saída RGBA 1152 × 1152. Suíte completa pendente.

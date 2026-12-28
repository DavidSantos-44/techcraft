# Irisara • Papagaio

Branch `astra/papagaio-visual` sobre `main` em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Rascunho para revisão de David, sem merge.

![Vermelho, azul, verde, ciano e cinza](docs/irisara-cores.jpg)
![Pousado, voando, dançando e no ombro](docs/irisara-poses.jpg)

As imagens mostram o pipeline em poses controladas. A última usa um suporte de teste para representar o ombro. O retrato de dança mostra a pose sem as partículas do mundo.

## Modelo e movimentos

- `MobKind::Arara` → papagaio. Chave interna `techcraft:arara`. Variante estável por ID módulo 5, na ordem vermelho, azul, verde, ciano e cinza.
- O JSON traz pivôs, poses e totais, sem a lista de voxels ou tabela numérica por material. Reconstruí os volumes proceduralmente. Os 52 valores RGB distintos usados na paleta foram conferidos no atlas entregue. A associação entre tons e regiões segue os renders e descrições do ZIP.
- Das 14 entradas, 11 pertencem à ave. Olhos e crista têm lotes próprios para piscar e acompanhar a cabeça com atraso. Galho e ombro são referências de cena. As notas usam o sistema de partículas existente.
- Peito respirando, olhar em passos, marcha curta, inclinação em curva, batida de asa com atraso nas primárias, correção de cauda e recolhimento dos pés. No chão, o apoio desconta a altura do galho de referência e a cauda se aproxima da horizontal. No ombro a escala é 0,43.
- O jogo ainda não tinha papagaio. Acrescentei registro e movimento local, com até cinco aves na selva sobre grama ou folhas, de dia. O sorteio próprio preserva o dos outros passivos. Sem domesticação, inventário, sons, loot ou persistência específica. Aproximar-se a menos de 1,95 bloco do ponto de apoio permite o pouso automático de uma ave. Ela decola quando o jogador perde o contato com o chão.
- Dança a menos de oito blocos de um toca-discos em reprodução pelo sistema de áudio local. A cadência é procedural, sem análise de batida. Nenhuma gravação incluída.

## Geometria e custo

| Grade | Distância inicial em blocos | Triângulos com olhos abertos |
|---|---|---:|
| 1/32 | abaixo de 8 | 9656 |
| 1/16 | de 8 até 14 | 1578 |
| 1/8 | acima de 14 | 506 |

A referência de perto soma 11.618. Histerese de um bloco. Agrupamento 2³ e 4³ com simplificação das primárias e da cauda ao longe. Geometria pré-calculada compartilhada pelas cinco paletas e lotes pré-alocados de 128 aves por nível.

Vulkan via llvmpipe em CPU, perfil de teste, 768 × 480, seed 20261212, terreno gerado e aves em grade suspensa. A distância indica o centro da grade. A medição inclui preparação das poses, envio e desenho sincronizado, com 10 quadros de aquecimento e 20 medidos. Sem simulação do mundo, janela ou reprodução de áudio. Para 10 e 50 aves a grade pode ter sobreposição de asas. Valores locais sujeitos à variação de carga.

| Distância | Aves | Pousadas FPS / ms | Voando FPS / ms |
|---:|---:|---:|---:|
| 6 | 1 | 418.14 / 2.392 | 351.33 / 2.846 |
| 10 | 1 | 719.75 / 1.389 | 704.66 / 1.419 |
| 10 | 10 | 275.74 / 3.627 | 240.24 / 4.163 |
| 10 | 50 | 68.23 / 14.656 | 70.89 / 14.107 |
| 15 | 1 | 836.05 / 1.196 | 718.06 / 1.393 |
| 15 | 10 | 475.97 / 2.101 | 459.10 / 2.178 |
| 15 | 50 | 132.95 / 7.522 | 136.14 / 7.345 |
| 26 | 1 | 687.97 / 1.454 | 794.61 / 1.258 |
| 26 | 10 | 594.09 / 1.683 | 534.09 / 1.872 |
| 26 | 50 | 186.57 / 5.360 | 188.00 / 5.319 |

Na rodada anterior, com o limite do médio em 20 blocos, 50 aves a 15 blocos deram 87,67 FPS pousadas e 37,46 voando, incluindo um quadro de 182,639 ms. Antecipei o nível distante para 14 blocos, preservando o detalhe próximo. O resultado na GTX 1650 e a meta de 180 FPS no jogo completo continuam pendentes.

## Testes dirigidos

- Visual isolado — test result: ok. 4 passed; 0 failed; 1 ignored; 0 measured; 1138 filtered out; finished in 0.15s
- Configuração consolidada — test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 1400 filtered out; finished in 16.85s
- Medição manual — test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 1142 filtered out; finished in 7.11s

Comandos em `jogo/`

```sh
cargo test --locked --features visual-papagaio-astra --lib -- irisara arara --nocapture
cargo test --locked --no-default-features --features main-consolidada --lib -- irisara arara jukebox_ui --nocapture
cargo test --locked --features visual-papagaio-astra --lib -- irisara_offscreen --ignored --nocapture
```

Para retratos, usar `ASTRA_PORTRAIT=1 ASTRA_RGBA=/tmp/irisara-flight.rgba` no último comando, com chaves 0 a 4, front, flight, dance ou seat. Imagem RGBA 1152 × 1152. Suíte completa e validação interativa em partida pendentes.

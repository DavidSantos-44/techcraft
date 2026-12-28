# Coral · Tartaruga

Branch `astra/tartaruga-visual` criada da main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Revisão em draft, sem merge.

![Frente, três quartos, nado, filhote, vista superior e escavação](docs/coral.jpg)

## Visual

- Identificador interno `coral` → Tartaruga, ligado a `MobKind::Turtle`. Partes 0 casco, 1 corpo, 2 cabeça, 3–4 nadadeiras frontais, 5–6 traseiras e 7 cauda. A feature `visual-tartaruga-astra` integra o perfil `main-consolidada`.
- O JSON fornecido tem poses, dimensões e contagens, sem as coordenadas individuais dos voxels. Reconstituição procedural a partir dessas medidas e das imagens aprovadas, com o PNG original do pacote. Cúpula em placas, costuras, margem segmentada, plastrão, olhos com reflexo, nadadeiras afuniladas.
- O filhote compartilha a geometria com a adulta. Cabeça 0,68, nadadeiras 0,42 e demais partes 0,45. Movimento aquático, caminhada, respiração, piscadas, escavação, flash de dano e queda lateral. A morte usa tamanho adulto quando o evento de saque não traz o mob.
- Ovos e areia do pacote servem de referência. O jogo já coloca de um a quatro ovos em um bloco sobre areia, com rachadura e eclosão. Mantive esse ciclo e a busca de água do filhote. A escavação e o deslocamento na areia emitem poeira pelo sistema atual. Os retratos isolam o modelo, sem cenário ou blocos.
- Malhas pré-computadas e instanciadas, sem remontagem por quadro. Contagens medidas de 16.406 triângulos em 1/32 abaixo de 16 blocos, 2.858 em 1/16 de 16 a 32 e 970 em 1/8 além de 32. A reconstrução difere dos 23.596 triângulos da referência.
- Registro no renderizador e consulta de leitura do temporizador de postura. Sem mudar IA, spawn, save, inventário, física, outros mobs ou CI.

## Desempenho medido

Vulkan por software, llvmpipe CPU com Mesa 25.0.7, perfil de teste. Mesmo chunk de seed 20261212, alvo fora da tela de 768×480, câmera a 12 blocos do centro. Adultas alternando nado e caminhada, a primeira nadando. Dez quadros de aquecimento e vinte cronometrados, com sincronização por quadro. Inclui poses, envio das instâncias, terreno e desenho. Não inclui IA, partículas do mundo, interface ou apresentação. A cena instancia os modelos diretamente e preserva o limite natural de cinco.

| Tartarugas | FPS | Média em ms | Pior quadro em ms |
|---:|---:|---:|---:|
| 1 | 295,20 | 3,388 | 6,295 |
| 10 | 33,48 | 29,865 | 43,060 |
| 50 | 9,49 | 105,370 | 250,591 |

Os dois maiores grupos ficaram abaixo de 180 FPS neste ambiente. Sem GTX 1650 disponível. A execução no jogo completo e a aprovação visual pelo David permanecem pendentes.

## Testes

- `cargo test --locked --features visual-tartaruga-astra --lib -- coral:: turtle tartaruga --nocapture` passou em 14 casos, zero falhas. O benchmark manual foi ignorado nesta rodada e passou separadamente com `cargo test --locked --features visual-tartaruga-astra --lib coral_offscreen -- --ignored --nocapture`.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- coral:: turtle tartaruga --nocapture` passou em 14 casos, zero falhas, zero ignorados, 1.393 filtrados. Cobertura de malhas e limites de LOD, escalas do filhote em 100 poses, postura, eclosão, crescimento e persistência. São os mesmos casos nos dois perfis. Sem compilação release por limite de espaço em disco.

Para revisar em jogo, acompanhe uma adulta da praia até a água e compare as remadas. Ofereça alga a um casal perto da praia natal. Confira a escavação, os ovos na areia e a proporção da cabeça após a eclosão. Atravesse os limiares de 16 e 32 blocos.

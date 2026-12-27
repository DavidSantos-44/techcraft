# Geodo · Shulker

Base main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/shulker-visual`. Draft para revisão visual.

![Frente, três quartos, disparo e concha fechada](docs/geodo.jpg)

## Modelo e integração

- `geodo` → Shulker, associado à sentinela existente. Índices locais 0 base, 1 tampa, 2 cabeça, 3–8 tentáculos, 9 projétil, 10 partícula. Perfil `main-consolidada` habilita `visual-shulker-astra`.
- O ZIP fornece contagens, poses e renders, sem mapa de ocupação. Reconstrução procedural dos volumes e medalhões em Rust, usando o atlas original incluído. As contagens diferem das 22.094 faces triangulares de referência. As malhas completas têm 15.268, 1.790 e 408 triângulos respectivamente, contando cada parte uma vez. Na tela variam com cabeça visível, tiros e partículas.
- Malhas por parte em 1/32, 1/16 a partir de 16 blocos e 1/8 acima de 32. Instâncias agrupadas com memória pré-alocada. Cor pelo índice da paleta de corantes. A cabeça mantém a cor do atlas. O clique direito com corante consome uma unidade em sobrevivência ao trocar de cor.
- Dobradiça a 0°, 20° ±3°, 62° e 80° na morte. Cabeça retrátil, seis braços em contrafase, partículas ao redor e rastro por instâncias, explosões pelo emissor existente. Mantém dano, blindagem, trajetória guiada, levitação, recarga e saque existentes. A frente segue um eixo fixo no plano de apoio.
- Ao perder apoio ou sofrer dano aberto, tenta uma célula de ar em até 3×3 colunas e seis alturas em torno do marcador. Verifica apoio sólido cardinal e ocupação por outras sentinelas. Se não achar destino, fica no lugar. O registro regional valida a origem gerada separadamente da posição atual.

## Persistência

Os registros antigos permanecem roxos. A linha de 24 bytes usa valores reservados de face para cor, de deslocamento para posição lateral e do byte alto da recarga para preservar a âncora de geração após o teleporte. Os ticks continuam no byte baixo. **Use uma cópia do mundo para revisar**. Versões antigas podem rejeitar registros tingidos ou teleportados.

## Medição

Vulkan llvmpipe, Mesa 25.0.7, CPU da nuvem, perfil de teste. Mesmo chunk de seed 20261212, 768×480 fora da tela, câmera a 12 blocos do centro. Instâncias acima do terreno, alternando espiando e disparando, a primeira dispara. Dez quadros de aquecimento e vinte cronometrados por carga com espera da GPU. Inclui poses, envio, terreno e desenho. Exclui simulação, interface e apresentação. O ensaio de 50 instancia diretamente o renderizador, preservando o limite de 32 do arquivo legado.

| Shulkers | FPS | Média ms | Pior ms |
|---:|---:|---:|---:|
| 1 | 246,54 | 4,056 | 5,423 |
| 10 | 28,23 | 35,419 | 46,287 |
| 50 | 6,69 | 149,433 | 396,843 |

Abaixo de 180 FPS com 10 e 50 neste ambiente. GTX 1650 indisponível. Desempenho no desktop do David e aprovação visual em jogo pendentes.

## Validação

`cargo test --locked --features visual-shulker-astra --lib geodo_offscreen -- --ignored --nocapture` passou. Os retratos usam o mesmo pipeline com ASTRA_PORTRAIT=1 e ASTRA_RGBA apontando para a saída RGBA. A primeira execução detectou arredondamento no teste de altura. A comparação agora aceita erro inferior a 0,000001 bloco. As capturas finais incluem a correção da orientação das faces.

`cargo test --locked --no-default-features --features main-consolidada --lib -- geodo:: shulker levitation end_city_java_native_session --nocapture`

33 passaram, 0 falharam, 3 ignorados (dois exigem dados locais e um exige cena descartável), 1.373 filtrados. Inclui poses e LOD, clique com consumo e teleporte, apoio lateral, arquivo com 16 cores, levitação, saque, reabertura e várias sentinelas em cidades sintéticas. O teste focado do visual também passou em 9 casos antes da integração final do registro regional. A suíte consolidada acima cobre a integração final. Sem build release por espaço disponível no ambiente.

Para revisar, mire numa sentinela no End, use um corante com o botão direito e reabra a cópia do mundo. Confira a cabeça amarela, a abertura antes do disparo e a levitação ao receber o tiro. Ataque com a tampa aberta perto de outro apoio sólido, depois afaste-se além de 16 e 32 blocos.

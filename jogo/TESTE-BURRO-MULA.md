## Cangalha • burro e mula

Base `c1a911cecaddf2100b9d3c090b7474e89445091d`, branch `astra/burro-mula-visual`.

**Escopo da demonstração.** A base não tem espécies próprias para burro e mula nem inventário de alforjes. A integração é visual e usa os equinos nativos sem armadura apenas no mundo com identificador `astra-cangalha`. Outros mundos continuam com seus modelos. Não criei espécie persistida, geração natural, inventário ou dano de coice. O formato do save permanece intacto.

![Frente, perfil, três quartos, marcha, sela e zurro](docs/cangalha.jpg)

![Burro, mula, alforjes e filhote](docs/cangalha-variantes.jpg)

### Como revisar

1. Usar uma compilação com `main-consolidada`. Criar um mundo chamado **Astra Cangalha** sem outro de mesmo nome. Conferir o identificador exato. Procurar os equinos no mundo principal. A demonstração não força o aparecimento deles.
2. A paridade da quantidade de bits ativos no identificador do animal escolhe a pintura estável. `Cangalha / mule=false` → Burro cinza. `Cangalha / mule=true` → Mula marrom. Com armadura, vale a apresentação normal do cavalo.
3. No Criativo, usar um baú no animal para alternar a camada de carga. Esse estado visual é temporário, sem consumo, e reinicia na troca de cena. A sela depende da sela real. O arreio acompanha os dois equipamentos. A idade nativa, quando disponível, ativa o filhote e oculta tudo.
4. Montar sem sela para ver a postura de recusa. Com sela, deslocar-se e conferir apoio diagonal e movimento de cabeça e rabo. Na Sobrevivência, um golpe recebido de trás aciona o coice. De frente ou de lado, aciona a cabeça erguida, a boca e o zurro sintetizado. O ataque do jogador ainda causa dano real ao animal.

### Modelo

- 14 partes locais. Índices 0–2 corpo, pescoço e cabeça, 3–4 orelhas, 5–8 pernas FE/FD/TE/TD, 9 rabo, 10–11 alforjes, 12 arreio e 13 sela. Malhas por nível compartilhadas entre pelagens e enviadas por instância.
- O pacote fornece poses, contagens e renders, sem a grade de voxels. A reconstrução procedural usa os pivôs e as amostras de cor do atlas. A base do corpo fica a 0,86 e o dorso do corpo perto de 1,18, com equipamento chegando a cerca de 1,24. A escala do filhote é 0,55. Estimei o fator relativo de cabeça e orelhas em 1,22 pela vista do filhote, pois faltam escalas numéricas individuais.
- O sentido de rotação do pescoço e da cabeça no zurro foi adaptado ao sistema local para levantar o focinho. Os passos usam distância percorrida. O atraso das orelhas é uma defasagem procedural.
- Capturas controladas do renderizador. A animação é calculada por código, sem clipes nem recursos de terceiros. A cena de medição usa terreno gerado, câmera fixa a 23 blocos do centro e fileiras em marcha, alternando pintura e estados de equipamento.

### Triângulos

| Grade e distância | Sem equipamento | Alforjes | Sela |
|---|---:|---:|---:|
| Referência | 15.194 | 19.088 | 17.296 |
| 1/32 abaixo de 6,5 | 9.968 | 10.534 | 10.536 |
| 1/16 de 6,5 a 9,5 | 780 | 1.126 | 1.128 |
| 1/8 acima de 9,5 | 404 | 460 | 508 |

A malha gerada tem menos triângulos que a referência, sobretudo nos acessórios. A aprovação da silhueta e das poses depende da revisão visual.

### Desempenho

FPS e tempo médio por quadro em ms. Vulkan por CPU via Mesa llvmpipe, 768×480, seed 20261212, 10 quadros de aquecimento e 20 medidos por rodada. Cada medição inclui animação, envio, desenho e sincronização. Todas as instâncias ficam no LOD distante. A câmera e os movimentos são programados. Não inclui a simulação completa do jogo.

| Animais | Rodada 1 | Rodada 2 | Rodada 3 | Mediana |
|---:|---:|---:|---:|---:|
| 1 | 149,35 / 6,696 | 161,16 / 6,205 | 259,35 / 3,856 | 161,16 / 6,205 |
| 10 | 222,78 / 4,489 | 128,43 / 7,786 | 170,97 / 5,849 | 170,97 / 5,849 |
| 50 | 89,14 / 11,218 | 54,80 / 18,247 | 71,85 / 13,919 | 71,85 / 13,919 |

A simplificação distante reduziu a variante com alforjes de 622 para 460 triângulos. Com 50 animais a mediana anterior era 80,83 FPS e caiu para 71,85. As amostras variam muito e não demonstram ganho. Falta medir o preset normal em uma GTX 1650. A meta de 180 FPS continua sem validação.

### Testes direcionados

- main-consolidada — 27 passaram, 0 falharam, 1.621 filtrados.
- visual-cavalo-astra — 15 passaram, 0 falharam, 2 manuais ignorados. Executei o benchmark de Cangalha separadamente, incluindo 11 capturas e três rodadas de desempenho. O benchmark do cavalo permaneceu ignorado.
- Os testes novos cobrem os três LODs, poses em 64 fases, ancoragem, cascos, origem do ataque, equipamento por indivíduo, filhote e síntese do zurro. O save e a recuperação de equipamento do cavalo são verificados pelo teste existente. Suíte completa pendente.

~~~sh
cd jogo
cargo test --locked --features visual-cavalo-astra --lib -- cangalha alazao cavalo horse --nocapture
cargo test --locked --features visual-cavalo-astra --lib -- cangalha_offscreen --ignored --nocapture
cargo test --locked --no-default-features --features main-consolidada --lib -- cangalha alazao cavalo horse --nocapture
~~~

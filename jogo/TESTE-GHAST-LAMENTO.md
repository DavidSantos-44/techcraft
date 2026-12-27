# Lamento · Ghast

Branch `astra/ghast-visual` criada a partir de main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A opção `visual-ghast-astra` integra `main-consolidada`.

![Calmo, três quartos, ataque e ataque no escuro](docs/lamento.jpg)

## Arte e poses

O atlas original de 256 × 256 veio do pacote enviado. O JSON contém contagens, pivôs e poses, sem a ocupação individual dos voxels. Reconstruí a superfície a partir das vistas e selecionei as amostras de cor no atlas. O desenho em lotes adapta a infraestrutura original de Faísca e o mesher do projeto.

`MobKind::Ghast` corresponde a Ghast e `ProjectileKind::GhastFireball` à bola de fogo. As 33 partes lógicas seguem a ordem do modelo. Os IDs 0 a 5 representam corpo, rosto calmo, rosto de ataque, esfera, partículas e poeira. O segmento j do tentáculo i tem ID 6 + 3i + j. As nove cadeias compartilham três malhas de segmento. Poeira e brasas compartilham um cubo instanciado.

O corpo de 116 células de largura usa uma máscara de ocupação temporária. Apenas as faces externas são enviadas à GPU. Os ângulos de repouso e de ataque vêm do JSON. A onda tem amplitude crescente e defasagem por elo. Cada pivô acompanha a extremidade do anterior, com leve sobreposição nos encaixes.

## Integração

- O centro visual acompanha o ponto de disparo da base, 1,6 bloco acima da origem do mob, mais os 0,62 bloco entre a boca e o centro. A oscilação tem amplitude de 0,35 bloco. A sombra e o ajuste de altura consultam a coluna central até 21 blocos abaixo. Em terreno irregular, bordas laterais não têm teste de contato individual.
- O rosto muda de uma vez durante o último segundo da recarga em perseguição, dentro do alcance de 40 blocos. Permanece aberto por 0,38 s após o disparo. A esfera cresce na boca e o deslocamento visual inicial do projétil desaparece em 0,34 s. A trajetória física permanece na base. Não encontrei suporte a rebatida dessa bola. O mecanismo existente de desvio de flechas não foi alterado.
- Partículas em buffer reutilizado. Aproximadamente 8 grãos de poeira por segundo em repouso e 35 brasas e partículas de fumaça por segundo no ataque. Sem partículas à distância.
- O estado visual é transitório. Não há alteração em save, IA, colisão, dano, spawn ou drops. O tamanho aprovado excede a hitbox original. O desenho anterior cobre excedentes acima de 96 instâncias por nível.

## Triângulos e distância

| Grade | Distância inicial | Calmo | Ataque com esfera |
|---|---|---:|---:|
| 1/32 | < 24 | 73.970 | 83.146 |
| 1/16 | 24 a 48 | 20.960 | 23.140 |
| 1/8 | > 48 | 5.910 | 6.522 |

A contagem inclui a casca, um rosto e as nove cadeias. A sombra e cada partícula acrescentam 12 triângulos. A referência de 82.582 e 96.566 inclui camadas próprias. As malhas geradas diferem nesses totais e em detalhes da superfície. O cache é criado uma vez. A histerese mantém o nível anterior nas faixas de 22 a 26 e 46 a 50 blocos. À distância, cada tentáculo usa uma única malha animada.

## Reprodução em jogo/

```bash
cargo test --locked --features visual-ghast-astra --lib -- lamento:: ghast --nocapture
cargo test --locked --features visual-ghast-astra --lib lamento_offscreen -- --ignored --nocapture
cargo test --locked --features main-consolidada --lib -- lamento:: ghast --nocapture
cargo test --locked --test alquimia mobs_novos_drops_e_ghast_atirando
```

## Desempenho

Vulkan em CPU Linux com llvmpipe, Mesa 25.0.7, perfil de teste, 768 × 480. A câmera fica a 22 blocos do centro do grupo sobre terreno gerado com seed 20261212. Grupos de até dez colunas e cinco fileiras em altura, sem sobrepor as posições. Os índices pares simulam a carga. O teste inclui atualização das instâncias, envio e espera pela GPU virtual, com a mesma configuração para a base e Lamento. Após uma rodada de aquecimento por versão, descartei 10 de 30 quadros. Os tempos médios em ms equivalem a 1.000 dividido pela média de FPS medida nos 20 quadros restantes.

| Ghasts | Base FPS | Base ms | Lamento FPS | Lamento ms |
|---:|---:|---:|---:|---:|
| 1 | 171,76 | 5,82 | 54,21 | 18,45 |
| 10 | 142,90 | 7,00 | 15,36 | 65,10 |
| 50 | 53,60 | 18,66 | 6,22 | 160,77 |

Houve regressão em todos os grupos. O cache e os lotes evitam refazer a malha e o grupo maior mistura os níveis próximo e médio. O custo da geometria continua alto nesse ambiente. A amostra é curta e o teste fora da tela não inclui a simulação completa, o HUD e o carregamento contínuo. A meta de 180 FPS na GTX 1650 permanece sem validação.

## Resultados

Os quatro testes novos passaram na frente isolada. Cobrem as expressões e a carga, as nove cadeias em 240 instantes e cinco intensidades de ataque, a histerese nos dois sentidos e as contagens com verificação das normais externas do corpo. O ensaio gráfico ignorado por padrão passou separadamente, incluindo capturas com luz de cena normal e zerada.

Na configuração consolidada os mesmos quatro testes passaram. O teste de integração de drops e disparo do Ghast no Infernal passou. Não houve falha nas seleções executadas. A suíte completa não foi executada.

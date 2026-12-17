# Cidade e navio do End: cenário de QA

As peças são obtidas da instalação Java do jogador; nenhum JAR, molde, dump de voxel ou save com esses dados faz parte deste commit. Comando de diagnóstico para a bancada: `cargo run --example dot_audita_cidade_qa -- caminho/1.21.1.jar`. O código deixa o gerador comum intacto; os chunks da bancada só existem em memória. Sem substituição dos baús de élitros provisórios.

O cenário combina base, teto, torre, passarela e navio. A base exige suporte em todas as colunas e diferença de altura ≤2; o navio fica ao fim de uma passarela de teste. É um encaixe de QA dentro da escala atual do TechCraft, não a frequência, a topologia ou os vãos de movimento exatos do Minecraft. A rota por ora foi aferida com as AABBs do jogo numa grade de ¼ de bloco, incluindo subidas de até um bloco e descidas de até dois. Não é um replay de controles e não prova salto/física de frame nem trepa na torre.

Verificação com o JAR 1.21.1 local: 8 seeds, quatro direções do conjunto, rota sala→porão em 254 passos de grade, 10 a 12 chunks, um marcador de élitros e dois de baús no navio, baús legados preservados. Os testes sintéticos conferem determinismo e pedaços distantes invariantes. Não cria os shulkers, as entidades da moldura, os itens nem decoração pendente.

# Creeper: recibo TARGET no movimento existente
Para corpo confirmado com relógio/selector nativo realmente executado,
a aquisição TARGET governa se o motor de navegação pode perseguir
o jogador. Distância legada não inventa aquisição, enquanto corpo
sem seletor nativo permanece no caminho anterior. MOVE pertencente
ao Swell continua parando navegação; JUMP independente permanece.
O teste usa update_mobs real, corpo nativo com sorteio sem aquisição
não persegue, com aquisição move-se rumo ao jogador, e jogador
inelegível não desencadeia perseguição. Corpo legado mantém o
comportamento de antes. Não pretende paridade de pathfinding Java,
cadência MeleeAttackGoal, HurtByTarget ou fuga de gatos.
Sem ativar seletores no jogo comum.

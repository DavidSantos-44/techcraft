# QA: cinemática Java 1.21.1 da pérola do Ender

Recorte isolado, sem alterar App, registro, portal aprovado, save ou jogo comum. Feature `qa-pearl-kinematics` não pertence à prévia.

Referências: [Ender Pearl, Minecraft](https://www.minecraft.net/en-us/article/ender-pearl) para a regra de teleporte ao chegar; [EnderPearlEntity, Yarn 1.21.1+build.3](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/projectile/thrown/EnderPearlEntity.html) para a interface de projeção/colisão; auditoria factual da referência oficial 1.21.1, sem distribuir código ou recursos.

- Movimento em blocos por tick, 20 Hz. Velocidade inicial 1,5; inaccuracy 1; direção normalizada antes de ruído triangular, amplitude 0,0172275 por eixo, sem normalização extra. Movimento horizontal do dono herdado, vertical apenas quando no ar.
- Sem impacto: posição seguinte usa movimento antigo; depois arrasto float .99 ar/.8 água convertido a double e gravidade .03 double no eixo Y.
- Impacto válido: destino é a posição atual antes de avançar, raw fall 5 HP, movimento do dono preservado, queda reiniciada. Dono inválido não gera teleporte.
- Entrada em gateway: transição da própria pérola com velocidade vertical -1 bloco/tick; não gera teleporte ou dano ao dono nesse evento. Eventual impacto posterior é distinto.
- Cooldown de 20 ticks sem renovar por tentativa recusada. Transiente, não componente salvo no jogador.

As quatro provas Linux cobrem lançamento (amostras explícitas), 20 ticks, avanço ar/água e destino pré-movimento/gateway. Não se afirma sequência RNG Java, tabela trigonométrica bit-exact, integração de portal, física de colisão, dano reduzido/Feather Falling, endermite, owner lifecycle ou persistência completa. Esses requisitos precedem promoção ao App.

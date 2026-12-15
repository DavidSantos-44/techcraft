# QA: placa de pressão de pedra

Abra **QA Placa de pressao de pedra** no pacote isolado em Sobrevivência. Este mundo descartável é v28 e não abre em versões anteriores.

1. Caminhe reto até a placa. A lâmpada à direita (ligada pelo pó) e a lâmpada no piso logo depois da placa (ligada pelo bloco sob a placa) acendem.
2. Fique parado em cima. As luzes permanecem ligadas. Saia da placa: após até um segundo de simulação, as duas apagam. Atravesse de novo para repetir.
3. Jogue um item sobre a placa e mantenha distância: só o item não acende as luzes. Se quiser testar a sustentação, use as placas do slot 1 e a picareta do slot 2 numa coluna ao lado da bancada: a placa não coloca sobre laje inferior, e quebrar seu piso derruba uma placa.
4. O funcionamento da placa antiga do templo não foi transferido para a nova. Não use a bancada para testar acionamento de TNT, que ficou fora desta entrega.

O save da bancada foi reaberto em v28 e o circuito validado por teste. A placa reavalia a ocupação a cada 20 ticks desde que ligou, como no [servidor oficial do Java 1.21.1](https://feedback.minecraft.net/hc/en-us/articles/29100721259021-Minecraft-Java-Edition-1-21-1). A fase da saída determina o tempo até apagar; a referência foi verificada no binário, não em uma comparação de tela.

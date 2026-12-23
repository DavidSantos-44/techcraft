# Lava: cadência base por dimensão
Referência verificada: Minecraft Java 1.21.1, manifesto oficial version
manifest v2; SHA-1 do cliente
`30c73b1c5da787909b2f73340419fdf13b9def88`.
A análise local em memória dos metadados e das constantes de
`LavaFluid.getTickDelay(LevelReader)` confirmou 10 ticks em dimensão
`ultraWarm` e 30 nas demais. Nenhum JAR, mapping, código ou recurso
da Mojang é armazenado no repositório ou empacotado.

No TechCraft a dimensão Infernal usa 10 ticks; Overworld e Final usam
30. Água permanece com 5 ticks. A fila, orçamento, interação, estados,
IDs e formato de save não mudam. A ativação inicial por edição continua
como antes; este recorte corrige o atraso-base das atualizações
subsequentes.

O teste exercita o solver real, verificando o avanço horizontal,
vertical e o despertar de uma fonte após quebra de seu vizinho sólido,
com ausência de avanço antes do prazo nas três dimensões.
O alcance da lava, atenuação por distância, seleção de rota e atraso
extra variável do Java ainda não são comprovados por este recorte.
Não é uma alegação de paridade completa de lava, nem de FPS.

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

## Seleção da descida
O mesmo levantamento factual confirmou `LavaFluid.getSlopeFindDistance`
4 no Nether, 2 nas demais dimensões. O solver usa agora a busca
limitada já existente para escolher a descida da lava nos tipos de
bloco implementados. Água conserva raio 4, a mesma regra de passagem
e as mesmas condições de empate. O teste de rampa prova seleção de
queda a quatro células no Nether, ausência de preferência fora do
Nether quando quatro células excedem o raio, saída imediata e empate.

O alcance horizontal da lava continua em três células (IDs antigos),
de modo que a escolha da direção não equivale ainda a alcance físico
completo em sete células no Nether. Nenhum novo ID ou save é criado.

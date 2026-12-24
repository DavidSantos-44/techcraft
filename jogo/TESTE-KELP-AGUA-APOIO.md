# Prova de água/apoio de alga Java 1.21.1, QA headless

A referência oficial Java 1.21.1 foi lida exclusivamente em memória,
com permissão da ferramenta, SHA-1 verificado
30c73b1c5da787909b2f73340419fdf13b9def88. Nenhum JAR, classe, bytecode,
asset ou dado original retido/distribuído. Fatos verificados por
tabela de verdade da classe específica (18 casos de água tag/amount):

- canAttachTo exclui magma; a classe ancestral ainda exige outra
  parte da planta ou face superior sturdy;
- colocação manual exige tag de água e amount 8 (fonte ou queda);
- crescimento consulta Blocks.WATER, inclusive água lateral (ao
  contrário da colocação manual), e chance 0,14 abaixo de idade 25;
- cabeça e corpo têm estado de fluido de fonte, sem falling;
- operações de encher via balde do bloco são recusadas; comprimento
  de crescimento com bonemeal é 1 (não habilitado nesta prova).

O objeto KelpWaterQa possui um World novo e um overlay isolado.
Não aceita World externo, não registra BlockId, não chama save
e não integra ao scheduler ou solver normal. Cada parte da
alga virtual converte somente a célula de água de destino em
fonte real do World descartável. A classificação reutiliza
block::fluid_info. Chunks não residentes ficam unknown, nunca
secos; crescimento lateral é permitido enquanto colocação manual
lateral é recusada.

A prova de suporte da planta usa testemunhas sólidas reais
(pedra, pedregulho, terra, grama, areia, cascalho, bedrock),
magma/frio/ar/fluido recusados. Não generaliza o sturdy Java para
vidro, lajes, escadas e outras formas ainda não auditadas:
qualquer outro suporte é unknown/fail-closed. Abaixo do caule,
overlay com fonte é suporte. Remover a base quebra cadeia
contígua virtual sem sobrescrever edição de terceiro; quebrar
acima reverte corpo inferior em cabeça com draw nextInt(25).
A água fonte permanece na prova efêmera. Nenhum ID novo colocado
no World. A prova não representa uma implementação de plantas
aquáticas no jogo: render, relight, simulação fluida, chegada
de chunks, edição dominante persistente e envelope DVXL ainda sem versão/IDs alocados devem
ser validados antes da fase jogável.

O gate anterior de processamento continua intacto. Neste gate
adicionamos apenas o teste de suporte/colocação e água real
descartável. Default e builds render continuam bloqueados.

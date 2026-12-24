# Avanços de recipientes (QA)

Java 1.21.1: cliente oficial temporário verificado SHA-1
30c73b1c5da787909b2f73340419fdf13b9def88. Os dados e o código original
não são incluídos na branch.

- O avanço de poções observa a retirada de um slot de poção, com um
  tipo válido de poção, e não o fim do cozimento. Água e poção estranha
  contam; garrafa de vidro, transferência bloqueada e funil não contam.
  O contrato aparece na classe PotionSlot e no critério brewed_potion.
- O avanço de pesca tática aceita um de quatro critérios de captura
  de peixe. Apenas bacalhau tem entidade e captura implementadas aqui;
  balde de bacalhau usado no evento real completa a alternativa,
  outros três tipos de peixe e anfíbios ainda ficam sem evento.
  Não altera a captura, vida, pose ou metadados dos peixes.
- O XP dos dois avanços originais é zero; o fixture do teste usa XP
  sintético para provar o crédito único e a preservação no save.
- Sem alteração de formato de save, sem habilitar avanços em mundos
  comuns, sem distribuir dados da instalação.

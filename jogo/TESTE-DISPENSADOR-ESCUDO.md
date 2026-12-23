# QA: escudo no dispensador (1.21.1)

Consulta do cliente e dos mapeamentos oficiais 1.21.1 em memória, verificados
por SHA-1 (cliente `30c73b1c5da787909b2f73340419fdf13b9def88`; mapeamentos
`2244b6f072256667bcd9a73df124d6c58de77992`). Nenhum recurso original
é incorporado ou distribuído.

A evidência é convergente:
- ShieldItem registra ArmorItem.DISPENSE_ITEM_BEHAVIOR e seu slot é OFFHAND.
- ArmorItem usa a caixa do bloco frontal, escolhe a entidade elegível,
  divide uma unidade e equipa o slot escolhido; seu fallback é a ejeção
  ordinária se não houver alvo elegível.
- Player.canTakeItem verifica se o slot determinado está vazio.
- ArmorStand.canTakeItem considera isDisabled; slots HAND são desabilitados
  quando isShowArms é falso. O modelo TechCraft só representa suportes sem
  braços, portanto nunca ganha uma mão/slot por aproximação.

O helper existente de armadura trata o escudo no offhand; não troca um
item equipado nem ocupa mochila cheia. A pilha conserva nome, desgaste e
encantamentos representados. Se um mob/cavalo não modelado também ocupa a
caixa frontal, a máquina conserva o insumo em vez de inventar equipamento
ou ordem. O ejetor mantém o comportamento já aprovado. Não há alteração
de dano, bloqueio, controles, física, novos estados ou formato de save.

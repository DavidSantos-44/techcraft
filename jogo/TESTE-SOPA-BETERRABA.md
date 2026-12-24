# Sopa de beterraba — fechamento QA

Item existente 635, receita Java local compatível: seis beterrabas
e uma tigela em sete slots, sem forma. A auditoria anterior do
cliente 1.21.1 indica Foods.BEETROOT_SOUP (helper nutrição 6,
saturação 0,6 × 2 × 6 = 7,2 e recipiente). Não há novo item,
save, geração ou recipe inventado.

Prova no App: 252 arranjos de 3×3 (dois slots vazios distintos
e tigela em qualquer dos sete restantes), recusa cinco/sete
beterrabas e grade 2×2, inventário cheio não duplica, fome cheia
não inicia, consumo aos 32 ticks, fome +6, saturação +7,2 e
devolução de tigela no slot selecionado, duas reaberturas.

A falha de arte objetiva era item_icon ausente em hotbar/mão:
beterraba, sementes e sopa só estavam mapeados para menus, atlas
e drop local. Novas entradas ITEM_ICON_SPECS usam a mesma fonte
local; não alteram IDs nem textura do bloco. Fixture sintética
prova atlas, hotbar, inventário, criativo e drop da sopa e raiz.
Não é aprovação visual do usuário nem medida no Acer.

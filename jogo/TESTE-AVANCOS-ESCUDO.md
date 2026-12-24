# Avanço de bloquear projétil (QA)

Referência Java 1.21.1: cliente oficial temporário verificado SHA-1
30c73b1c5da787909b2f73340419fdf13b9def88. A condição original em
story/deflect_arrow exige dano do tag is_projectile e blocked=true.
Arrow pertence ao tag original (o tag contém oito tipos). Não há
XP no avanço original; o teste usa dois pontos sintéticos para
demonstrar concessão única e persistência.

A integração observa apenas as duas rotas existentes de bloqueio
real de flechas, do esqueleto e do dispensador, depois de
ShieldBlock::Blocked. Golpes comuns, flecha nas costas e condição
negada não contam. Outros tipos de projétil ainda não bloqueados
por esta implementação não recebem concessões artificiais.

Sem lei física, cadência, arte ou formato de save novo. Nenhuma
parte dos recursos ou código originais é distribuída.

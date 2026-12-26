# Pérola precisa (App ordinary, atrás de feature de validação)

A coleção PON1 tem agora candidato para entrada real e consumo, cooldown de
20 ticks, movimento fracionado em 20 Hz, billboard da pérola, dano de queda
bruto 5 e origem do endermite antes de teletransportar. Salvar durante voo
preserva corpo, fração e identidade; morte limpa corpos sem reutilizar IDs.
O sorteio independente é reprodutível por seed/dimensão/ID, não replica o
estado de RNG do Java. Os espaços de QA de pérola assinada são independentes.

O probe usa jogo ordinário descartável e seed com sorteio positivo comprovável,
não substitui o RNG em produção. O dano protege armadura base e usa efeitos
e Protection já presentes. Janela compartilhada com outras fontes, Feather
Falling, interação com quadro/pintura, tickets de chunk e transferência de
proprietário entre dimensões ainda precisam de provas nativas. Gateway move
apenas a pérola ao destino fornecido pelo sistema da dimensão; se não houver
destino confirmado mantém a fila. A API de gateway e contato especial deve
ser testada em conjunto antes de promover. A feature NÃO está em main-consolidada.

Nenhum asset distribuído. Não há alteração no caminho normal feature-off.

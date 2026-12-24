# Kelp — fonte portadora e solver real (QA headless)

Prova incremental sem mudar uma linha do FluidSystem, água aprovada,
BlockRegistry, render ou DVXL. Apenas a bancada descartável chama o
solver existente explicitamente, enquanto a planta continua overlay
semântico. Não há IDs definitivos nem novo formato; KLP1 continua igual.

Três tanques sintéticos idênticos. No primeiro, plantio em água caindo
e crescimento em água lateral (regras já auditadas) convertem duas
células em fontes. No segundo, as mesmas células são fontes nativas
sem planta. No terceiro, a queda/lateral original não tem conversão
nem fonte doadora. Rodamos o solver real 240 ticks: primeiro e segundo
têm células e payload DVXL V16 comuns idênticos; terceiro seca.

Colheita entrega 2 algas, remove somente overlay; as fontes ficam.
Mais 120 ticks com nova notificação e 3.584 comparações de células
nos dois momentos. Checkpoint completo após colheita é byte-idêntico
ao controle nativo sem plantas, e reabre sem resíduos. A diferença
anterior de KLP1 era exclusivamente as duas linhas semânticas.

Como não existe modelo/BlockId no App, esta prova é sobre o líquido
portador e o próprio solver TechCraft, não geometria, RNG Java,
interação de kelp/lava ou geração natural. Se a água portadora
desaparecer por interação não modelada, recusar passo QA, colheita e
checkpoint; nunca inventar drop ou reformar a edição externa. Teste
privado altera uma célula diretamente para pedra e verifica as três
recusas. Não existe integração de scheduler ou de saves ordinários.

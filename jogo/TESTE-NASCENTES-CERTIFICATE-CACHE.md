# Cache RAM de certificado já comprovado (QA)

Limite um slot por cache explícito da bancada e um worker global,
raw no cache <= 8 MiB. A chave exige identidade (mundo, seed, receita,
época), descriptor, epoch do cache e todos os bytes SPR3 idênticos.
Nenhum checksum sozinho autoriza hit. A entrada é produzida só após
decode completo, prova regional real e descriptor recomputado igual.
O snapshot imutável de Ready é Arc, não World mutável nem conteúdo
editável do jogador. O cache não é persistido; reiniciar ou descartar
o objeto força prova integral.

O lookup e o insert ocorrem exclusivamente no worker de recuperação,
nunca no planner/frame. Cancelar muda epoch atômico sem adquirir mutex;
a entrada obsoleta é descartada na próxima consulta ou quando o cache
é descartado, sempre com cap1. Bytes diferentes após edição exigem
nova prova; identidade estrangeira não reutiliza, revisão inválida
recusa antes da prova. Sem mudança em menu, save normal, solver,
geração comum, atualizador ou pacote.

A memória medida é payload de blocos/luz dos 50 chunks e raw em RAM,
não o overhead do allocator, Arcs, metadados e mapa. Limite desses
buffers: 50*16*16*256*4 bytes + 8 MiB = 21.495.808 bytes; a amostra
real pode ser menor. A medição de tempo inclui validação e decode
dos bytes no worker e espera da entrega, não FPS/frame GPU.

Teste: duas reaberturas idênticas hit, raw editado miss e substituição,
identidade mesma seed/outro mundo miss e cancel, revisão incompatível
recusada, cache novo miss e cancel. Edições/fontes removidas
permanecem, snapshot igual por Arc e payload DVXL igual.

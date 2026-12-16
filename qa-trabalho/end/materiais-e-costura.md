# Materiais e montagem das cidades do End

A base de construção resolve tijolos de pedra do End, purpur (bloco, pilar nos três eixos, laje alta/baixa/dupla e 40 estados de escada), varas nas seis direções e vidro magenta, com aliases das texturas e textos da instalação local. Sem arquivos externos no pacote. O compilador separa blocos/ar de marcadores, guarda estados de adereços ainda pendentes e limita cada passagem ao recorte x/z intersectado pelo chunk. Não substitui o baú de élitros nem gera cidades por padrão.

Auditoria confere o catálogo inteiro no JAR original: 20 peças, 21.412 células de bloco/ar, 19 marcadores e 10 adereços sem equivalente. O teste de quatro chunks cobre inclusive coordenada negativa e carimbo com/sem ar. A forma de escada importada preserva o canto declarado na peça; escada recolocada pelo jogador usa rumo e metade, sem recompor vizinhança de cantos nesta etapa. As peças preservam Ender chest/cabeça/bandeira como pendentes, não como baú normal/caixa genérica. As camadas adicionais no atlas são seis (98.304 bytes na base RGBA, ~128 KiB com mips); isso não é medição de FPS.

Próximo passo: encaixar geração determinística e apoios/limites por seed, completar adereços e marcadores, testar navegação física ao navio; manter mundos antigos intactos e só migrar loot quando houver acesso jogável equivalente.

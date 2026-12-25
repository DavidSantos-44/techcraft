# Compoteira comum — etapa 1: estado nativo, dimensão e persistência

Porta as operações aprovadas das salas P para um carrier nativo
independente, sem restringir seed/raiz/dimensão. Reusa o solver de
preenchimento e extração; não altera ID do bloco/item, não adiciona
inventário inexistente. Somente níveis não zero ocupam registro.
Cada mundo mantém registros próprios; level 7 tem um conjunto de
ticks pendentes, apenas chunks no conjunto de simulação avançam.
A alteração do nível marca a célula editada e observa a alteração de
estado; quebra/substituição remove a identidade do registro.

CMP1 é um envelope DVXL condicional, externo a todos os anteriores,
com dimensões e posições ordenadas, nível e atraso verificados contra
bloco real em chunk editado. O leitor sem feature recusa o arquivo;
quando todas as compoteiras estão vazias, bytes legados são exatos.
Testa dois mundos na mesma posição, ciclo de 20 ticks, suspensão,
persistência, extração sem duplicar, adulterações com CRC correto,
adição de estado a compoteira natural e remoção. Não habilitado no
perfil main-consolidada. Ainda faltam App, relógio real da dimensão,
modelos e atlas fallback, integração dos funis native scheduler,
mineração, efeitos/comparador e teste normal ponta a ponta.

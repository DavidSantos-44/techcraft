# Perfil de coorte persistível — apenas teste

O envelope de bancada SPR2 envolve um SPR1 existente intacto (por dentro
dele continua o DVXL real). Não é versão de save do jogo. O descriptor
carrega a receita exata do provider regional, tile inicial e vizinho axial,
dez provas e contagens de escrita. Um SHA-256 canônico dos voxels (posição,
ID natural e ID proposto) identifica o terreno preparado, não o terreno
já editado pelo jogador.

Antes de gerar uma região, valida tamanho limitado, integridade, versão,
receita, identidade mundo/seed no SPR1, coordenadas e centro natural do spawn.
Após recomputar no worker de bancada exige o mesmo descriptor, inclusive
hash do conjunto de escritas, antes de aceitar qualquer chegada. Tile
desconhecido continua Pending; não há fallback para terreno natural.
O save interno pode preceder a primeira chegada do novo tile; slots já
persistidos ganham da geração recomposta.

Teste descarrega/reabre o payload DVXL real antes de visitar a região leste,
com as duas fontes iniciais retiradas e a drenagem em andamento. As 47
chegadas novas só são publicadas após recomputação/prova conjunta e a
identidade/época anterior não entra. Testa ainda recusa de versão, receita,
coordenada, contagem de provas, tamanho, truncamento, checksum, mundo/seed
coorte deslocada do spawn, checksum interno alterado com digest externo válido
e hash de footprint divergentes; SPR1/DVXL sem coorte não vira SPR2 sozinho.
Sem arquivos do usuário, nenhuma alteração no menu ou no save normal.
Testa codec em memória; o rename/interrupção do SPR1 permanece em seu gate
separado. Não afirma persistência elétrica, cache industrial, mapa contínuo
ou FPS.

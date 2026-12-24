# Kelp — checkpoint e transações da bancada headless

Continuação estrita das provas autorizadas 3b103b1 (processamento) e
305d02b (apoio/água), sem baixar nem reter recurso Java e sem reproduzir
arte, dados ou código original. Java 1.21.1: crescimento a 0,14 abaixo
da idade 25, cabeça aleatória 0..24, colocação em água amount8 ou queda,
crescimento também em água lateral, suporte conservador já auditado.
O RNG da bancada recebe draws explícitos; não é a sequência Java.

## Escopo e persistência

Não alocamos BlockId, ItemId ou versão DVXL definitivos. Os aliases
temporários de itens do núcleo QA anterior funcionam somente em
`experimental-kelp-core` sem render; os números não são reserva para
integração; comentários históricos de item.rs não concedem reserva. A tabela antiga State→BlockId foi removida: agora são códigos
semânticos de KLP1 (0..25 = Head(age), 26 = Body), sem significado no
registro de blocos. Não há V112/V113 ou outra versão nativa nova.

KLP1 é um checkpoint sintético, não um save do jogo: contém bytes DVXL
V16 **somente World** de água/apoio comum (canônicos), lista ordenada de
posições e códigos semânticos, CRC, versão própria 1 e limites de tamanho.
O leitor exige a seed prevista, dimensão Overworld, células residentes e
água-fonte real, cadeia/apoio coerentes, testemunhas de blocos explicitamente
permitidas e codificação canônica. Antes do decoder DVXL, verifica CRC
RLE/volume, no máximo 16 chunks e coordenadas limitadas, e cauda
canônica de mundo vazio (sem player/extras ou outras dimensões). Recusa
arquivo nativo como checkpoint, e o loader nativo recusa KLP1. Nada é
lido/escrito em worlds pessoais ou no pacote. Player, drop, inventário e
máquinas não são persistidos por KLP1; esses estados continuam sendo
tipos reais do core durante a prova de ações. Não alegamos integração
de App, render, scheduler, bonemeal, geração natural ou solver normal.

## Prova de ponta a ponta

- Plantio Survival debita 1 só após êxito; erro e Creative não debitam.
- 10 crescimentos, água lateral/queda convertida em fonte; checkpoint
  em pasta sintética e reabertura byte-exata com cabeça idade10.
- Colheita da segunda parte entrega 10 algas como drop real, sem
  duplicação; cabeça inferior refeita com draw6, água permanece.
  Segunda reabertura byte-exata. A origem inicial fica intacta.
- Inventário cheio devolve a sobra real, liberar slot coleta exatamente
  10. Shift-click de entrada/combustível, ticks de defumador, saída 10;
  dois carvões para dez operações (um rende oito no defumador). O
  alimento só consome no tick16 (1 fome, 0,6 saturação); nove restantes
  compactam em um bloco via grade. Receitas somente fixture local,
  XP sintético não é alegação de valor do Java original. A fixture inclui
  smoking e smelting: o loader anterior não aceita uma fonte só de
  smoking como peça útil isolada; não mudamos esse arquivo compartilhado.
- Negativas: versão/magic/CRC, seed, linha duplicada, célula fria,
  código semântico inválido, corpo/cabeça incoerentes, payload nativo
  corrompido, truncamento, limite e ID desconhecido tanto na escrita como
na leitura, expansão RLE de chunks demasiados e player oculto. Controle de rio/consumo default.

A bancada não é uma prévia visual. Próximo passo exige mapa compartilhado
de IDs/versões, integração autorizada de persistência nativa, modelo e
verificação de fluidos/relight; não promover por esta prova.

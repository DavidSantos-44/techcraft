# TechCraft: teste integrado do jogo-base

Extraia em pasta nova e abra `Iniciar-teste-integrado.cmd`. Use só os
mundos QA, sem importar saves originais. O atualizador está desligado.
Este pacote reúne as cenas da primeira prévia e das correções seguintes.
Não repita o que já aprovou.

## 1. Prioridade: os defeitos que você viu

- **QA rio encosta 1** e **2**: água contínua nos degraus e na costura entre chunks.
  Em **QA corrente na neve**, observe se a animação acompanha o leito.
  **QA Corrente empurra** contra **QA Água colocada** distingue o empurrão
  da corrente gerada da água parada. **QA Recuo interior** deve secar ao
  abrir; **QA Agua alimentada** mantém a corrente.
- **QA vila e apoios**: olhe postes, lanternas, poço e encontro do telhado
  com as paredes. Casas e profissões continuam. Procure blocos que não
  encostem no apoio ou atravessem a face de outro bloco.
- **QA Pinheiro alto**, **QA Selva gigante** e **QA Floresta escura**:
  compare alturas, copas e troncos 2×2 nas duas últimas.

## 2. Depois: as novas mecânicas

- **QA Gravidade de areia e cascalho**: quebre os apoios. Três areias
  assentam e os três cascalhos viram itens na tocha. A cena é
  descartável; um save com queda em voo não abre no executável antigo.
- **QA Pistão de 12 blocos**: até 12 movem; 13 ou obsidiana não. Não
  puxa ao recolher. **QA Redstone em sólidos** e **QA Fio sem relight**
  cobrem passagem de sinal e lampejo que não deve voltar.
- **QA contato da fogueira**: a acesa dói só ao pisar no topo, sem
  incendiar. A apagada e a área ao lado ficam seguras.
- **QA som do balde 1 / 2** e **QA audio nado 1 / 2**: água, lava,
  evaporação e caldeirão; entrada na água, braçada, mergulho e saída.
  Tentativa inválida do balde e carregar já submerso são silenciosos.
- **QA Dados do Minecraft**: duas tábuas verticais dão gravetos, e o
  `jogo.log` informa a origem dos dados locais. Nenhum arquivo do
  Minecraft foi incluído ou copiado para o pacote.

## 3. Por último: regressões rápidas, se ainda faltarem

- **QA Obsidiana na caverna**, **QA Baú duplo**, **QA Repetidor de
  redstone** e **QA Horta de abóbora** estão no mesmo menu.
- Em qualquer cena, F3/F11 e abrir/fechar inventário conferem o painel.
  A qualidade do preset não mudou. FPS final só vale medido no Acer.

Basta me dizer o nome da cena e o que falhou.

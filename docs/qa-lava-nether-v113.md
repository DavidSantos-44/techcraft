# Nether: sete níveis, persistência QA V113

Base exata `dot/qa-lava-nether-levels` (78b40702). Referência factual Java
1.21.1, SHA-1 cliente oficial 30c73b1c5da787909b2f73340419fdf13b9def88:
atraso base 10/30 ticks, busca de declive 4/2, perda 1/2. Nenhum recurso
Mojang incorporado. A auditoria adicional do cliente e mappings oficiais conferidos por SHA-1
em memória confirmou FlowingFluid.getOwnHeight: quantidade dividida por 9;
LavaFluid.Source.getAmount retorna 8. A altura nominal (8 − nível)/9 dos novos fluxos segue a referência;
não se declara paridade dos cantos, altura de colunas ou atraso variável.
A fonte legada conserva 0,875; o nominal Java é 8/9, ajuste isolado futuro.

- A feature `qa-nether-lava-save` não liga o solver por si. Só um Nether
  vazio marcado explicitamente pelo harness usa níveis 975–981.
  Fontes/queda preservam IDs existentes; Overworld/End e água intactos.
- V113 é um envelope externo com NLV1/NLVF e CRC, dimensão infernal,
  registros ordenados por posição (x/y/z e ID), contagem limitada.
  RLE interno projeta novos níveis para o primeiro fluxo legado;
  a leitura exige bijeção entre todos os placeholders no Nether marcado
  e registros. Legacy ambíguo, posição não residente, duplicata, ID
  bruto novo/futuro, dimensão errada ou envelope incompleto são recusados.
- Mesmo seco, o mundo preserva marca V113. Escrever versão anterior por
  cima de V113 é recusado; não há downgrade destrutivo nem migração
  automática. O writer sem a feature preserva saves comuns; decoder
  nativo impede IDs que cairiam no fallback ar da tabela.
- Ainda não há ativação na casca normal, launcher, updater ou preview.
  Prova headless da biblioteca real; render/GTX1650 e revisão da geometria
  do shader ainda pendentes.

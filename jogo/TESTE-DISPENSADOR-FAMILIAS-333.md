# QA: famílias ordinárias do dispensador, Java 1.21.1

Referência oficial verificada por SHA-1: cliente
`30c73b1c5da787909b2f73340419fdf13b9def88`, mapeamentos
`2244b6f072256667bcd9a73df124d6c58de77992`. Consulta em memória;
não foram incluídos recursos originais.

- 16 DyeItem e 16 Wool BlockItem: sem comportamento especial registrado,
  sem interface de projétil e sem registro no construtor/ancestrais.
  Lã branca já estava no catálogo; 31 IDs são novos.
- 19 discos existentes em 1.21.1 (13, cat, blocks, chirp, far, mall,
  mellohi, stal, strad, ward, 11, wait, pigstep, otherside, 5, relic,
  creator, creator_music_box, precipice): Item ordinário, sem registro
  especial. A disponibilidade segue a feature experimental-jukebox
  existente; outros IDs não são admitidos. Dispensador descarta, não
  insere no toca-discos.
- As 32 variantes locais de poção de beber têm registro correspondente
  em Potions 1.21.1. PotionItem tem comportamento específico: testa
  PotionContents contra WATER. Quando não é água, delega imediatamente
  ao DefaultDispenseItemBehavior, antes de consultar bloco/tag. As 31
  variantes não-água seguem essa rota. Água permanece retida: o ramo
  CONVERTABLE_TO_MUD não tem estado equivalente no motor. Splash/lingering
  são ProjectileItem com comportamento registrado e não viram ejeção
  genérica por aproximação.

Catálogo 252 anterior + 31 cores + 31 bebidas não-água + 19 discos = 333
na feature de jukebox; 314 na compilação sem a feature. A bancada App
usa todos os novos IDs nos seis sentidos, com pilha nomeada, quantidade
e posição/velocidade de ejeção intactas. Cada bebida não-água é testada
também com terra no alvo; água e todas as 32 arremessáveis locais
permanecem retidas. Seis pulsos pendentes cruzam save/reopen, incluindo
disco quando disponível. Sem mudança de formato, física, som, assets
ou atualizador.

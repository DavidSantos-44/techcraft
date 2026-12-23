# Bruxa — primeira candidata isolada (não integrada)
Referência de comportamento: instalação Java 1.21.1; manifesto oficial Mojang,
client JAR e client mappings conferidos por SHA-1. Nenhuma classe, imagem, som
ou arquivo da instalação é incluído. Dados pegos como evidência, lógica em Rust.
Para gerar a arena: `cargo run --example dot_qa_bruxa -- <pasta-nova>`.
Ela contém uma única bruxa com 26 pontos de vida, espada e balde de leite.
A instalação Java local deve ficar acessível ao cliente TechCraft para a folha
`entity/witch.png` (64×128) e voz; o atlas não inventa arte/voz quando ausentes.
Não abrir um mundo pessoal com esta candidata.

## Regras verificadas na referência
- Atributo de movimento 0,25; ataque à distância a cada 60 ticks, raio 10.
- Na escolha da poção: lentidão se distância horizontal >=8 sem lentidão;
  veneno se alvo >=8 HP sem veneno; fraqueza se distância <=3 sem fraqueza e
  sorteio <25%; dano instantâneo caso contrário.
- Beber: sorteios independentes e em ordem 15% água nos olhos (sem respiração),
  15% queimando/último dano de fogo (sem resistência), 5% se ferida, 50% se
  alvo além de 11 (sem velocidade). Contagem decrementada depois de comparar
  o timer, 32 ticks de uso; não arremessa durante bebida.
- Resistência da bruxa a dano mágico: 85%; dano instantâneo causado por ela
  própria não machuca a bruxa.
- Loot: pool de 1–3 rolls, quantidade 0–2, pó luminoso/açúcar/olho de aranha/
  frasco/pólvora peso 1 e graveto peso 2; segundo pool de redstone 4–8.
  Dados locais do jogador têm prioridade. Sem fonte local, fallback reimplementa
  só os pools sem Saque; não afirma sequência idêntica de RNG.
- 51 biomas oficiais têm entrada de witch (peso 5, grupo min=max 1).
  O spawn natural NÃO está habilitado: luz, cap, espaço, população, dificuldade,
  pântano/cabana e scheduler ainda precisam de critérios e teste.

## Continuação técnica: navegação, voo e arte da segunda candidata
- RangedAttackGoal: 5 ticks consecutivos com visão e distância² <= 100
  param a navegação; 60 ticks de intervalo mesmo se a bruxa estiver bebendo;
  perder visão no tick de arremesso adia a próxima tentativa. A rota emprega
  o A* residente já existente (orçamento próprio, sem abrir portas); não
  equivale ao pathfinder completo do Java.
- Trajetória: velocidade 0,75 bloco/tick, dispersão triangular verificada
  (0,0172275 × 8), gravidade 0,05 bloco/tick², drag 0,99 ar/0,8 água, avanço
  de 20 Hz. Impactos reutilizam raycasts e AABBs do motor, não o solver
  completo do ProjectileUtil; a margem de colisão, retorno ao dono e TTL
  ainda não estão calibrados. A poção ativa ao impacto respeita raio 4,
  critério vertical 2, efeito direto e descarte de duração <=20 ticks.
- Modelo: caixas extraídas como medidas/UVs oficiais (não código), 14 partes
  com hierarquia, inflação do casaco, braços cruzados, quatro níveis do
  chapéu, nariz e verruga; a bebida altera só nariz/verruga. A textura
  local 64×128 é dividida em duas camadas 64×64 sem cortar o chapéu, mantendo
  8192 texels no tamanho padrão. O item na mão ainda necessita da cadeia
  ItemDisplay/JSON original; não se afirma fidelidade visual na tela.
- Áudio: índice oficial de assets 1.21.1 confirma nomes entity/witch/ambient
  (5), drink (4), throw (3), hurt (3), death (3). Eventos separados e
  sem voz procedural quando o recurso local falta. Seleção/decodificação
  testada com tom sintético próprio, não com som redistribuído da Mojang.

- O V95/WCH1 guarda apenas registros de bruxas, incluindo origem RNG, saúde,
  pose/translação, efeito/fase e estado da bebida. Arquivo sem registros fica
  byte a byte igual ao formato anterior. V78 registra origem de poção de bruxa.
- Faltam: alvo de raid e cura de raiders; saque de equipamento/poção erguida e
  Saque; navegação completa e nado/fogo-último-dano; contato exato
  de ProjectileUtil; frasco em mão com transformações ItemDisplay
  do modelo local; teste visual/áudio e desempenho no Acer. O fato de as
  caixas e parâmetros de voo coincidirem com a referência não é aprovação
  visual, nem prova de 180 FPS.
- A prévia fica fora da main, atualizador desligado. Não é release.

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

## Continuação técnica
- O V95/WCH1 guarda apenas registros de bruxas, incluindo origem RNG, saúde,
  pose/translação, efeito/fase e estado da bebida. Arquivo sem registros fica
  byte a byte igual ao formato anterior. V78 registra origem de poção de bruxa.
- Faltam: alvo de raid e cura de raiders; saque de equipamento/poção erguida e
  Saque; navegação/RangedAttackGoal completo; nado/fogo-último-dano; arremesso
  com inaccuracy, contato e queda calibrados contra Java; animação da mão com
  o frasco, verruga e transformações hierárquicas do chapéu, sons de ferimento,
  morte, bebida e arremesso; desempenho no Acer. O modelo de caixas inicial e
  a física compartilhada do arremessável não são aprovação de fidelidade.
- A prévia fica fora da main, atualizador desligado. Não é release.

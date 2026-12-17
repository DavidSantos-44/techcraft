# Recompensa de shulker no cenário de QA

Golpe ou flecha do jogador que derruba a vida a zero entrega XP base 5,
mesmo quando não houver item. Com a tabela original da instalação
carregada em runtime, sem Saque a chance é 50% de cair um casco.
Sem instalação/tabela utilizável o fallback próprio usa os mesmos 50%.
O sorteio no TechCraft é por seed e marca, não usa a sequência aleatória
do Java. Um sentinela derrotado relido do save não tem segundo sorteio.
Itens no chão e XP usam os arquivos já existentes para esses objetos.

A curva linear do arquivo de dados também é convertida, mas a frente
não adiciona o encantamento jogável, morte ambiental ou caixa portátil.
Não ativa a cidade no terreno normal. Textura e nome têm fallback
próprio; nenhum arquivo de Minecraft faz parte desta entrega.

Validação a partir de jogo/:
- `cargo test --locked --features render,audio --lib shulker`
- Para validar a tabela original: definir TECHCRAFT_JAVA_REF como caminho
  do JAR 1.21.1 local; `cargo test --locked --lib shulker_audita_probabilidade_no_jar_local -- --ignored --nocapture`

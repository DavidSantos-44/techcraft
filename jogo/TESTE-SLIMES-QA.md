# Slime e cubo de magma — candidata QA isolada

Referência: manifesto, client JAR e client mappings Java 1.21.1 oficiais
conferidos por SHA-1. Sem classe, arte, som ou loot da Mojang incorporados.
Gerar mundo novo descartável: `cargo run --example dot_qa_slimes -- <pasta-nova>`.
A arena contém um slime e um cubo de magma grandes, sem spawn natural.

- Tamanho padrão 1, 2, 4 (hitbox 0,52 × tamanho; vida tamanho²; XP tamanho quando
  morto pelo jogador). O atributo Java de movimento é 0,2 + 0,1 × tamanho.
  A conversão para locomoção TechCraft usa o motor existente e não é medida
  de velocidade equivalente a Java.
- Slime pequeno sem dano, demais dano=tamanho. Cubo de magma dano=tamanho+2,
  armadura=3×tamanho (só dano físico). Contato exige AABB e linha de visão;
  não inventa raio de golpe no ar. Ainda não prova colisões/interações com golem
  ou solver completo de melee Java.
- Delay de salto Java 10–29 ticks, magma ×4, agressivo ÷3. O estado de salto
  avança a 20 Hz no solo; salto usa a gravidade/colisão existente,
  altura maior no magma. Squish visual é inicial e não calibrado.
- Ao morrer com tamanho >1, 2–4 filhos de tamanho metade; posições calculadas
  com largura do pai / 2, nas frações originais e Y+0,5. Sem slimeball do
  médio/grande, slimeball 0–2 no pequeno (ITEM794), creme de magma (ITEM479)
  25% 1 nos tamanhos >=2 sem Saque. A tabela local tem precedência; ramos
  exclusivos de sapo são inacessíveis enquanto sapos não existirem.
- V100 condicional, preserva V95 e arquivos sem mob; salva tamanho, vida,
  posição, velocidade, RNG, saltos e efeitos. Não distribui a instalação.
- Folhas originais locais entity/slime/slime.png e entity/slime/magmacube.png;
  modelo de caixas por folha (gel ainda exige passe translúcido apropriado),
  sem arte/som inventado se ausente. Não se afirma aprovação visual.
- Pendências: spawn natural (chunk de slime, lua/luz, altura e restrições de
  magma), variantes por comando, nado/lava, froglights, áudio de salto/dano,
  desdobramento translúcido e medidas reais no Acer. Não merge/release/main.

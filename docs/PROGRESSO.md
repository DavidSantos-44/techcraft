# Progresso do projeto voxel do David

## 2026-12-12 — Fase 1 (fundação) iniciada enquanto o David dormia

### O que foi feito
Projeto Cargo em `jogo/` (Rust, motor próprio, offline/singleplayer), com o
núcleo sem nenhuma dependência externa e a janela/GPU isolada atrás da
feature `render`:

- `block.rs` — registro de blocos orientado a dados (12 blocos placeholder:
  grama, terra, pedra, areia, tronco, folhas, tábuas, vidro, bedrock, água,
  pedregulho), cores vibrantes por face.
- `chunk.rs` / `world.rs` — chunks 16×16×128, acesso por coordenada de
  mundo incluindo coordenadas negativas.
- `generation.rs` — terreno determinístico por seed (value noise + fBm,
  colinas, praia/areia, água até o nível do mar, árvores que cruzam a
  borda do chunk, bedrock no fundo).
- `meshing.rs` — greedy meshing com descarte de faces ocultas (inclusive
  vidro/folhas encostados) e sombreamento direcional.
- `physics.rs` — jogador AABB 0,6×1,8, olho a 1,62, gravidade, pulo, voo,
  colisão resolvida eixo a eixo.
- `raycast.rs` — DDA voxel para quebrar/colocar bloco.
- `save.rs` — formato binário próprio versionado (magic `DVXL`, versão 1),
  RLE por chunk, CRC32, escrita atômica (tmp + rename).
- `render/mod.rs` — janela winit + wgpu (Vulkan/DX12), câmera em primeira
  pessoa, WASD/mouse, pular/voar, quebrar/colocar, escolher bloco 1–9,
  salvar/carregar com F5/F9, névoa e saturação como placeholder do visual
  Bedrock/Dungeons. Área inicial de 9×9 chunks.
- `README.md` em pt-BR com como compilar/rodar no Windows e controles.

Nenhum código ou asset da Mojang ou de mods foi copiado.

### O que foi verificado de verdade (nesta VM Linux)
- Rust instalado via rustup (perfil mínimo, toolchain stable) em
  `~/workspace/.rustup` e `~/workspace/.cargo`:
  `rustc 1.100.1`, `cargo 1.100.1`.
- `cargo test` — **7 testes passaram**: chunk/coordenadas negativas,
  geração determinística por seed, meshing de bloco único (6 faces,
  winding conferido), greedy fundindo plataforma 4×4 e vidro, raycast
  com normal e alcance, colisão (pouso, parede, pulo) e save/load
  round-trip com detecção de corrupção por checksum.
- `cargo run --release` (sem janela) — 25 chunks gerados,
  3.601 quads após o meshing greedy.
- `cargo build --release --features render` — **compilou** nesta VM
  (winit 0.30.13, wgpu 22.1.0), binário Linux de 6,6 MB.

### Limitações / o que NÃO foi verificado
- **Não foi testado no PC do David.** A janela nunca abriu: esta VM não tem
  tela/GPU para rodar o jogo. Compilar aqui não garante que abre e roda bem
  no Windows/GTX 1650 dele — isso só ele testando com
  `cargo run --release --features render` (ver `jogo/README.md`).
- Visual é placeholder: cor sólida por face, sem textura, sem sombra,
  sem céu de verdade. O shader Bedrock/Dungeons é fase posterior.
- Editar um bloco refaz a mesh dos 81 chunks inteiros. Funciona, mas o
  remesh só do chunk editado + vizinhos é otimização pendente.
- Mundo é uma área fixa de 9×9 chunks ao redor da origem; ainda não há
  carregamento infinito conforme anda, cavernas, minérios, iluminação
  por bloco, inventário, mobs, crafting ou tech.
- Água é só bloco translúcido parado: sem natação, fluxo ou transparência
  de verdade na renderização (desenha opaca).
- Altura do mundo é 128 por enquanto (decisão de orçamento; revisar quando
  cavernas/dimensões entrarem).

### Próximos passos sugeridos
1. David testar no Windows e reportar: abriu? FPS? mouse/teclas ok?
   Qualquer erro de compilação, mandar o texto do erro.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo, como
   combinado — isso não bloqueia a fundação.
3. Fase 2: chunks infinitos ao redor do jogador com geração/meshing em
   threads separadas, remesh por chunk, cavernas e minérios, iluminação
   simples por bloco, texturas próprias.

## 2026-12-12 (madrugada) — Base etapa 2: streaming, remesh localizado, luz e HUD

David pediu para continuar enquanto dormia, com atualizações durante a
noite (celular no silencioso). Sem inventário/mobs/tech nesta rodada.

### O que foi feito
- `streaming.rs` (novo) — mundo em streaming ao redor do jogador, no lugar
  da área fixa 9×9: raio configurável (padrão 6 = 13×13 chunks, teclas
  +/− entre 2 e 10), fila ordenada do mais perto para o mais longe,
  orçamento de 2 chunks gerados por frame, descarga além de raio+margem
  (histerese de 1 chunk). Chunk editado nunca é apagado ao sair do raio:
  fica guardado no mundo, volta intacto e vai para o save. Geração/meshing
  em threads ficou para depois — por enquanto a fila com orçamento dilui o
  custo na thread principal (documentado no módulo).
- Remesh localizado — buffers de GPU por chunk; quebrar/colocar bloco só
  refaz o chunk editado e os vizinhos de borda (`affected_chunks`: 1 no
  meio, 2 na borda, 4 no canto), com orçamento de 3 remesh/frame. Chunk
  novo carregado também pede remesh dos vizinhos (face/AO da borda).
- `meshing.rs` — ambient occlusion por vértice (padrão de AO na chave do
  greedy, diagonal do quad virada quando o AO pede) e passe translúcido
  separado: água (alpha 0,65) e vidro (0,35) desenham depois dos opacos,
  com blend e sem escrever profundidade, ordenados por chunk do mais
  longe para o mais perto. `BlockDef` ganhou campo `alpha`.
- `sky.rs` (novo) — ciclo dia/noite (dia de 10 min, tecla T pausa): cor do
  céu e da névoa interpoladas por hora (amanhecer dourado, noite azulada),
  luz do mundo tingida junto. Névoa termina antes da borda do raio ativo.
- `hud.rs` (novo) — mira no centro e hotbar de 9 slots com a cor do bloco
  e destaque no selecionado (1–9). Sem texto/fonte ainda.
- `save.rs` — o save agora grava só os chunks editados + seed (o terreno a
  seed recria via streaming), então explorar não incha mais o arquivo.
  Save antigo da Fase 1 continua carregando (chunks entram como editados).
- `README.md` atualizado (controles novos, arquitetura, limitações).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test` — **14 testes passaram** (7 antigos + 7 novos em
  `tests/base2.rs`): streaming respeita orçamento e carrega do mais perto,
  descarga com histerese, chunk editado preservado fora do raio e na
  volta, remesh localizado (meio/borda/canto/coordenada negativa), AO
  escurece canto e não escurece face livre, água/vidro no passe
  translúcido, ciclo dia/noite (cores, avanço, pausa) e HUD (mira
  centrada, hotbar, destaque anda com a seleção).
- `cargo build --release --features render` — **compilou** nesta VM,
  binário Linux de 6,6 MB.
- `cargo run --release` (sem janela) — 25 chunks, 6.236 quads. Subiu dos
  3.601 da Fase 1 porque o AO quebra parte da fusão greedy e a água agora
  tem passe próprio; continua trivial para a GPU.

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Compilar aqui não garante que abre e roda bem no Windows/GTX 1650 do
  David — o teste dele com `cargo run --release --features render`
  continua sendo o próximo passo que destrava tudo.
- Geração/meshing na thread principal com orçamento por frame; se voando
  rápido aparecer engasgo, o passo seguinte é threads atrás da mesma fila.
- Translúcido ordenado por chunk, não por face: vidro/água sobrepostos
  dentro do mesmo chunk podem desenhar na ordem errada em alguns ângulos.
- HUD sem texto: slot mostra a cor do bloco, sem nome/número.
- Sem cavernas, minérios, iluminação por bloco (tocha), inventário, mobs,
  crafting ou tech ainda. Altura do mundo segue 128.

### Próximos passos sugeridos
1. David testar no Windows: abriu? FPS andando/voando com o streaming?
   O ciclo dia/noite e a hotbar aparecem? Erro de compilação, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Fase 2 do mundo: cavernas e minérios, iluminação por bloco, texturas
   próprias; threads de geração/meshing se o orçamento não bastar.

## 2026-12-12 (madrugada) — Base etapa 3: subsolo, luz por bloco, texturas, threads

David pediu para continuar enquanto dormia, com atualizações durante a
noite (celular no silencioso). Sem inventário/mobs/tech nesta rodada.

### O que foi feito
- **Subsolo** (`generation.rs`, blocos novos em `block.rs` IDs 12–22):
  cavernas determinísticas por ruído 3D amostrado em grade grossa a cada
  4 blocos e interpolado (túneis "spaghetti" + cavernas amplas em
  profundidade, sem furar a superfície), minérios em veios de 1–5 blocos
  por profundidade (carvão, cobre, ferro, ouro, lápis, redstone,
  diamante — ouro/diamante mais comuns quanto mais fundo), ardósia
  profunda abaixo de y≈10 com transição irregular, bolsões de
  cascalho/terra, lava em fundo de caverna (y≤3) e bedrock irregular em
  y=1. Tudo por hash de posição de mundo: caverna/veio cruzam a borda do
  chunk sem costura.
- **Luz por bloco** (`light.rs` novo; arrays de luz céu/bloco no chunk):
  modelo 0–15 igual ao do Minecraft — céu 15 em coluna aberta caindo
  reto, propagação BFS perdendo 1 por bloco (2 em água/folhas), tocha
  emite 14 e lava 15 (blocos placeholder novos; tocha entrou na hotbar
  no lugar das folhas). Atualização localizada ao colocar/quebrar e ao
  chunk carregar, em **duas fases** (primeiro só sementes de fora do
  conjunto afetado, depois com vizinhos atualizados) — sem isso, apagar
  uma tocha na borda deixava luz fantasma, bug que o teste pegou e a
  correção resolveu. A luz vai no vértice e entra na chave do greedy; o
  shader combina céu × hora do dia com luz de bloco quente, então tocha
  continua acesa de noite sem remesh.
- **Threads de geração** (`jobs.rs` novo + streaming assíncrono):
  pool de threads (núcleos/3, teto 4 — no Ryzen 5600H são 4) gera chunks
  em paralelo; a thread principal só planeja pedidos (`Streamer::plan`),
  insere prontos com orçamento de 4/frame e sobe mesh. Pedido que ficou
  para trás é cancelado e o resultado descartado; chunk editado guardado
  ativa na hora sem gerar. Meshing continua na principal com orçamento
  (precisa ler vizinhos; snapshot é otimização posterior se pesar).
- **Frustum culling** (`math.rs`: matrizes + `Frustum`): chunk fora do
  campo de visão não desenha, nos passes opaco e translúcido.
- **Texturas procedurais próprias** (`texture.rs` novo): 24 tiles 16×16
  desenhados por código (grama com faixa lateral, casca/anéis de tronco,
  tábuas com prego, vidro com reflexo, veios de minério, chama da tocha,
  bolhas de lava...), mipmaps gerados em CPU, texture array na GPU com
  UV repetindo por bloco — greedy funde sem esticar textura e sem
  vazamento entre tiles. Nenhum asset de terceiros.
- `README.md` atualizado (estado, hotbar com tocha, arquitetura, limites).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **22 testes passaram** (14 antigos + 8 novos em
  `tests/base3.rs`): subsolo em 49 chunks (caverna não fura superfície,
  todos os minérios aparecem, carvão ≫ diamante, diamante só y≤14, ouro
  só y≤18, sem pedra comum em y≤8, ardósia/cascalho/lava presentes,
  determinístico por seed), luz (céu aberto 15, tocha 14→13→9, teto
  escurece, caixa fechada 0, apagar tocha apaga, luz atravessa borda e
  apagar na borda não deixa fantasma), brilho de face à noite mantém
  tocha, atlas determinístico/mips/alpha de vidro e tocha, frustum
  descarta atrás/lado/além do far e vira com a câmera, threads entregam
  chunk idêntico ao síncrono, streaming assíncrono planeja/cancela/ativa
  editado sem gerar.
- `cargo build --release --features render` — **compilou** nesta VM,
  binário Linux de 6,7 MB, sem warnings no `cargo check`.
- `cargo run --release` (sem janela) — 25 chunks, 21.227 quads (subiu dos
  6.236: faces de caverna subterrânea + luz na chave do greedy quebrando
  parte da fusão; ~850 quads/chunk continua trivial para a GTX 1650),
  processo inteiro em ~0,2 s nesta VM.

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Compilar aqui não garante que abre e roda bem no Windows/GTX 1650 do
  David — o teste dele com `cargo run --release --features render`
  continua sendo o passo que destrava tudo. Textura, luz e culling só
  foram verificados por teste de lógica, não visualmente.
- Faces de caverna subterrânea entram na mesh mesmo invisíveis da
  superfície (sem occlusion culling por seção ainda); frustum culling
  ajuda só fora da tela. Se o FPS no PC dele pedir, esse é o próximo
  corte de performance.
- Luz é por face (célula em frente), não suavizada por vértice; borda de
  chunk vizinho não carregado não semeia luz até ele carregar (aí os
  dois lados recalculam).
- Tocha ainda é cubo com textura de tocha (sem forma 3D fina nem apoio
  em parede); lava parada, sem fluxo/dano/natação.
- Meshing na thread principal com orçamento; geração já é paralela.
- Altura do mundo segue 128; sem inventário/mobs/crafting/tech ainda.

### Próximos passos sugeridos
1. David testar no Windows: abriu? FPS com streaming/threads? Textura,
   caverna, tocha à noite e hotbar aparecem? Erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Survival base: inventário/hotbar de verdade, quebrar com tempo e
   ferramenta, drops, vida/fome — ou occlusion culling se o FPS pedir.

## 2026-12-12 (madrugada) — Núcleo de survival: inventário, crafting, vida/fome

David dormindo, atualizações durante a noite (celular no silencioso).
Lógica primeiro, UI simples sobre ela; nada de mobs/tech nesta rodada.

### O que foi feito
- **Itens e inventário** (`item.rs` novo): registro orientado a dados
  (item de bloco, material, ferramenta com tier/velocidade/durabilidade,
  comida), pilhas com limite (64; ferramenta não empilha), inventário de
  36 slots (hotbar 9 + principal 27), lógica pura de clique no modelo
  clássico (pegar, largar, metade/1 com botão direito, fundir, trocar) e
  coleta que funde com pilhas iguais antes de ocupar slot vazio.
- **Drops no mundo** (`drops.rs` novo): item quebrado cai como cubinho
  girando/flutuando (mesmo pipeline do mundo, buffer dinâmico), pousa no
  bloco sólido, expira em 5 min e é coletado ao encostar — parcial se o
  inventário estiver quase cheio. Q larga item da mão (Shift+Q a pilha).
- **Quebrar com tempo e ferramenta** (`block.rs` ganhou dureza, ferramenta
  certa, tier mínimo e drop por bloco; `survival.rs` novo): tempo no
  modelo clássico (dureza×1,5÷velocidade; ×5 sem colher), minério exige
  tier (carvão madeira, cobre/ferro/lápis pedra, ouro/redstone/diamante
  ferro), pedra vira pedregulho, grama vira terra, vidro não dropa,
  folhas têm 2% de maçã, durabilidade gasta e a ferramenta quebra.
  Colocar bloco consome do inventário no survival; **G** alterna
  criativo (voo com F, paleta de blocos no slot vazio, quebra instantânea
  com respiro, sem fome/dano). Barra de progresso de quebra no HUD.
- **Crafting** (`crafting.rs` novo): receitas orientadas a dados com e
  sem forma, busca por grade com aparo de bordas e espelhamento, grade
  que consome/produz sem tocar em nada se não casar. Receitas: tábuas,
  gravetos, bancada, tochas, fornalha e ferramentas de madeira/pedra/
  ferro. UI simples: **E** abre inventário + grade 2x2, botão direito na
  bancada (bloco novo, com textura procedural própria, idem fornalha)
  abre 3x3; clique na saída produz para o cursor, botão direito produz
  direto para o inventário; fechar devolve grade/cursor (sobra cai no chão).
- **Vida/fome/dano** (`survival.rs`): vida e fome 0–20, saturação e
  exaustão por atividade (andar/correr com Ctrl/pular/quebrar),
  regeneração com fome ≥18, fome zero drena até 1 de vida, dano de queda
  a partir de ~3,5 blocos, comer maçã/pão (botão direito mirando o ar ou
  R), morte dropa tudo e respawna no spawn. Corações e coxinhas no HUD
  (ícones em pixel desenhados por código, com meio coração), quantidade
  na pilha com fonte 3x5 própria e barra de durabilidade no slot.
- **Persistência** (`save.rs` v2): save grava chunks editados + jogador
  (modo, vida/fome/saturação, posição/olhar, spawn, inventário com
  durabilidade). Save v1 antigo carrega com jogador padrão (migração
  testada montando um v1 na mão). F5/F9 usam o formato novo.
- Raycast agora mira tocha (não sólida) para poder recuperar; tocha só
  coloca com apoio embaixo por enquanto.

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **31 testes passaram** (22 antigos + 9 novos em
  `tests/survival.rs`): inventário funde/respeita limite/devolve sobra,
  clique pega/larga/metade/funde/troca, tempo de quebra por ferramenta e
  tier de drop de cada minério, quebra progressiva com troca de alvo,
  durabilidade até quebrar, crafting (tábuas/gravetos/bancada/tochas no
  2x2, picareta e fornalha só no 3x3, machado espelhado, grade errada não
  consome), vida/fome/exaustão/comer/regeneração/queda/morte/criativo sem
  dano, drop cai/pousa/coleta parcial/expira, HUD e layout/clique da tela
  de inventário, save v2 com jogador e migração de save v1.
- `cargo build --release --features render` — **compilou** nesta VM,
  binário Linux de 6,8 MB, sem warnings no `cargo check --features render`.
- `cargo run --release` (sem janela) — núcleo OK, 25 chunks, 21.227 quads
  (igual à etapa 3; survival não custa nada no meshing).

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Inventário, crafting, HUD e drops só foram verificados por teste de
  lógica e compilação — o teste do David no Windows
  (`cargo run --release --features render`) continua destravando tudo.
  O jogo agora abre em survival de mãos vazias; G vai para o criativo.
- Fornalha ainda não funde: barra de ferro/cobre/ouro existe como item e
  receita de ferramenta, mas sem fonte no survival até a fundição entrar
  (picareta de ferro, e portanto diamante/ouro/redstone, espera isso).
- Tocha é cubo, só apoia em cima de bloco; folhas sem muda (só maçã 2%);
  sem animação de comer/quebrar além da barra; sem som.
- Sem mobs, agricultura, redstone, encantamento ou tech ainda.
- Altura do mundo segue 128; meshing na thread principal com orçamento.

### Próximos passos sugeridos
1. David testar no Windows: abriu? Survival jogável (soquear tronco →
   tábuas → bancada → picareta → pedra)? E/G/Q/R e a tela de inventário
   respondem? FPS? Erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Fundição na fornalha (destrava ferro/diamante) e/ou mobs simples e
   agricultura — ou occlusion culling se o FPS no PC dele pedir.

## 2026-12-12 (madrugada) — Progressão: fornalha, XP, mobs e agricultura

David dormindo, atualizações durante a noite (celular no silencioso).
Objetivo da rodada: fechar o ciclo inicial de progressão e dar vida ao
mundo. Agricultura coube e entrou também.

### O que foi feito
- **Fornalha de verdade** (`furnace.rs` novo): combustível com tempo de
  queima no modelo clássico (carvão/carvão vegetal 80 s = 8 itens,
  tronco/tábuas 15 s, graveto/muda 5 s), 10 s por item, progresso que
  regride sem fogo, saída cheia trava sem gastar combustível. Receitas:
  ferro/cobre/ouro bruto → barra, areia → vidro, pedregulho → pedra,
  pedra → pedra lisa (bloco novo), tronco → carvão vegetal (item novo,
  também faz tocha), porco cru → assado. UI própria coerente com a de
  crafting (entrada/combustível/saída com regra de aceitação, chama e
  seta de progresso), fornalha funde com a tela fechada, quebrar dropa
  conteúdo + XP guardado. Minérios já dropavam item bruto; agora o ciclo
  fecha: picareta de ferro (e diamante/ouro/redstone) destravou.
- **Experiência** (`experience.rs` novo + orbes em `drops.rs`): curva
  clássica de níveis, orbes que voam até o jogador de minério de gema
  (carvão/lápis/redstone/diamante, sorteio por hash da posição),
  fundição (XP guardado sai ao retirar o resultado) e mobs; barra verde
  e número do nível no HUD; morte dropa até 100 de XP em orbes com
  atraso de coleta; XP persiste no save.
- **Mobs** (`mobs.rs` novo, orientado a dados): porco passivo diurno
  (passeia, pasta de cabeça baixa, dropa porco cru + XP) e zumbi hostil
  noturno (persegue a até 20 blocos, bate 3 com cooldown de 1 s e
  knockback, queima sob céu aberto de dia, dropa carne podre + 5 XP).
  IA leve: decisão por temporizador, sem pathfinding (pula degrau de 1
  bloco), colisão AABB eixo a eixo, spawn em anel de 18–36 blocos por
  distância/luz (porco de dia sobre grama, zumbi no escuro), despawn
  além de 64, tetos de 8 passivos/12 hostis. Combate do jogador no
  clique esquerdo mirando no mob (raio contra AABB, mob tem prioridade
  sobre o bloco atrás; dano por arma — mão 1, espada de ferro 6, machado
  7/9 — gasta durabilidade). Modelos de caixas desenhados por código com
  texturas procedurais novas (porco com focinho/orelha, zumbi de camisa),
  perna balançando, piscada vermelha ao apanhar, luz do mundo amostrada
  por entidade. Criativo não atrai nem apanha.
- **Agricultura mínima** (`farming.rs` novo): enxadas de madeira/pedra/
  ferro (receitas novas), botão direito ara grama/terra, sementes (caem
  de bloco de grama, 15%) plantam em terra arada, trigo em 4 estágios
  cresce por random tick com luz ≥ 9, colheita madura dá trigo + 1–3
  sementes, pão de 3 trigos. Folhas dropam muda (5%) além da maçã; muda
  plantada em terra/grama vira árvore pelo random tick. Planta que perde
  o apoio cai como item.
- **Save v3**: XP do jogador + fornalhas (posição, slots, queima,
  progresso, XP guardado). Saves v1 e v2 continuam carregando (migração
  testada montando v1/v2 na mão). Mobs/drops/orbes não persistem.
- Texturas procedurais novas: pedra lisa, terra arada, trigo por estágio,
  muda, porco/focinho, pele/camisa/calça do zumbi, orbe de XP (42 tiles).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **37 testes passaram** (31 antigos + 6 novos em
  `tests/progressao.rs`): receitas/combustível/progresso da fornalha
  (fundir 3 ferros com 1 carvão, sem fogo regride, saída cheia não gasta
  combustível, tronco→carvão vegetal→tocha), curva de XP e orbes
  (voa e coleta, longe pousa, divisão soma o total, XP de minério por
  tier), IA de mobs em mundo plano de laboratório (porco passeia sem
  atacar, zumbi persegue/bate com cooldown/knockback, criativo não
  atrai, zumbi queima de dia até morrer, despawn, raio de combate acerta
  o da frente, spawn dia/noite e tetos), agricultura (arar/plantar,
  trigo amadurece com luz, colheita, pão/enxada, muda vira árvore),
  layout/clique da tela da fornalha e save v3 com XP/fornalha continuando
  a fundir após carregar + migração de v2.
- `cargo build --release --features render` — **compilou** nesta VM,
  binário Linux de 6,9 MB, sem warnings.
- `cargo run --release` (sem janela) — núcleo OK, 25 chunks, 21.227 quads.

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Fornalha, XP, mobs e agricultura só foram verificados por teste de
  lógica e compilação — o teste do David no Windows
  (`cargo run --release --features render`) continua destravando tudo,
  inclusive se o porco/zumbi aparecem e se a UI da fornalha clica certo.
- Mobs são só porco e zumbi, sem pathfinding (podem travar em parede ou
  cair em buraco), sem som, sem reprodução; zumbi só spawna na superfície
  à noite/no escuro, ainda não em caverna. Carne podre não dá fome de
  verdade (sem efeito de status ainda).
- Agricultura sem hidratação nem pisoteio da terra arada; sementes caem
  de bloco de grama porque ainda não há grama alta; trigo em 4 estágios
  (o clássico tem 8). Fornalha acesa não emite luz no mundo ainda.
- Altura do mundo segue 128; meshing na thread principal com orçamento;
  occlusion culling por seção continua pendente se o FPS pedir.

### Próximos passos sugeridos
1. David testar no Windows: abriu? Ciclo tronco → bancada → picareta →
   pedra/carvão → fornalha → ferro funciona? Porco de dia e zumbi de
   noite aparecem? FPS? Erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Próxima camada do base: cama/dormir para pular a noite, baú, escada/
   laje/porta, ou redstone simples — ou occlusion culling se o FPS pedir.

## 2026-12-12 (madrugada) — Construção/armazenamento + redstone básico

### O que foi feito
- **Formas de bloco de verdade**: `shape_boxes` em `block.rs` (caixas
  locais 0..1) alimenta colisão e meshing; blocos não-cubo saem do
  greedy e ganham passe de forma especial no `meshing.rs` (faces por
  caixa, luz da própria célula, sem AO). Estados novos são **variantes
  de ID de bloco** (cama pé/cabeça × direção, porta aberta/fechada ×
  direção, laje embaixo/em cima/dupla, escada × direção, fio 0–15,
  lâmpada acesa/apagada, pistão recolhido/estendido/cabeça), então
  persistem no chunk/save sem formato novo. Jogador e mobs ganharam
  **auto-step de até 0,6** (sobe laje/escada andando; bloco inteiro
  continua exigindo pulo).
- **Baú** (`storage.rs`): 27 slots, UI coerente com inventário/fornalha,
  clique esquerdo/direito e **shift-clique** nos dois sentidos (o que
  não cabe fica, nada some), conteúdo persiste no save v4 e dropa ao
  quebrar. **Baú duplo não foi feito** (vizinhos ficam separados) —
  fundir complica quebrar/save/UI; documentado como próximo passo.
- **Cama + ovelha**: receita 3 lã + 3 tábuas; ovelha é o novo passivo
  diurno (dropa lã + carneiro cru/assado na fornalha) para a lã existir.
  Colocar ocupa 2 células na direção do olhar; dormir só à noite e sem
  monstro a até 8 blocos, pula para a manhã e define o spawn; cama
  quebrada = respawn volta ao spawn do mundo com aviso.
- **Porta de madeira**: receita clássica (6 tábuas → 3), 2 de altura,
  clique abre/fecha as duas metades, colisão pelo estado (painel fino;
  aberta encosta na lateral — dobradiça simplificada, sem porta de ferro
  ainda; pistão/redstone não abrem porta nesta fase).
- **Laje e escada** de madeira/pedra: laje embaixo/em cima pela
  face/altura do clique e funde em dupla ao clicar na metade que falta;
  escada na direção do olhar, só a de baixo (sem de cabeça para baixo
  nem canto ainda).
- **Redstone básico contido** (`redstone.rs`): pó colocável com sinal
  0–15 caindo 1 por bloco (inclui degrau de 1 para cima/baixo), brilho
  do fio proporcional à força; fontes: tocha de redstone (constante,
  ainda **não inverte**), alavanca e botão de pedra (1 s, temporizador
  persiste no save); saídas: lâmpada (emite 15 acesa; receita com vidro
  + 4 pós até existir glowstone) e **pistão simples** (empurra 1 bloco
  sólido comum, recolhe sem puxar, bloqueado por bedrock/baú/fornalha/
  outro pistão). Atualização **localizada com fila e orçamento por
  tick** (padrão 1024 posições/tick), convergência garantida porque o
  sinal só decai a partir das fontes — sem loop infinito. Sem
  repetidor/comparador/observador e sem energia forte/fraca em bloco.
- **Save v4**: seção de baús + temporizadores de botão; migração de
  v1/v2/v3 testada. Texturas procedurais novas (baú, lã, cama, porta,
  fio, tocha de redstone, alavanca, botão, lâmpada, pistão, cara da
  ovelha) — nenhum asset de terceiros.

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **45/45 passaram** (37 anteriores + 8 novos
  em `tests/construcao.rs`: baú clique/shift/cheio/UI/receita; cama
  colocar/dormir de dia-noite-com-monstro/spawn; porta colocar/abrir/
  colisão atravessando fechada vs aberta; laje colocação/fusão e
  auto-step em laje e escada com jogador simulado; redstone propagação
  15→0 com queda, lâmpada perto/longe, tocha fonte, botão expira,
  pistão empurra/recolhe/bloqueado, orçamento por tick drena sem loop;
  save v4 baús/botões/estado de fio + migração v3).
- `cargo build --release --features render` — **compilou**, binário
  Linux de 7,0 MB, sem warnings.
- `cargo run --release` (sem janela) — núcleo OK, 25 chunks, 21.227 quads.

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Baú, cama, porta, laje/escada e redstone só foram verificados por
  teste de lógica e compilação — o teste do David no Windows
  (`cargo run --release --features render`) continua destravando tudo.
- Baú duplo não existe; escada só de baixo e sem canto; dobradiça da
  porta simplificada (abre sempre para o mesmo lado); alavanca/botão/
  tocha só no chão (sem parede/teto); fio não sobe parede além do degrau
  de 1; pistão sem grude e empurra só 1 bloco comum; ovelha sem tosquia/
  cores/reprodução. Altura do mundo segue 128.

### Próximos passos sugeridos
1. David testar no Windows: abrir, construir uma casinha (porta, cama,
   baú, laje/escada), dormir, ligar uma lâmpada com alavanca e empurrar
   um bloco com pistão. FPS? Erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Próxima camada: baú duplo, repetidor + tocha inversora, ou começo da
   tech unificada (energia/conduíte únicos) — ou occlusion culling se o
   FPS pedir.

## 2026-12-12 (madrugada) — Performance/visual: meshing em threads, occlusion, presets, sombra, F3

David dormindo, atualizações durante a noite (celular no silencioso).
Rodada só de performance/visual, sem conteúdo novo de gameplay.

### O que foi feito
- **Meshing em threads** (`jobs::MeshPool`, 3 threads; geração também
  ficou com 3): a thread principal copia um `ChunkSnapshot` com borda
  de 1 bloco (blocos + luz, 18×128×18) e a thread de trabalho gera a
  mesh por seção + conectividade. Edição durante o trabalho sobe a
  versão do chunk e o resultado obsoleto é descartado ao chegar
  (cancelamento por sequência); chunk descarregado idem. Upload para a
  GPU com orçamento por frame do preset (Leve 2, Bonito 4, Ultra 6
  chunks/frame) e teto de trabalhos em voo (6/8/12). Remesh localizado
  preservado (chunk editado + vizinhos). Resultado da thread é
  **idêntico** ao meshing síncrono (teste compara vértice a vértice).
- **Buffers por seção + occlusion culling** (`occlusion.rs` novo):
  cada chunk vira 8 seções de 16³ com buffer próprio; conectividade
  por seção (quais faces ligam por ar/não-opaco, flood fill na thread
  de meshing) alimenta uma BFS a partir da seção da câmera — seção
  subterrânea selada não desenha mesmo dentro do frustum. Conservador:
  seção da câmera sempre desenha, seção sem dado entra como totalmente
  conectada, BFS ignora o frustum (túnel pode sair e voltar), vidro/
  água/folhas contam como passagem. Frustum culling agora é por seção.
  Desligável pelo preset (todos os presets ligam; é ganho puro).
- **Presets gráficos Leve/Bonito/Ultra** (`perf.rs` novo, tecla **P**,
  padrão **Bonito** para a GTX 1650): raio de chunks (4/6/8), névoa,
  saturação, anisotropia do atlas (1/4/8), orçamentos de meshing/upload
  e **sombra do sol com shadow map de verdade** (Leve desligada,
  Bonito 1024 cobrindo 64 blocos, Ultra 2048/96), PCF 3x3 no shader,
  bias por inclinação, centro encaixado na grade de texels para não
  tremer, desligada à noite; a sombra só morde a luz do céu (tocha
  continua acesa). Trocar de preset não pede remesh; +/- continua
  ajustando o raio por cima do preset.
- **Tela de debug F3** (tecla F3): FPS, tempo de frame e pior frame,
  chunks carregados/pendentes/desenhados, seções desenhadas/total,
  quads desenhados, fila e trabalhos de meshing em voo, posição/chunk,
  bioma heurístico (sem sistema de biomas ainda: superfície + luz do
  céu), seed, preset/raio/sombra/hora. Fonte bitmap 3x5 própria
  (A–Z, dígitos, pontuação) desenhada por código no HUD.
- **Benchmark headless** (`src/bin/bench.rs`):
  `cargo run --release --bin bench -- [seed] [raio] [repetições]` mede
  geração + snapshot/meshing/conectividade de área fixa, sem janela/GPU.
  `default-run` no Cargo.toml para `cargo run` continuar abrindo o jogo.
- Shaders WGSL movidos para `shaders.rs` no núcleo e **validados por
  teste com naga** (parse + validação de tipos) sem GPU — erro de
  shader não espera mais a janela abrir para aparecer.

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **52/52 passaram** (45 anteriores + 7 novos
  em `tests/perf_visual.rs`: snapshot/thread idênticos ao síncrono,
  conectividade selada/aberta/túnel, occlusion conservador em mundo
  plano + sem-dado + câmera fora do ativo, presets e medidor de FPS,
  linhas do F3 e fonte, direção do sol e matriz da luz com encaixe de
  texel estável, shaders WGSL validados com naga). Dois bugs reais
  foram pegos e corrigidos pelos testes novos: encaixe de texel
  ancorado no olho (nunca encaixava) e expansão da seção da câmera
  ignorando a conectividade (desenhava o subsolo selado adjacente).
- `cargo build --release --features render` — **compilou**, binário
  Linux de 7,0 MB, sem warnings.
- `cargo run --release` (sem janela) — núcleo OK, 25 chunks, 21.227 quads.
- `cargo run --release --bin bench` — 81 chunks (raio 4), 55.942 quads
  por seção (691/chunk); melhor de 3: geração 267 ms (3,30 ms/chunk),
  snapshot+meshing+conectividade 360 ms (4,44 ms/chunk) nesta VM de
  poucos núcleos — no Ryzen do David, com 3 threads de meshing, o custo
  por frame é o orçamento de upload, não o meshing inteiro.

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Sombra, presets, F3 e occlusion só foram verificados por teste de
  lógica, compilação e validação WGSL — **sombra não validada
  visualmente** (acne, peter-panning, força e visual geral só o teste
  do David no Windows diz). O teste dele com
  `cargo run --release --features render` continua destravando tudo;
  agora vale apertar **P** (presets) e **F3** (debug) e reportar FPS
  em cada preset.
- Copiar o snapshot ainda é custo da thread principal (limitado pelo
  teto em voo); se voando rápido engasgar, o próximo passo é snapshot
  por faixas de borda em vez da cópia densa.
- Occlusion é conservador: seção alcançável por túnel desenha mesmo
  atrás de parede fina; translúcido ordenado por seção, não por face.
- Entidades (mobs/drops) não projetam sombra; bioma do F3 é heurístico.
- Altura do mundo segue 128; sem tech ainda.

### Próximos passos sugeridos
1. David testar no Windows: abrir, andar/voar, apertar P nos três
   presets e F3, e reportar FPS/frame de cada um + se a sombra aparece
   sem acne. Erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Próxima camada: baú duplo, repetidor + tocha inversora, ou começo
   da tech unificada (energia/conduíte únicos).

## 2026-12-12 (madrugada) — Encantamento e preparo: mesa, bigorna, obsidiana, balde e fluidos

David dormindo, atualizações durante a noite (celular no silencioso).
Rodada de encantamento/preparo, ainda sem dimensões.

### O que foi feito
- **Mesa de encantamento** (`enchant.rs` novo, orientado a dados):
  receita clássica (livro + 2 diamantes + 4 obsidianas), cadeia completa
  do livro — **cana-de-açúcar** gera na beira da água, planta em
  areia/terra/grama com água ao lado do apoio e cresce até 3; 3 canas
  viram 3 papéis (ou 1 cana vira açúcar); 3 papéis + couro viram livro
  (couro dropa do porco até a vaca existir — desvio documentado);
  estante = 6 tábuas + 3 livros. Estantes no anel a 2 blocos (com ar no
  meio, dois andares) sobem o poder até o teto clássico de **15**;
  bloco no caminho bloqueia a estante. Três opções com exigência
  crescente (com 15 estantes a terceira pede nível 30+), custo de
  **1/2/3 níveis + 1/2/3 lápis**, aleatoriedade **determinística** pela
  seed de encantamento do jogador + posição da mesa + item — a seed
  gira a cada uso, então as opções mudam depois de encantar.
- **Encantamentos com efeito de verdade**: Eficiência (velocidade
  nível²+1), Inquebrável (poupa durabilidade com chance nível/(nível+1),
  sorteio determinístico pelo contador de usos), Fortuna (multiplica
  drop de gema/material, média bem acima de 1 no nível III), Toque
  Suave (pedra/grama/minério/vidro/folhas dropam o bloco em si, sem XP
  nem maçã/muda/semente extras; Fortuna × Toque Suave nunca juntos),
  Afiação (+0,5×nível+0,5 de dano) e Proteção (corta o que sobra depois
  da armadura). Item encantado ganha **borda roxa** no slot.
- **Armadura de ferro** (capacete/peitoral/calça/botas, pontos e
  durabilidade clássicos, receitas clássicas) para a Proteção ter onde
  morar: botão direito com a peça na mão veste/troca; dano de mob, lava
  e fogo é reduzido por armadura + Proteção e gasta a peça (queda não
  reduz, como no clássico); morte dropa a armadura junto. Ferramentas
  de **diamante** (tier 4, velocidade 8, durabilidade 1561) entram
  porque obsidiana exige picareta de diamante.
- **Bigorna** (3 blocos de ferro + 4 barras; bloco de ferro = 9 barras,
  desfaz em 9): reparar com material (25% da durabilidade por item,
  1 nível por item, só consome o necessário), combinar dois itens
  iguais (durabilidade soma + 12% de bônus, encantamentos fundem —
  igual sobe 1, conflito é ignorado), **renomear digitando** na tela
  (A–Z, 0–9 e espaço, até 24 caracteres, +1 nível; fonte bitmap sem
  acento), teto clássico de 39 níveis ("caro demais") e **desgaste**:
  12% de chance por uso de degradar, quebra no terceiro estágio.
  Conteúdo de mesa/bigorna fica no bloco, dropa ao quebrar e persiste.
- **Obsidiana e balde/fluidos** (`fluid.rs` novo, contido): balde de
  ferro (3 barras em V; vazio empilha 16, cheio 1) pega **fonte** de
  água/lava mirando a superfície e coloca fonte; água/lava com fonte,
  níveis correndo (água até 7, lava até 3) e caindo, espalhamento por
  **fila com orçamento** (256 posições/tick; água a cada 0,25 s, lava a
  cada 1,5 s), secando sem fonte, água infinita com duas fontes sobre
  apoio. Interação clássica: fonte de lava + água = **obsidiana**,
  lava correndo + água de lado = pedregulho, água por cima de lava
  correndo = pedra. Relight em lote no fim do tick de fluidos (sem
  isso cada célula religava vários chunks — o teste de fluido caiu de
  >60 s para ~3 s).
- **Natação e queima**: dentro d'água afunda devagar, espaço nada para
  cima, andar é mais lento (correndo nada mais rápido); lava é bem mais
  lenta, tira 4 de dano a cada 0,5 s e acende por 15 s (fogo tira 1/s
  fora dela, água apaga); cabeça submersa gasta ~15 s de ar e afoga;
  cair na água não dá dano de queda.
- **Save v5**: slot ganha encantamentos empacotados + nome da bigorna
  (vale em inventário, baú, fornalha, armadura, mesa e bigorna);
  jogador ganha armadura vestida, seed de encantamento, fogo/ar e
  contador de usos; conteúdo de mesas/bigornas por posição. Saves
  v1–v4 continuam carregando (migração testada com v3 e v4 montados
  à mão no formato antigo).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **64/64 passaram** (52 anteriores + 12 novos
  em `tests/encantamento.rs`: poder de estante 0/1/15 e gap bloqueado,
  opções determinísticas com custos 1/2/3 e exigência 30+ com 15
  estantes, aplicar cobrando nível/lápis e girando a seed, efeitos
  medidos — Eficiência, Afiação, Fortuna em 200 minérios, Toque Suave,
  Inquebrável em 100 usos, Proteção + armadura —, bigorna
  reparo/combinação/renomear/caro demais/desgaste, receitas da cadeia,
  fluido espalha/seca/água infinita/lava lenta, obsidiana/pedra/
  pedregulho, balde, natação/queima/afogamento em lógica pura, cana,
  hit test das telas novas e save v5 + migração v4). Dois bugs reais
  pegos no caminho: natação não tinha sido ligada na física de verdade
  e o relight por célula de fluido era pesado demais.
- `cargo build --release --features render` — **compilou**, sem warnings.
- `cargo run --release` (sem janela) — núcleo OK, 25 chunks, 21.426
  quads (cana na beira da água entrou na geração).

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Mesa, bigorna, balde, natação e fluidos só foram verificados por
  teste de lógica e compilação — o teste do David no Windows
  (`cargo run --release --features render`) continua destravando tudo.
- Couro vem do porco (sem vaca ainda); só armadura de ferro (sem
  couro/ouro/diamante); vestir é botão direito na mão, sem slots de
  armadura na tela de inventário; renomear só A–Z/0–9/espaço.
- Fluido não destrói planta/tocha/fio ao invadir (só ocupa ar e
  interage com o outro fluido), não empurra item/mob, e a forma
  correndo é caixa mais baixa, sem inclinação por canto. Balde mira a
  fonte varrendo o olhar — mirar através de vidro/folhas pode pegar a
  fonte atrás.
- Sem dimensões ainda (Nether fica para a próxima camada, agora que
  obsidiana e balde existem); altura do mundo segue 128; sem tech.

### Próximos passos sugeridos
1. David testar no Windows: abrir, fazer a cadeia cana→papel→livro→
   estante, montar a mesa com estantes, encantar uma picareta, reparar
   na bigorna, pegar água/lava com balde, fazer obsidiana e nadar.
   FPS e qualquer erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Próxima camada: dimensões (portal de obsidiana + Nether contido) ou
   começo da tech unificada (energia/conduíte únicos).

## 2026-12-12 (madrugada) — Dimensão infernal contida e portal de obsidiana

### O que foi feito
- **Arquitetura de dimensões** (`src/dimension.rs`, lógica pura): mundo
  atual vira a dimensão principal; a infernal é um segundo `World` com
  **seed derivada** da seed base (SplitMix com sal próprio), chunks/
  streaming/save separados e estado próprio por dimensão
  (`DimensionState`: mundo, fornalhas, baús, mesas, bigornas, mobs,
  drops, orbes, fluidos, redstone, spawner). A casca guarda a inativa
  e troca ativo ↔ inativo ao viajar; jogador, inventário, vida e XP
  moram fora e são preservados. Geração em threads ganhou a dimensão
  no pedido (`submit_dimension`); luz ganhou variante de **ambiente
  fixo** (canal céu = 7 na infernal, sem coluna de céu).
- **Portal de obsidiana clássico contido**: moldura a partir de **4×5**
  (cantos opcionais, até 10×10 — teto contido, o clássico aceita
  23×23), nos dois eixos, acesa com **isqueiro** (barra de ferro +
  sílex, sem forma, durabilidade 64; **sílex cai de ~10% do cascalho**,
  Fortuna aumenta). Interior translúcido (alpha 0,65) que emite luz 11
  e **anima no shader** (UV deslizando com o tempo, custo ~zero);
  raycast ignora o interior (não quebra direto). Ficar dentro ~4 s no
  survival (instantâneo no criativo) viaja; só rearma ao sair (não
  volta na hora). **Escala 8:1** com limite seguro (±1.000.000 no
  principal, ±125.000 na infernal — posição é f32, precisão manda;
  desvio contido do clássico). Do outro lado acha portal existente num
  raio de 32 (varre só chunks carregados/editados) ou **constrói um
  4×5 novo** com plataforma, respiro dos dois lados e lugar seguro
  longe de lava (escava se precisar). **Quebrar/colocar na moldura
  apaga** o interior conectado.
- **Terreno infernal determinístico e leve** (sem costura de chunk,
  ruído 3D em grade grossa como as cavernas): teto e chão de **rocha
  infernal** com bedrock irregular nas duas pontas da coluna de 128,
  **mares/rios de lava** nas bacias (nível 28), cavernas, **quartzo**
  em veios na rocha e no teto, **pedra luminosa** pendurada no teto
  (luz 15; quebra em 2–4 pós, 4 pós refazem; receita clássica da
  lâmpada de redstone com pedra luminosa entrou, a substituta de vidro
  ficou), **areia de almas** e **cascalho** em manchas, **magma** na
  beira da lava (luz 3), **árvores carmesim** (tronco + copa) e
  **fungos infernais**. **Névoa vermelha** e luz ambiente avermelhada
  fixas, **sem ciclo dia/noite** e sem sombra de sol lá; o relógio do
  principal continua andando. **Água evapora**: balde de água não
  coloca e água que estiver lá some no tick de fluido. Cama recusa
  (sem explosão nesta fase) e morrer lá renasce no principal, com os
  drops ficando na infernal.
- **Vida/hostilidade contida**: **porco-zumbi** orientado a dados
  (20 de vida, dano 5, neutro até apanhar — aí persegue por 20 s;
  dropa carne podre e às vezes **pepita de ouro**, 9 pepitas = barra).
  Nasce só na infernal, sobre chão infernal perto da altura do
  jogador, nunca em lava, respeitando o teto de hostis. Recurso que
  justifica a viagem: **quartzo** (comparador/redstone futuro + bloco
  decorativo, Fortuna aplica) e **pedra luminosa** (luz máxima sem
  redstone). **Sem fortaleza e sem vara de blaze nesta rodada** —
  documentado, fica para a camada de estruturas.
- **Save v6**: seed base + id da dimensão ativa + seção dela igual à
  v5 (chunks editados/jogador/extras) + seção da outra dimensão
  (chunks editados/extras). Saves v1–v5 carregam como principal com a
  infernal nascendo nova (migração v5 testada com bytes montados à
  mão). Texturas novas todas procedurais próprias (rocha, quartzo,
  pedra luminosa, areia de almas, magma, carmesim, fungo, portal,
  porco-zumbi) — nada copiado da Mojang ou de mods.

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **77/77 passaram** (64 anteriores + 13 novos
  em `tests/dimensao.rs`: portal válido acende e quebrar moldura
  apaga, eixo Z com cantos opcionais, inválido não acende — lateral
  faltando, interior obstruído, moldura 3×5, sem moldura —, escala
  8:1 ida/volta/negativos/limites, temporizador de viagem e rearme,
  portal criado do outro lado com chão firme e achado na volta,
  geração infernal determinística com kit completo e bedrock nas
  pontas e luz ambiente 7, água evaporando e funcionando no principal,
  save v6 com duas dimensões preservando edição/portal/inventário,
  migração v5 de verdade, sílex ~10% e receitas, porco-zumbi neutro/
  loot/spawn só na infernal, estado inativo separado).
- `cargo build --release --features render` — **compilou**, sem warnings.

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Portal, viagem, névoa vermelha, animação do interior e porco-zumbi
  só foram verificados por teste de lógica e compilação — o teste do
  David no Windows (`cargo run --release --features render`) continua
  destravando tudo, inclusive FPS na infernal (muita lava/pedra
  luminosa = muita luz de bloco; o relight é localizado, mas só o
  Windows diz).
- Contido de propósito: moldura até 10×10, busca de portal existente
  em raio 32, limite de mundo menor que o clássico, cama só recusa,
  sem fortaleza/blaze/esqueleto/ghasts, sem biomas infernais, altura
  segue 128 (teto e chão dentro dela), porco-zumbi sem raiva em grupo.
- A chegada pelo portal criado pode escavar uma cavidade simples;
  portais muito próximos podem se cruzar na busca (raio 32) como no
  clássico simplificado.

### Próximos passos sugeridos
1. David testar no Windows: montar a moldura 4×5 de obsidiana, fazer
   o isqueiro, acender, viajar, minerar quartzo/pedra luminosa,
   voltar pelo portal, salvar (F5) numa dimensão e carregar (F9).
   FPS e qualquer erro, mandar o texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.
3. Próxima camada: começo da tech unificada (energia/conduíte únicos)
   ou estruturas (fortaleza simples + blaze) — decisão do David.

## 2026-12-12 (madrugada) — Fundação da tech unificada: energia, conduíte único e máquinas base

Enquanto o David dormia (pediu atualizações durante a noite, celular no
silencioso). Como ele ainda vai filtrar a modlist, esta rodada constrói
só a fundação que não muda com a filtragem — nenhum mod específico
inteiro foi recriado. Mecânicas no modelo clássico tech; código e
assets próprios, nada copiado da Mojang ou de mods.

### O que entrou
- **Energia única com voltagem/amperagem** (`src/tech.rs`, lógica pura
  separada da renderização): tiers baixa 32 V / média 128 V / alta
  512 V; máquina de processo puxa 1 A no tier dela por tick (20 TPS),
  gerador a carvão emite 1 A (só queima com espaço no buffer),
  bateria guarda 400 s a 1 A do tier e empurra até 4 A. Unidade
  própria guardada como V·A·tick no buffer de cada máquina.
- **Cabo por tier** com teto de ampères (4/8/16 A) e perda de voltagem
  por bloco (1/2/4 V): entregue = (voltagem − perda) × ampères, o
  resto vira calor. Botão direito no cabo mostra tier/voltagem/teto/
  perda no terminal.
- **Sobrecarga simples e segura**: máquina de tier baixo em voltagem
  alta **não explode** — o fusível queima, ela recusa energia e para;
  troca com botão direito usando fio de cobre na mão (consome 1 no
  survival; tela da máquina mostra aviso e barra vermelha). Voltagem
  abaixo do tier não alimenta (sem dano); cabo/conduíte de tier baixo
  em voltagem alta não conduz (sem dano nesta etapa).
- **Rede localizada com orçamento**: BFS a partir de cada fonte só
  pelos cabos/conduítes conectados até as máquinas vizinhas, com
  orçamento de nós por tick (padrão 1024) e cursor rotativo para o fim
  da fila não ficar faminto; máquina de processo recebe antes da
  bateria, bateria não carrega bateria. Nada varre o mundo todo.
- **Conduíte único empilhável** (básico/avançado/elite): um bloco
  transporta **item, fluido e energia** por canais. Item: puxa de
  baú/saída de fornalha/máquina, empurra para baú/entrada/combustível
  do gerador/conduíte vizinho, 4/16/64 itens por operação com
  intervalo por tier, só move o que coube do outro lado (sem duplicar
  nem perder). Fluido: extrai fonte vizinha (1000 mB), move entre
  conduítes (100/400/1000 mB/tick, buffer 4000 mB), coloca fonte em
  célula de ar; água não coloca na infernal e fica no buffer (sem
  perder). Energia: atravessa como cabo do tier, com +1 V/bloco de
  perda. **Configuração por face**: botão direito gira o modo da face
  clicada (automático → extrair → inserir → desligado; extrair puxa
  do vizinho e aceita empurrão do conduíte vizinho, inserir empurra
  para o vizinho, automático os dois; energia ignora o modo das
  faces); Shift+botão direito define o filtro básico de item da face
  com o item da mão (mão vazia limpa). Face em automático encostada
  em ar coloca fonte e puxa saída de máquina — configurar a linha.
- **Máquinas base orientadas a dados**: gerador a carvão, bateria,
  **triturador elétrico** (minério bruto ferro/cobre/ouro → 2 pós em
  100 ticks/5 s), **fornalha elétrica** (pó → barra + receitas da
  fornalha comum em 5 s, metade dos 10 s, gastando energia) e
  **compressor** (barra → placa). Variantes de **média voltagem**
  craftáveis de todas: receita em metade do tempo, consumo na
  voltagem média. Tela no layout da fornalha (entrada/combustível/
  saída, barra de energia, seta de progresso, título nome+tier+
  voltagem, aviso de fusível; entrada só aceita receita da máquina,
  combustível só no gerador, saída não aceita inserção, shift-clique
  move pilha). Quebrar dropa conteúdo + item do tier certo; pistão
  não empurra máquina (estado não orfana).
- **Materiais base e progressão sem deadlock**: pós de ferro/cobre/
  ouro, placas, fio de cobre, **circuito básico** placeholder.
  Bootstrap: 2 barras → placa manual (com perda) → fio → gerador/
  bateria/compressor/cabos sem circuito → compressor faz placa
  1→1 → circuito → triturador/fornalha elétrica/conduíte avançado/
  máquinas médias. Receitas de cabo/conduíte por tier documentadas
  no README, com o passo a passo da primeira linha
  (gerador → cabo → triturador/fornalha elétrica).
- **Texturas procedurais próprias** novas: máquinas (carcaça metálica
  com núcleo colorido por tipo), cabo, conduíte (três canais
  coloridos), pós, placa, fio, circuito.
- **Save v7**: máquinas (tipo/tier/slots/energia/progresso/queima/
  fusível) e conduítes (6 faces modo+filtro, buffers item/fluido,
  cooldown) por dimensão; estado tech separado por dimensão e trocado
  junto no portal/morte. Saves v1–v6 carregam com tech vazia.

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **93/93 passaram** (77 anteriores + 16
  novos em `tests/tech.rs`: tiers/perda/capacidade e receitas de
  máquina; primeira linha gerador→cabo→triturador virando 2 pós;
  bateria carregando 31/tick com perda e depois alimentando máquina;
  perda por distância (10 cabos entregam 22, perdem 10) e capacidade
  (cabo de 4 A alimenta 4 de 5 máquinas); sobrevoltagem queima
  fusível sem explodir/recusando energia e troca conserta; voltagem
  baixa não alimenta máquina média e cabo fraco bloqueia média;
  máquina sem energia espera, saída cheia não consome, gerador cheio
  pausa; compressor/fornalha elétrica/tier médio em metade do tempo;
  conduíte item baú→baú e baú→c1→c2→baú com total conservado a cada
  tick, filtro e face desligada; conduíte fluido extrai fonte, move
  100 mB/tick entre conduítes com total conservado e recoloca a
  fonte; conduíte também carrega energia (entrega 30, perde 2) até
  completar a linha; orçamento de nós adia rede grande sem varrer o
  mundo; receitas da progressão sem deadlock; tela da máquina
  (geometria + aviso de fusível + hit-test); save v7 preservando
  tech e migração v6 montada na mão com tech vazia).
- `cargo build --release --features render` — **compilou**, sem
  warnings. `cargo run --release` headless — núcleo OK, 25 chunks,
  21.426 quads (igual à rodada anterior).

### Limitações / o que NÃO foi verificado
- **A janela continua nunca tendo aberto**: esta VM não tem tela/GPU.
  Máquinas, conduíte, tela nova, configuração por face e fusível só
  foram verificados por teste de lógica e compilação — o teste do
  David no Windows (`cargo run --release --features render`) continua
  destravando tudo, inclusive FPS com uma linha tech grande rodando.
- Contido de propósito: cabo/conduíte sem braços visuais até os
  vizinhos (conexão por adjacência, bloco fino/grosso no centro da
  célula); sem tanque de fluido (buffer do conduíte + fonte); sem
  dano de cabo/explosão (fusível é a proteção); energia de máquina/
  bateria quebrada e fluido no buffer de conduíte quebrado se perdem
  (itens de dentro dropam); tier alto existe na rede/cabo mas máquina
  alta ainda não tem receita; sem transformador, armazenamento
  digital/autocrafting, cinética, pressão, magia ou espaço; itens
  tech fora da paleta do criativo (só crafting por enquanto).
- **Filtragem da modlist pelo David continua pendente** — diferenciais
  de mods específicos só depois dela (e da decisão GTCEu × MI como
  espinha de progressão, que a filtragem deve resolver).

### Próximos passos sugeridos
1. David testar no Windows: montar a primeira linha do README
   (placa manual → fio → gerador/cabo/compressor → circuito →
   triturador + fornalha elétrica), conferir 1 minério → 2 barras,
   testar conduíte com faces/filtro, queimar um fusível de propósito
   (gerador médio em máquina comum) e trocar com fio, salvar (F5) e
   carregar (F9) com a linha montada. FPS e qualquer erro, mandar o
   texto.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo dos
   diferenciais.
3. Próxima camada conforme a filtragem: armazenamento digital/
   autocrafting unificado, ou diferencial específico (cinética,
   química, magia, espaço), ou fortaleza/blaze da dimensão infernal.

## 2026-12-12 (madrugada) — Pacote de teste para o Windows + polimento pequeno

David dormindo, atualizações durante a noite (celular no silencioso).
Rodada sem conteúdo novo grande: deixar o teste dele no Windows 11
(Ryzen 5 5600H, GTX 1650 4 GB) o mais fácil e seguro possível.

### O que foi feito
- **Polimento tech que estava pendente**: página tech na paleta do
  criativo (tecla **V** alterna construção ↔ tech: gerador, bateria,
  triturador, fornalha elétrica, compressor, cabo de baixa, conduíte
  básico, cabo de média, conduíte avançado; máquina da paleta entra
  em baixa voltagem) e **braços visuais de cabo/conduíte** até os
  vizinhos conectados (`conductor_boxes` em `block.rs`, usado pelo
  meshing; cabo liga em cabo/conduíte/máquina, conduíte também em
  baú/fornalha). Braço é só desenho — colisão, raycast e lógica da
  rede não mudaram. `cable_block`/`conduit_block` viraram `const fn`
  (a paleta é constante; a primeira compilação com a página nova
  quebrou nisso e foi corrigida).
- **Scripts Windows** em `jogo/`: `jogar.bat` (confere se o `cargo`
  existe; se faltar, explica como instalar o Rust via rustup.rs sem
  baixar nada sozinho; compila e roda `--release --features render`;
  em erro mantém a janela aberta com a mensagem para copiar) e
  `compilar.bat` (só compila e mostra onde o executável sai). Textos
  em pt-BR sem acento de propósito (console padrão do Windows) e
  quebra de linha CRLF.
- **Checklist de teste** `jogo/TESTE-WINDOWS.md`: abrir, FPS com F3
  nos presets Leve/Bonito/Ultra (tecla P) + sombra, andar/quebrar/
  colocar e ciclo inicial, salvar F5/carregar F9 (save é o
  `mundo.dvxl` na pasta do jogo), primeira linha tech pela paleta
  (1 minério → 2 barras), portal opcional e o que mandar em caso de
  erro/travamento/crash (texto da janela, o que estava fazendo, FPS
  e preset).
- **Cross-compile Windows funcionou**: target
  `x86_64-pc-windows-gnu` + linker `x86_64-w64-mingw32-gcc` (mingw
  instalado via apt nesta VM; uma etapa de aprovação da instalação
  expirou sem resposta, mas o pacote já tinha sido instalado e o
  linker responde — não foi refeito nada sem aprovação depois disso).
  O `.exe` é PE32+ x86-64 de 6.477.824 bytes e só depende de DLLs do
  próprio Windows (kernel32, user32, opengl32, d3dcompiler_47 etc.,
  conferido com objdump). **Ele NÃO foi executado nem testado** —
  esta VM não tem Windows/tela/GPU; compilar não garante que abre.
- **Pacotes gerados** em `~/workspace/projeto-voxel-david/` (sem
  `target/`, sem saves, sem temporários; conferido com `unzip -l` e
  extração de teste):
  - `jogo-fonte-2026-12-12.zip` — 295.295 bytes, 61 arquivos
    (código-fonte completo + README + TESTE-WINDOWS + scripts +
    PLANO.md + CLASSIFICACAO.md; o PROGRESSO.md fica ao lado, fora
    do zip, porque é ele que registra o checksum).
    SHA-256: `a2465db63e449be5b639eaef6ec5cbed1fb4060aca5292e437aab11c2180c847`
  - `jogo-windows-2026-12-12.zip` — 2.582.882 bytes
    (`jogo-voxel-david.exe` + `jogar-exe.bat` que mantém a janela
    aberta em erro + README + TESTE-WINDOWS).
    SHA-256: `2c2dcbf6e074ddca0e92d92f34cc6ad4e278c0422fb46c6fb1bf586ddd837b93`
  - Checksums também em `SHA256SUMS-2026-12-12.txt` ao lado dos zips
    (`sha256sum -c` conferiu OK nos dois).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **94/94 passaram** (93 anteriores + 1 novo
  em `tests/tech.rs`: braços de cabo/conduíte — núcleo sozinho igual
  à forma de colisão, regras de conexão de cada um, braço até a borda
  na direção certa e mesh com vizinho tendo mais quads).
- `cargo build --release --features render` — **compilou** (Linux,
  binário de ~7,3 MB).
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou** e gerou o `.exe` acima.

### Limitações / o que NÃO foi verificado
- **Nada abriu ainda**: nem a janela no Linux (sem tela/GPU), nem o
  `.exe` no Windows. O primeiro teste do David continua sendo o que
  destrava tudo — agora com dois caminhos: `jogar-exe.bat` (sem
  instalar nada) ou `jogar.bat` no pacote de fonte (compila lá).
  Se o `.exe` cross-compilado falhar por algum motivo de runtime, o
  caminho da fonte é o plano B e o erro dele é o diagnóstico.
- Scripts `.bat` foram conferidos por leitura/formato (ASCII, CRLF),
  não executados no Windows.
- Filtragem da modlist pelo David continua pendente; nenhum conteúdo
  novo grande entrou nesta rodada.

### Próximos passos sugeridos
1. David testar no Windows seguindo o `TESTE-WINDOWS.md` e reportar:
   abriu? FPS no F3 em Leve/Bonito/Ultra? Sombra ok? F5/F9 ok?
   1 minério → 2 barras? Erro, mandar o texto da janela.
2. David filtrar a modlist (tirar/adicionar) para fechar o escopo.

## 2026-12-12 (madrugada) — Armazenamento digital unificado + autocrafting contido

David dormindo, atualizações durante a noite (celular no silencioso).
Fundação que não muda com a filtragem da modlist: o sistema digital
único que substitui AE2 + Refined Storage + afins da classificação.

### O que entrou
- **Decisão de transporte**: o **conduíte único também carrega os
  dados** (canal de dados no mesmo bloco de item/fluido/energia), sem
  cabo de dados novo; cabo de energia puro não liga a rede digital e
  dispositivos encostados também se ligam. É o mais simples e o mais
  coerente com a regra de unificação do David.
- **Rede** (`src/digital.rs`, lógica pura separada da renderização):
  controlador é máquina da rede de energia existente (baixa/média
  voltagem, fusível seguro igual às outras, puxa até 2 A, buffer de
  30 s a 1 A) e drena por tick conforme os dispositivos (base 4 +
  2/dispositivo + 8 por CPU craftando). Sem energia, fusível queimado
  ou **dois controladores na mesma rede**, tudo pausa sem perder item.
  **Limite simples no lugar de canais: 32 dispositivos ativos por
  controlador** (drive/terminal/interface/CPU contam 1, conduíte não
  conta; os mais longe ficam offline). Status claro no topo do
  terminal/CPU, ao clicar nos dispositivos e no F3.
- **Células por tier** com capacidade de quantidade **e** tipos:
  1k = 1024/16, 4k = 4096/32, 16k = 16384/63; drive guarda até 8
  células (botão direito encaixa, Shift+botão direito tira célula
  vazia; célula com conteúdo não sai — o item não carrega conteúdo).
  Inserção prefere célula que já tem o item. Quebrar o drive dropa
  conteúdo + células. Só pilha simples entra: ferramenta/armadura,
  encantado e renomeado são recusados com aviso e voltam inteiros
  (o conteúdo é item+quantidade, metadado se perderia).
- **Terminal** com busca por texto simples (digitar filtra por
  substring do nome, Esc fecha), lista com quantidade exata e
  marcador `+` de craftable (saída de padrão aparece mesmo com
  estoque zero), clique retira pilha, botão direito retira 1,
  shift-clique no inventário deposita, clique com pilha no cursor
  sobre a lista deposita, shift-clique na linha pede autocrafting.
- **Interface importar/exportar** encostada em baú/fornalha/máquina e
  ligada pelo conduíte: botão direito gira importar/exportar/
  desligado, Shift+botão direito define o filtro pelo item da mão.
  Orçamento de 8 itens por operação a cada 5 ticks (teto global de
  64/tick entre interfaces); importar só extrai o que cabe na rede,
  exportar exige filtro e devolve à rede o que não couber no alvo.
  Os testes pegaram e corrigiram dois bugs reais aqui: exportação
  parava na primeira face sem destino e gastava orçamento em
  tentativa que não inseriu.
- **Autocrafting contido, um nível**: CPU com até 9 padrões gravados
  de uma grade 3x3 que casa com receita existente (gravar não consome
  a grade); pedido pelo padrão (clique = 1 lote, shift = 8) ou pelo
  terminal; calcula faltantes diretos, espera sem consumir pela
  metade, reserva os ingredientes, produz em 20 ticks/lote com
  orçamento, segura a saída se a rede encher no meio e cancelar
  devolve reservado/saída. Ingrediente com padrão próprio **não** é
  craftado recursivamente ainda — aparece nos faltantes.
- **Receitas** de controlador/drive/terminal/interface/CPU/células
  depois do circuito básico + conduíte, sem depender da dimensão
  infernal e sem deadlock; controlador médio = comum + circuito +
  placa de ouro. Texturas procedurais novas; página **digital** na
  paleta do criativo (tecla V; célula é item craftado, não entra na
  paleta de blocos). README ganhou "Primeira rede de armazenamento
  digital" e o TESTE-WINDOWS ganhou o passo opcional da rede.
- **Save v8**: drives/células, interfaces (modo/filtro/cooldown/
  buffer), CPUs (padrões + trabalho com reservado/saída/faltantes) e
  terminais por dimensão, depois da seção tech; controlador é a
  máquina tipo 5. Saves v1–v7 carregam com a digital vazia.

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **106/106 passaram** (94 anteriores + 12
  novos em `tests/digital.rs`: capacidade por tipos/quantidade,
  depositar/retirar/busca com conservação, import/export com filtro
  e orçamento, exportar para máquina, autocrafting em etapas, sem
  ingrediente esperando e cancelamento devolvendo, falta de energia
  pausando e religando, limite de 32 dispositivos + conflito de
  controladores, quebrar drive dropando tudo, receitas, geometria
  das telas e save v8 + migração v7 montada na mão).
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 7.840.952 bytes).
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou**; `.exe` PE32+ x86-64 de
  6.698.496 bytes.
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste e `sha256sum -c` OK):
  - `jogo-fonte-2026-12-12.zip` — 324.840 bytes, 63 arquivos.
    SHA-256: `1aded2e2ee772db99786de33243e74244b0878ae5d5599560770d24b99d911f8`
  - `jogo-windows-2026-12-12.zip` — 2.670.972 bytes (`.exe` +
    `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `89e66bd01ab9260920dd7c7fef416f747f3608fb416f2694120dae7a2dd40288`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **A janela nunca abriu nesta VM** (sem tela/GPU) e o `.exe` nunca
  foi executado: telas do terminal/CPU, cliques, busca digitada e
  visual dos blocos novos só o teste do David no Windows valida.
  Filtragem da modlist continua pendente; nada de diferencial
  específico entrou.
- Autocrafting é **um nível** (sem recursão), um trabalho por CPU,
  padrão só de receita de crafting existente e sem ingrediente
  ferramenta/armadura. Lista do terminal mostra 10 linhas (sem
  rolagem ainda — a busca filtra). Busca é ASCII sem acento, igual
  aos nomes dos itens.
- Interface atende os vizinhos em ordem de face: encoste só no alvo
  desejado. Energia guardada em máquina/controlador quebrado se
  perde (itens dentro dropam), como já era na tech.
- Descoberto de passagem, pré-existente e **não** corrigido nesta
  rodada: o ID de item 108 é ao mesmo tempo barra de ferro e estante
  de livros no registro, então o nome/cor buscados para a barra vêm
  da estante (a busca por "ferro" não acha a barra). Corrigir mexe
  em ID salvo e merece rodada própria com migração pensada.

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`, incluindo o passo
   opcional da rede digital) e reportar abertura/FPS/sombra/F5-F9.
2. David filtrar a modlist para fechar os diferenciais (GTCEu x
   Modern Industrialization, magia/espaço/armas etc.).
3. Conforme a filtragem: recursão do autocrafting, rolagem do
   terminal, tanque de fluido e a próxima camada do diferencial
   escolhido — ou a correção do ID 108 com migração.

## 2026-12-12 (madrugada) — Colisão de IDs corrigida, rolagem do terminal e autocrafting recursivo

David dormindo, atualizações durante a noite (celular no silencioso).
Rodada de fechar o armazenamento digital e pagar a dívida conhecida
do ID 108. Nada de diferencial específico: a filtragem da modlist
continua pendente.

### O que entrou
- **Colisão de IDs de item corrigida** (`item.rs`): a dívida era maior
  que o 108 — os itens dos blocos de encantamento/preparo usavam o
  número do bloco e colidiam com materiais mais antigos em seis
  números (108 barra de ferro × estante, 109 barra de cobre × mesa,
  110 barra de ouro × bigorna, 113 trigo × obsidiana, 114 sementes ×
  cana, 115 muda × bloco de ferro). Os itens de bloco foram para a
  faixa **400–405** com `places` explícito; os materiais ficaram onde
  estavam. Drop do bloco colocado e Toque Suave agora resolvem o item
  pelo `places` do registro (`item_for_block`), não pelo número.
  Busca do terminal por "ferro" acha a barra de ferro (era o sintoma).
  Teste de regressão confere que nenhum ID do registro se repete.
- **Migração de save segura** (`save.rs`, **v9**): mesmo layout da v8
  mais as etapas do plano recursivo no trabalho da CPU. Save antigo
  (v8 ou menos) com pilha nos números ambíguos carrega como o
  **material**, com a quantidade preservada — nada some nem duplica
  em contagem. Bloco já colocado no mundo não muda (ID de bloco é
  outro espaço) e ao quebrar dropa o item novo. Ambiguidade
  inevitável, documentada em `save.rs` e no README: pilha de
  estante/mesa/bigorna/obsidiana/cana/bloco de ferro guardada em
  inventário/baú/célula de save v5–v8 volta como o material de mesmo
  número, porque o arquivo não guarda como distinguir. Exceção
  resgatável: padrão de autocrafting antigo é casado com as receitas
  conhecidas nas duas interpretações de cada ID ambíguo e, se só uma
  casa, ela vence (tábuas+livros saindo 108 é estante; 115 virando
  9×108 é bloco de ferro → barras). Trabalho antigo de um nível vira
  plano de uma etapa só.
- **Terminal com rolagem** (`hud.rs`: `TerminalScroll`, lógica pura
  separada da renderização; casca em `render/mod.rs`): lista maior
  que 10 linhas rola com a **roda do mouse** (3 linhas por clique da
  roda, linha ou pixel) e com **setas/PageUp/PageDown/Home/End**,
  com barra de rolagem e indicador "X-Y DE Z" na tela. Clique,
  botão direito e shift-clique agem na linha rolada certa
  (`entry_index`); digitar/apagar na busca volta para o topo e o
  offset é sempre preso ao total atual, então lista que encolhe não
  deixa tela vazia com item escondido. Fora do terminal a roda não
  faz nada (hotbar segue nas teclas 1–9).
- **Autocrafting recursivo contido** (`digital.rs`: `plan_craft`):
  ao pedir, a CPU monta um plano achatado de etapas em ordem de
  execução — ingrediente com padrão em qualquer CPU ativa da rede
  vira etapa anterior, estoque abate a demanda intermediária (o
  pedido final não é abatido pelo estoque da saída), sobra de lote
  intermediário fica na rede e alimenta as outras ramificações.
  **Profundidade máxima 8**, orçamento de 1024 expansões e teto de
  100 mil lotes somados; **ciclo** (ingrediente que depende dele
  mesmo sem estoque cobrindo) e profundidade estourada recusam o
  pedido com mensagem, sem consumir nada. Execução sequencial, um
  trabalho por CPU: cada lote só reserva com todos os ingredientes
  da etapa presentes (nunca consome pela metade), produz em 20
  ticks, saída que não cabe espera no buffer da etapa. Faltantes são
  os itens crus do plano inteiro, recalculados enquanto espera
  (ex.: baú com 1 tronco falta 1 tronco, não 4 tábuas; a etapa das
  tábuas que dá para fazer anda e o baú espera). Cancelar/quebrar a
  CPU devolve reservado + saída pronta de todas as etapas. Padrões
  valem para a rede inteira; executa a primeira CPU ativa livre.
- README e TESTE-WINDOWS atualizados (rolagem, busca "ferro",
  recursão com exemplo tronco→tábuas→bancada, save v9 e migração).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **112/112 passaram** (106 anteriores + 6
  novos em `tests/digital.rs`: registro sem ID repetido e busca
  "ferro"/"estante" no terminal; migração de save v8 montado na mão
  com inventário/baú/célula ambíguos, estante colocada preservada e
  os dois padrões resgatados; rolagem pura (clamp, página, encolher
  lista) + clique na linha rolada retirando o item certo com
  conservação; recursão tronco→tábuas→bancada e sobra de lote no
  graveto; faltante total do baú esperando e terminando sozinho +
  cancelar no meio da recursão devolvendo; ciclo e profundidade
  recusando sem consumir, inclusive na rede). Um teste antigo que
  fixava `SAVE_VERSION == 8` foi atualizado para 9.
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 7.866.560 bytes), sem warnings.
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou**; `.exe` PE32+ x86-64 de
  6.721.536 bytes.
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste, ausência de `target/`/save/tmp no fonte e `sha256sum -c` OK):
  - `jogo-fonte-2026-12-12.zip` — 337.079 bytes, 63 arquivos.
    SHA-256: `6fe5684479ba4da605486cb8881f80d35881598f3f8ef2348cc60ed1ee7ed45f`
  - `jogo-windows-2026-12-12.zip` — 2.682.979 bytes (`.exe` +
    `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `be13bc36e1bde1e7b7eb4e23d07da7e156715a2ccc300e689f694d1edffb6b68`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **A janela nunca abriu nesta VM** (sem tela/GPU) e o **`.exe`
  nunca foi executado**: rolagem com a roda de verdade, barra/
  indicador na tela, clique na linha rolada e o visual continuam só
  validados por teste de lógica e compilação — o teste do David no
  Windows (`TESTE-WINDOWS.md`, passo 6 atualizado) é o que valida.
- **Filtragem da modlist pelo David continua pendente**; nenhum
  diferencial específico entrou nesta rodada.
- Recursão contida de propósito: um trabalho por CPU executando as
  etapas em sequência (sem paralelismo entre CPUs), padrão só de
  receita de crafting existente (sem padrão de fornalha/máquina),
  profundidade até 8 e padrões valendo para a rede inteira. Se o
  estoque mudar no meio (retirada manual), o trabalho simplesmente
  espera e o faltante recalcula — não replana etapas novas.
- Migração: a ambiguidade de pilha guardada em save v5–v8 é
  inevitável e resolve para o material (quantidade preservada);
  só padrão de autocrafting tem resgate por casamento de receita.

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`): abertura/FPS/
   sombra/F5-F9, busca "ferro" no terminal, rolagem com mais de 10
   tipos e o extra recursivo tronco→tábuas→bancada salvando no meio.
2. David filtrar a modlist (tirar/adicionar) para fechar os
   diferenciais (GTCEu x Modern Industrialization, magia/espaço/
   armas etc.).
3. Conforme a filtragem: tanque de fluido, padrão de máquina no
   autocrafting, ou a próxima camada do diferencial escolhido.

## 2026-12-12 (madrugada) — Fundação cinética própria: rotação, stress, máquinas, correia e funil

### O que foi feito
Diferencial estilo Create com sistema próprio (sem código/asset de mod),
construído enquanto o David dormia, só a fundação que não muda com a
filtragem da modlist (ainda pendente):

- **Rede cinética** (`src/kinetic.rs`, novo): eixo transmite rotação ao
  longo do eixo dele (colocação pega o eixo da face clicada);
  engrenagem engrena com a vizinha no plano invertendo o sentido, com
  razão simples (pequena→grande −0,5×, grande→pequena −2×); caixa de
  transmissão vira a esquina invertendo. Fonte impõe velocidade
  (RPM com sinal) e capacidade de stress; máquina consome stress
  (moedor/misturador 64, prensa 96, serraria 48, correia 4, caixa 4).
  Consumo acima da capacidade = rede **sobrecarregada para sem quebrar
  bloco** e volta sozinha ao tirar carga/adicionar fonte; fontes ou
  engrenagens incompatíveis **travam** a rede do mesmo jeito seguro.
  Propagação localizada (BFS só pelos nós conectados, descoberta por
  vizinhança) com orçamento de 2048 nós/tick e cursor rotativo — sem
  varrer o mundo; excesso pausa e o relatório avisa.
- **Fontes**: roda d'água por fluxo adjacente (seca = desligada; fonte
  parada 8 RPM/stress 64; correndo 16/128; caindo 16/192; sentido
  ainda não vem da direção do fluxo), manivela manual (botão direito
  gira 5 s: 32 RPM, stress 96) e **motor elétrico** ligando na tech
  existente de forma documentada (64 RPM, stress 512, drena 32 de
  energia/tick = 1 A de baixa voltagem de gerador/bateria encostado,
  só enquanto a rede roda; ainda não recebe por cabo/conduíte). Sem
  motor a vapor nesta etapa.
- **Máquinas orientadas a dados**: moedor cinético (minério bruto →
  1 pó em 200 ticks a 32 RPM — mais devagar e metade do rendimento do
  triturador elétrico; pedregulho→cascalho, trigo→açúcar), prensa
  mecânica (barra→placa), misturador (cascalho→areia, cana→2
  açúcares) e serraria (tronco→6 tábuas, tábua→2 lajes). Velocidade
  da rede muda o tempo (progresso = |RPM|/32 por tick); sem
  velocidade/stress, para sem perder progresso nem item; saída cheia
  segura. Botão direito com item da receita alimenta, mão vazia
  retira a saída, conduíte também insere/retira; quebrar dropa o
  conteúdo.
- **Correia reta + funil**: correia anda para onde o jogador olha ao
  colocar, liga por adjacência a nó girando (linha inteira entra na
  rede), 1 bloco/s a 32 RPM, até 4 pilhas com espaçamento; entrega no
  fim para baú/máquina cinética/fornalha (parcial deixa o resto),
  fim bloqueado segura o item — sem perder nem duplicar. Funil
  vertical puxa de baú/saída/fim de correia de cima e empurra para
  correia/baú/máquina/fornalha debaixo (cooldown de 8 ticks, buffer
  preserva o item). **Sem curva/subida** nesta fundação.
- **Visual placeholder próprio**: tiles procedurais novos (99–111:
  eixo, engrenagens, caixa, roda, manivela, motor, máquinas, correia,
  funil) e peças dinâmicas girando conforme o ângulo da rede (dentes,
  pás da roda, braço da manivela, pilão da prensa, faixa rolando da
  correia, itens sobre a correia), desenhadas só perto do jogador
  (raio 48, teto de 192 nós, máx. 9 caixas/nó) sem remesh de chunk —
  orçamento da GTX 1650. Paleta do criativo ganhou 2 páginas (V):
  cinética fontes e cinética máquinas. Botão direito em peça mostra
  RPM/stress/estado no console; Shift força colocar encostado.
- **IDs novos só anexados**: blocos 155–179, itens 410–422, tiles
  99–111. De quebra, corrigida a ordem de registro de blocos
  (conduíte 147–149 antes do digital 150–154, como os IDs salvos já
  eram — sem remap de save). Receitas de crafting para as 13 peças
  (madeira/pedra primeiro, motor depois do circuito).
- **Save v10**: estado cinético por dimensão (manivela restante,
  slots/progresso de máquina, itens da correia com progresso,
  buffer/cooldown do funil, ângulo); velocidade/stress recalculam no
  tick. Saves v1–v9 carregam com cinética vazia.
- README e TESTE-WINDOWS atualizados (primeira linha cinética,
  paleta, receitas, limitações; passo 7 novo no checklist).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **126/126 passaram** (112 anteriores + 14
  novos em `tests/cinetica.rs`: regras de ligação/razão de
  engrenagem e ordem do registro; manivela→eixo→moedor ponta a ponta;
  roda d'água seca/fonte/correndo com redução e inversão; sobrecarga
  parando sem quebrar e voltando; trava de fontes incompatíveis;
  motor drenando bateria (32/tick), acelerando a máquina e parando
  sem energia; receitas de prensa/misturador/serraria + serraria
  rendendo 6 tábuas; correia+funil+baú conservando 5 itens até o baú
  do fim; fim bloqueado segurando sem perder; caixa virando esquina;
  receitas de crafting; visual girando com o ângulo; orçamento de
  nós pausando o excesso; save v10 preservando e v9 montado na mão
  migrando com cinética vazia). Testes antigos que fixavam
  `SAVE_VERSION == 9` foram atualizados para 10.
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 8.014.120 bytes), sem warnings.
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou**; `.exe` PE32+ x86-64 de
  6.861.824 bytes. (O linker mingw não estava mais na VM e foi
  reinstalado via apt para gerar o `.exe`.)
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste, ausência de `target/`/save/tmp no fonte e `sha256sum -c` OK):
  - `jogo-fonte-2026-12-12.zip` — 363.172 bytes, 65 arquivos.
    SHA-256: `7ee6eb1d591828a90a4962058ec65c18e5b3d06b193c6ae97b5d42309ac8bae9`
  - `jogo-windows-2026-12-12.zip` — 2.743.254 bytes (`.exe` +
    `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `3f985f4d324c9c9f5a136465b07b2b0dcb90682e9089dc0d7a1b05d87f2c0f09`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **A janela nunca abriu nesta VM** (sem tela/GPU) e o **`.exe`
  nunca foi executado**: peças girando na tela, colocação orientada,
  clique nas máquinas/correia e o visual continuam só validados por
  teste de lógica e compilação — o teste do David no Windows
  (`TESTE-WINDOWS.md`, passo 7 novo) é o que valida.
- **Filtragem da modlist pelo David continua pendente**; entrou só a
  fundação cinética, que não muda com a filtragem.
- Fundação contida de propósito: correia só reta (sem curva/subida),
  funil só vertical, motor elétrico só drena gerador/bateria
  encostado (sem cabo), roda d'água não tira o sentido do fluxo,
  máquina/fonte aceita ligação de qualquer lado, sem
  contraption/estrutura móvel, trem, braço mecânico, deployer,
  montagem sequencial nem motor a vapor.

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`): abertura/FPS/
   sombra/F5-F9, rede digital e a linha cinética do passo 7
   (manivela→eixo→moedor, sobrecarga, roda d'água, correia+funil,
   salvar com item na correia).
2. David filtrar a modlist (tirar/adicionar) para fechar os
   diferenciais (GTCEu x Modern Industrialization, magia/espaço/
   armas etc.).
3. Conforme a filtragem e o teste: curva/subida de correia, motor
   por cabo, tanque de fluido, padrão de máquina no autocrafting, ou
   a próxima camada do diferencial escolhido.

## 2026-12-12 (madrugada) — Vila determinística, aldeões, comércio e golem

### O que entrou
- **Vila determinística** (`src/village.rs`, módulo novo): região de
  160×160 com chance + filtro de terreno (plano o bastante, acima da
  água); medido na seed padrão: **20 vilas em 144 regiões**
  (espaçamento médio ~430 blocos) e a mais perto do spawn no centro
  **(-384, 94)**, a ~401 blocos — o **F3** mostra `VILA X Z DIST` da
  mais próxima. Estrutura: praça 9×9 com **poço**, **4 postes de luz**
  (lâmpada de redstone acesa), **caminhos de terra** em cruz seguindo o
  terreno, **plantação** de trigo (estágios variados, canal de água,
  tochas) e **4 casas** 5×5 (porta virada para a praça, cama, baú de
  saque modesto determinístico, tocha, estação de trabalho). O plano é
  puro por seed/região e carimbado em coordenadas de mundo na geração
  de cada chunk novo — **sem costura** em borda de chunk e **sem tocar
  chunk já editado** (limite documentado: vila cobrindo vários chunks
  com só alguns editados ainda nasce nos vizinhos não gerados). Árvore
  não nasce dentro da vila. Centro barato (`village_center`) separado
  do plano completo para F3/supressão de árvore/pré-checagem não
  montarem a vila inteira à toa.
- **Aldeões orientados a dados**: 1 por casa, profissões **fazendeiro**
  (composteira), **ferreiro** (rebolo), **bibliotecário** (atril) e
  **clérigo** (suporte de poções) — estações craftáveis e na página 6
  da paleta do criativo, junto do caminho de terra. Modelo de caixas
  procedural (túnica por profissão, braços cruzados, nariz, chapéu;
  dormindo abaixa o corpo). Rotina simples sem pathfinding pesado: de
  dia passeia pela vila e visita a estação; à noite volta para a cama
  e dorme; foge de hostil perto ou quando apanha (abre a porta da
  frente). Sem profissão perto de estação livre assume a profissão;
  perdeu a estação antes de comerciar, perde a profissão. Aldeão e
  golem **não dão despawn** (longe do jogador congelam e persistem).
- **Comércio com esmeralda**: botão direito no aldeão abre a tela de
  trocas (10 ofertas por profissão, 2 por nível, níveis 1–5
  novato→mestre; XP de comércio destrava). Vender colheita/minério
  rende esmeralda (20 trigo / 15 carvão / 4 ferro / 26 carne podre =
  1); comprar comida, ferramenta de ferro/diamante, livro, estante,
  bigorna, diamante, maçã dourada (receita nova: 8 pepitas em volta
  da maçã) etc. **Preço sobe com o uso** (+1 a cada 3 trocas), oferta
  esgota e **descansa** em ~4 min só com o aldeão de dia perto da
  estação. Troca **atômica** em inventário simulado: sem item ou sem
  espaço, nada muda; custo só sai de pilha comum (ferramenta encantada/
  nomeada nunca é consumida como custo); sem duplicação. Tabela de
  preços sem loop óbvio de comprar-e-revender entre profissões.
- **Proteção leve**: **golem** de ferro na praça (100 de vida, persegue
  e bate em hostil a até 20 blocos, dropa 3–5 barras de ferro) +
  aldeão fugindo; zumbi prefere mirar o aldeão mais perto que o
  jogador. Golpes mob→mob passam por lista de acertos aplicada pela
  casca (dano/knockback/drops/XP). Sem reprodução, reputação ou raid.
- **Materialização sem duplicar**: aldeão/golem nascem uma vez por
  casa/vila (ID determinístico por seed+região) e o saque entra no baú
  uma vez só — sair/voltar, esvaziar o baú ou carregar save não
  duplica população nem reenche saque. IDs novos só no fim dos
  registros (blocos 180–184, itens 423–429, tiles 112–125).
- **Save v11**: população da vila por dimensão (aldeões com
  profissão/nível/XP/usos/descanso/casa/cama/estação/centro, golem,
  casas materializadas, baús com saque entregue). Saves v1–v10
  carregam com vila vazia e materializam ao aproximar.
- README e TESTE-WINDOWS atualizados (como achar pelo F3, comerciar,
  preços/descanso, limitações; passo 8 novo no checklist, portal virou
  passo 9).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **134/134 passaram** (126 anteriores + 8
  novos em `tests/aldeoes.rs`: vila determinística/rara/achável com
  estrutura completa; sem costura de chunk (plano bloco a bloco no
  mundo + chunk isolado idêntico ao da área); ativação sem duplicar
  aldeão/golem/saque nem reencher baú esvaziado; comércio
  vender/comprar com preço subindo, esgotando, descansando só de
  dia na estação e nível subindo; inventário cheio sem duplicar
  (conservação de contagem, recusa sem mexer, uso não conta em troca
  recusada); rotina dia/noite/fuga, golem batendo em zumbi e aldeão
  persistindo longe; layout/clique da tela de comércio; save v11
  preservando população/usos/construção e v10 montado na mão
  migrando com vila vazia). Teste antigo que fixava o tamanho do
  registro de blocos foi atualizado (180→185).
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 8.127.472 bytes), 0 warnings no `cargo check`.
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou**; `.exe` PE32+ x86-64 de
  6.977.024 bytes (sem nova instalação).
- Benchmark headless (seed padrão, raio 4): geração 3,38 ms/chunk,
  meshing 4,72 ms/chunk, 56.383 quads em 81 chunks — vila não pesou a
  geração fora da área dela.
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste, ausência de `target/`/save/tmp no fonte e `sha256sum -c` OK):
  - `jogo-fonte-2026-12-12.zip` — 395.610 bytes, 66 arquivos.
    SHA-256: `aee133976491f12ff1938ed42679b4900ed2c03b04929204785fe7d8944aa76e`
  - `jogo-windows-2026-12-12.zip` — 2.794.370 bytes (`.exe` +
    `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `7a20c977a0dd7550eb5b8909a09015187ac8ec634d84a83aaba78025569ab04f`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **A janela nunca abriu nesta VM** (sem tela/GPU) e o **`.exe`
  nunca foi executado**: visual da vila/aldeão/golem, clique na tela
  de trocas, rotina andando no mundo real e FPS continuam só
  validados por teste de lógica e compilação — o teste do David no
  Windows (`TESTE-WINDOWS.md`, passo 8 novo) é o que valida.
- **Filtragem da modlist pelo David continua pendente**; vila/aldeões
  são base clássica que não muda com a filtragem.
- Contido de propósito: 4 casas fixas por vila (sem tamanho variável
  nem outros prédios), sem reprodução/reputação/raid, aldeão não
  colhe/replanta, golem não é construível, rotina sem pathfinding
  (pode enroscar em canto), estação de trabalho só é assumida num
  raio de 6 blocos, suporte de poções com receita própria enquanto
  não há blaze/fortaleza.

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`): abertura/FPS/
   sombra/F5-F9, rede digital, linha cinética (passo 7) e a vila do
   passo 8 (achar pelo F3, comerciar trigo→esmeralda→pão, preço
   subindo, dormir/fuga/golem à noite, salvar sem duplicar).
2. David filtrar a modlist (tirar/adicionar) para fechar os
   diferenciais (GTCEu x Modern Industrialization, magia/espaço/
   armas etc.).
3. Conforme a filtragem e o teste: curva/subida de correia, motor
   por cabo, tanque de fluido, padrão de máquina no autocrafting,
   fortaleza/blaze na infernal, ou a próxima camada do diferencial
   escolhido.

## 2026-12-12 (madrugada) — Dimensão final, fortaleza, blaze/enderman e chefe dragão

### O que entrou
- **Progressão até a dimensão final** (`src/endgame.rs`, módulo novo de
  lógica pura): **enderman** alto/neutro (raro à noite no principal e
  na ilha final; olhar nos olhos agride, apanhar/de longe teleporta
  para perto, pérola garantida nesta fase, pérola jogada teleporta ao
  bater com 2 de dano) + **blaze** na **fortaleza infernal** pequena
  determinística (plataforma/torres de tijolos infernais, 2 geradores;
  quebrar o gerador para a fonte; blaze voa/paira, mantém distância,
  atira bola de fogo e dropa vara garantida). Receitas: vara → 2 pós,
  pérola + pó → **olho do vazio**, tijolos de pedra/infernais em 2×2.
- **Fortaleza subterrânea rara e determinística**: 3 por seed em anéis
  ~720/840/960 da origem, sala do portal no piso Y=26 (moldura Y=28),
  corredores, salas com estantes/baú/pedra luminosa, lava sob o
  portal, carimbada em coordenadas de mundo só em chunk novo. **Sem
  comando**: olho jogado no principal voa para a fortaleza mais perto
  e cai de volta (perto, sobe quase reto); **F3** mostra `FORTALEZA`
  no principal, `FORTALEZA INFERNAL` na infernal e vida/cristais do
  dragão na final, sempre com direção/distância/X/Z/Y.
- **Portal final de 12 olhos**: anel 5×5 sem cantos, 1–4 olhos já
  encaixados por seed, botão direito com olho encaixa e consome no
  survival, 12/12 ativa o interior 3×3 animado; ficar dentro viaja
  para a plataforma de chegada da ilha (portal de saída volta ao
  spawn do principal). Moldura inquebrável nesta fase.
- **Dimensão final contida**: ilha central de pedra do vazio (raio
  ~56, topo ~Y=64) com plataforma/ponte de chegada, 8 ilhas externas
  com **coro** (flor dropa fruta; comer teleporta para lugar válido
  perto), céu quase preto com estrelas, névoa própria mais fechada,
  luz fria fixa, sem dia/noite (relógio congela fora do principal,
  cama recusa), **vazio abaixo** com dano contínuo/morte no survival
  (drops ficam lá, renasce no principal) e retorno à plataforma no
  criativo. Enderman spawna sobre a pedra do vazio.
- **Chefe dragão do vazio orientado a dados**: 200 de vida, barra no
  topo, voo em círculo/mergulho/subida por direção alvo (sem
  pathfinding pesado), contato com empurrão, bola de fogo de longe,
  **10 pilares de obsidiana com cristais** que curam 1 HP/s cada (com
  feixe de pontinhos até o chefe; cristal quebrado explode e machuca
  jogador e dragão). Modelo de caixas procedural próprio (corpo,
  pescoço/cabeça/chifres, cauda segmentada, asas batendo por
  deslocamento, pernas recolhidas), sem animação complexa. Morte:
  chuva de 12.000 XP, portal de saída + ovo decorativo no centro,
  chefe não renasce nesta fase.
- **Terceira dimensão de verdade**: casca guarda as duas inativas e
  troca com destino nomeado (obsidiana principal↔infernal na escala
  8:1, portal final principal→ilha, saída ilha→spawn, morte fora do
  principal renasce no principal). **Save v12**: três dimensões
  (chunks editados + extras de cada uma) e progressão final por
  dimensão (derrotado/saída, máscara de cristais, chefe vivo com
  vida/posição/velocidade/fase; projétil em voo não persiste).
  Saves v1–v11 carregam; dimensão que falta nasce da seed derivada.
  IDs novos só no fim: blocos 185–195, itens 430–435 e 440–446,
  tiles 126–148. Página 7 da paleta do criativo (V) com os blocos da
  progressão. Geração/mesh em voo ganharam etiqueta de
  dimensão/seed/época: resultado da dimensão anterior é descartado ao
  chegar, sem contaminar a atual após viagem/load.
- README e TESTE-WINDOWS atualizados em pt-BR (como chegar passo a
  passo, receitas, F3/olho, luta, limites; passo 10 novo no checklist).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **148/148 passaram** (134 anteriores + 14
  novos em `tests/final.rs`: receitas/registros/atlas/shader;
  fortaleza determinística/anéis/localizador e carimbo sem costura;
  portal ativa com 12 olhos; escala 8:1/ambiente final; fortaleza
  infernal/gerador/blaze atirando e sem bloco sem blaze; enderman
  olhar/teleporte/spawn final; ilha determinística/plataforma/ponte/
  10 cristais/coro em ilha externa; chefe cura/fases/contato/tiro/
  explosão/raio em lógica pura; projéteis olho/pérola/fogo; portal de
  saída/ovo e fruta do coro; save v12 nas três dimensões com chefe
  vivo/cristais e migração v11 montada na mão; barra do chefe/F3;
  geração em voo etiquetada por dimensão). Um teste inicial de coro
  falhou por procurar coluna na borda irregular da ilha externa; a
  busca foi corrigida para bem dentro da ilha e passou.
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 8.224.152 bytes), sem warnings na saída.
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou** sem nova instalação; `.exe`
  PE32+ x86-64 de 7.069.184 bytes.
- Benchmark headless (seed padrão, raio 4, melhor de 3): 81 chunks,
  56.383 quads, geração 3,49 ms/chunk, meshing 4,67 ms/chunk — a
  rodada não pesou a geração/meshing do principal.
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste em pasta temporária, presença de `endgame.rs`/`tests/final.rs`
  e do passo 10, ausência de `target/`/save/tmp no fonte e
  `sha256sum -c` OK):
  - `jogo-fonte-2026-12-12.zip` — 431.763 bytes, 68 arquivos.
    SHA-256: `d70c077abf9a57fb3b281979ccea2eb49e5941c1da188fd9a6b116973809b5f7`
  - `jogo-windows-2026-12-12.zip` — 2.835.300 bytes (`.exe` +
    `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `62f2aa87fa034d5c83e8e1e5f52f5f3a5ab179a5467fc1707bcc9e0a3c2d8b94`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **A janela nunca abriu nesta VM** (sem tela/GPU) e o **`.exe`
  nunca foi executado**: visual da ilha/estrelas/dragão/cristais,
  voo/mergulho na prática, clique de encaixar olho, barra do chefe,
  FPS na ilha e sensação da luta continuam só validados por teste de
  lógica e compilação — o teste do David no Windows
  (`TESTE-WINDOWS.md`, passo 10 novo) é o que valida.
- **Filtragem da modlist pelo David continua pendente**; dimensão
  final/chefe são base clássica que não muda com a filtragem.
- Contido de propósito: dragão sem pathfinding/pouso/animação
  complexa e sem renascer; cristal colocado pela paleta é decorativo
  e não cura (só os 10 da ilha contam na máscara); olho jogado não
  quebra; pérola/fruta sem o dano de queda clássico completo (pérola
  cobra 2 fixos); moldura final inquebrável; fortaleza/fortaleza
  infernal/ilha só carimbam em chunk novo, então área já editada de
  save antigo não ganha estrutura por cima; projétil em voo não
  persiste no save.

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`): abertura/FPS/sombra/
   F5-F9 e o passo 10 (F3/olho até a fortaleza, blaze/enderman,
   encaixar 12 olhos, ilha/estrelas/FPS, quebrar cristal, barra do
   dragão, cair no vazio, salvar no meio da luta, saída/ovo).
2. David filtrar a modlist (tirar/adicionar) para fechar os
   diferenciais (GTCEu x Modern Industrialization, magia/espaço/
   armas etc.).
3. Conforme a filtragem e o teste: renascer o chefe com cristais,
   curva/subida de correia, motor por cabo, tanque de fluido, padrão
   de máquina no autocrafting, ou a próxima camada do diferencial
   escolhido.

## 2026-12-12 (noite) — Biomas, clima e estruturas de bioma

David pediu para continuar enquanto dormia, com atualizações durante a
noite (celular no silencioso). Rodada de ambiente do mundo principal:
biomas, clima dinâmico e duas estruturas — sem copiar código/assets
da Mojang ou de mods, nomes/texturas próprios.

### O que foi feito
- `biome.rs` (novo) — biomas determinísticos por temperatura/umidade/
  continentalidade (fBm de escala de centenas de blocos, só seed +
  posição): planície, floresta, deserto, taiga nevada, selva, savana,
  praia, oceano e oceano profundo. Cor de vegetação/água/névoa como
  função contínua do clima (degradê na fronteira, sem degrau).
- `generation.rs` — continentalidade na altura (oceano profundo de
  verdade longe da costa, praia onde cruza o mar; spawn em terra
  firme, floresta a Y=35 na seed padrão); superfície/subsolo por bioma
  (areia/arenito no deserto, fundo de oceano em manchas de
  areia/cascalho/terra, neve no chão e gelo na água fria); árvores por
  bioma (carvalho, pinheiro em cone, selva alta, acácia de copa
  chata) e plantas (cacto 1–3, arbusto seco, grama alta, flor), tudo
  por posição de mundo com margem — copa cruzando chunk sem costura,
  nada dentro de vila/estrutura. Chance de vila recalibrada
  (85%→30%): com o terreno novo eram 63 vilas/144 regiões; agora são
  26/144 e a mais perto do spawn fica em (53, 75), ~81 blocos.
  Otimização: planos de vila/estrutura calculados uma vez por chunk
  (não centro por coluna) e continentalidade isolada — a primeira
  versão gerava a 19,6 ms/chunk, a final a 3,6 ms/chunk.
- Blocos 196–215 / itens 447–466 / tiles 149–171 (append-only):
  bloco/camada de neve, gelo, cacto (espeta), arbusto seco, troncos e
  folhas de pinheiro/selva/acácia, arenito, TNT, placa de pressão,
  caldeirão (vazio/com água), pedregulho musgoso, tábuas de pinheiro,
  grama alta, flor, bola de neve e pólvora (drop raro do zumbi, sem
  creeper ainda). Receitas clássicas: arenito, bloco de neve, tábuas
  por madeira, TNT, placa, caldeirão. Apoio/pop-off de planta, cacto,
  camada de neve e placa; folhas novas dropam muda/maçã como o
  carvalho. Paleta do criativo ganhou a página 8 (biomas).
- `meshing.rs` — tint de bioma no vértice (grama topo cheio/lateral
  parcial, folhas, plantas, água) via grade grossa de clima a cada 4
  blocos em coordenadas de mundo, interpolada e quantizada na chave
  do greedy: chunks vizinhos amostram as mesmas âncoras, sem costura
  de cor e sem perder a fusão. Snapshot tingido = síncrono tingido
  (teste). Névoa/céu tingidos pelo bioma na casca.
- `weather.rs` (novo) + casca — clima dinâmico só no principal:
  limpo/chuva/tempestade com durações sorteadas por RNG da seed
  (primeira chuva em poucos minutos, 1 em 4 chuvas vira tempestade),
  intensidade suave (céu escurece aos poucos, névoa fecha, sombra do
  sol some), raio visual (clarão + coluna de luz; **sem som — não há
  infraestrutura de áudio ainda e nada foi inventado**). Neve em bioma
  frio, deserto seco na tempestade, partículas com teto por preset
  (140/260/420) só sob céu aberto. Efeitos: chuva apaga fogo no
  jogador exposto, enche caldeirão exposto (balde tira/põe; um nível
  só), hostil não queima de dia sob chuva, tempestade deixa hostil
  nascer de dia, dormir limpa o tempo.
- `structures.rs` (novo) — duas estruturas determinísticas por região
  de 320 blocos, carimbo só em chunk novo: **templo do deserto**
  (pirâmide de arenito 13×13, câmara, 2 baús de saque modesto, placa
  de pressão sobre 3×3 de TNT enterrada — explosão contida de raio 3
  que preserva baú/bedrock, dano por distância; isqueiro na TNT
  também detona) e **navio naufragado** (casco de pinheiro submerso,
  proa quebrada, mastro, cabine, musgo, 2 baús). Medido na seed
  padrão: 8 templos e 13 navios em 256 regiões; o mais perto do spawn
  é um navio em (61, 394), ~390 blocos. Saque uma vez só (estado no
  save). F3 mostra bioma real com T/U, clima e estrutura mais perto.
- Save **v13**: clima global (tipo/tempo/RNG) + baús de estrutura
  entregues por dimensão; v1–v12 carregam com clima limpo e nenhum
  baú entregue. Chunk editado preservado; chunk não editado de save
  antigo regenera com os biomas novos (documentado no README).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **157/157 testes passaram** (148 anteriores
  + 9 novos em `tests/biomas.rs`: registros append-only/receitas,
  bioma determinístico/todos existem/spawn seguro/oceano profundo e
  praia coerentes, transição suave e sem costura (clima, tint, chunk
  regenerado idêntico, snapshot tingido = síncrono), vegetação/
  superfície por bioma (cacto/arbusto/arenito, pinheiro/neve/gelo,
  selva, savana, planície/floresta), clima determinístico e
  precipitação por bioma + raio, chuva apagando fogo/enchendo
  caldeirão/balde/hostil não queimando/cacto espetando, estruturas
  determinísticas no bioma certo com saque uma vez, explosão contida
  preservando baú/bedrock, save v13 com clima/estruturas e migração
  v12 montada na mão). Asserts antigos de versão/contagem atualizados
  (save 12→13, blocos 196→216). Distribuição medida na seed padrão
  (área 3200×3200): planície 21,2%, oceano 18,2%, taiga 14,5%,
  floresta 14,0%, selva 10,4%, deserto 9,2%, praia 6,0%, savana 4,6%,
  oceano profundo 1,9%; altura 15–50.
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 8.313.640 bytes), sem warnings na saída final.
- `cargo build --release --features render --target
  x86_64-pc-windows-gnu` — **compilou** sem nova instalação; `.exe`
  PE32+ x86-64 de 7.157.760 bytes.
- Benchmark headless (seed padrão, raio 4, melhor de 3, já com tint):
  81 chunks, 88.505 quads, geração 3,63 ms/chunk, meshing
  5,36 ms/chunk. Quads subiram vs. rodada anterior (56.383) porque o
  spawn virou floresta densa com plantas; geração ficou no mesmo
  patamar (3,49→3,63 ms/chunk).
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste, presença de `biome.rs`/`weather.rs`/`structures.rs`/
  `tests/biomas.rs` e do passo 11, ausência de `target/`/save/tmp no
  fonte e `sha256sum -c` OK):
  - `jogo-fonte-2026-12-12.zip` — 467.487 bytes, 72 arquivos.
    SHA-256: `be4d3d0ac13710130c48aee6b72d53fd3d7a`
  - `jogo-windows-2026-12-12.zip` — 2.875.103 bytes (`.exe` +
    `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `13f82634e360b7ac01470c51befa1d272f31c55a8248c514537dfa26b550aca6`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **A janela nunca abriu nesta VM** (sem tela/GPU) e o **`.exe`
  nunca foi executado**: visual dos biomas/tint, chuva/neve/raio,
  templo/navio, FPS na selva e na chuva por preset e sensação do
  clima continuam só validados por teste de lógica e compilação — o
  teste do David no Windows (`TESTE-WINDOWS.md`, passo 11 novo) é o
  que valida.
- **Filtragem da modlist pelo David continua pendente**; biomas/clima/
  estruturas são base clássica que não muda com a filtragem.
- Contido de propósito: sem som de chuva/trovão (sem infraestrutura
  de áudio), raio sem dano/fogo, caldeirão com um nível só, pólvora
  do zumbi (sem creeper), sem iglu/cabana de bruxa/ruína oceânica
  nesta rodada (duas estruturas bem feitas), templo/navio só
  carimbam em chunk novo, neve não acumula com o tempo e gelo não
  derrete, tint quantizado pode mostrar degrau sutil em degradê muito
  longo, e terreno não editado de save antigo muda com os biomas.

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`): abertura/FPS/sombra/
   F5-F9 e o passo 11 (F3/bioma, fronteira sem degrau, chuva/neve/
   raio e FPS na chuva por preset, caldeirão, templo/navio pelo F3,
   armadilha, salvar na chuva e baú sem reencher, save antigo).
2. David filtrar a modlist (tirar/adicionar) para fechar os
   diferenciais (GTCEu x Modern Industrialization, magia/espaço/
   armas etc.).
3. Conforme a filtragem e o teste: áudio (chuva/trovão/ambiente),
   iglu/cabana/ruína, renascer o chefe, ou a próxima camada do
   diferencial escolhido.

## 2026-12-12 (noite) — Áudio procedural próprio e leve

David dormindo, atualizações durante a noite (celular no silencioso).
Rodada só de áudio: nenhum arquivo de som de terceiros, tudo
sintetizado por código; nenhum código/assets/sons da Mojang ou de mods.

### O que foi feito
- `audio.rs` (novo) — núcleo puro e testável sem dispositivo:
  síntese por código (ruído com filtro de um polo, senoides com
  varredura e envelope exponencial), variação de altura/ruído por
  seed a cada toque (nunca idêntico; mesmo seed repete, para teste),
  normalização de pico (síntese nunca clipa). Sons: quebrar/colocar/
  bater/pisar por **material** (terra, areia, madeira, folhas, pedra,
  vidro, metal, neve, tecido — mapeado do ID do bloco), comer, dano,
  XP e subir de nível, clique de UI, porta, baú, zumbido discreto de
  fornalha/máquina, trovão (estalo + estrondo grave), ambiente diurno
  (passarinho) e noturno (grilo), mob passivo/hostil, portal, rugido
  do chefe e explosão.
- **Mixer próprio leve**: teto de 24 vozes simultâneas (cheio rouba a
  voz de efeito mais quieta/antiga; chuva e música nunca são
  roubadas), pan de potência constante, atenuação posicional
  1/(1+d/8) com corte em 48 blocos e pan pela direção do olhar,
  soft-clip na soma (nunca passa de 1.0). Chuva é loop de ruído
  filtrado de 2 s com crossfade circular (sem clique), ganho segue a
  intensidade do clima e abafa sob teto, só onde a chuva cai de
  verdade (bioma) e só no principal.
- **Música ambiente procedural contida**: progressão calma de 4
  acordes (Am7–Fmaj7–Cmaj7–G6), pad senoidal lento e notas esparsas
  da pentatônica, loop de 16 s com fade, volume baixo — e **desligada
  por padrão**, porque ninguém ouviu ainda; tecla **N** liga para o
  David aprovar ou reprovar.
- **Saída atrás de feature**: `audio` liga o cpal/WASAPI **só no
  Windows** (dependência target-específica; fora do Windows ou sem a
  feature compila como silêncio, sem exigir ALSA/headers nesta VM).
  Sem dispositivo, formato estranho ou erro de stream: imprime o
  motivo e o jogo segue sem som, nunca trava. Formatos f32/i16/u16
  tratados; síntese na taxa do dispositivo. O pacote Windows e os
  `.bat` compilam com `--features render,audio` (sem instalação
  extra para o David).
- **Controles e persistência**: **M** mudo, **[**/**]** volume mestre
  ±10%, **N** música; tudo persiste em `audio.cfg` (chave=valor,
  tolera lixo, valores limitados à faixa) ao lado de onde o jogo foi
  aberto e é recarregado na abertura.
- Ligações na casca: quebra (batida espaçada + som final por
  material), colocação (inclui laje fundindo), passos por superfície
  a cada ~2,2 blocos no chão, comer (R e botão direito), dano por
  queda de vida, XP/nível, clique de UI, porta do jogador (a que
  aldeão abre ficou silenciosa para não poluir), baú/fornalha abrindo, trovão com volume/pan pela posição
  do raio, ambiente dia/noite espaçado sem chuva, mob mais perto
  resmungando a cada ~3,5 s, fornalha acesa/máquina trabalhando a
  até 12 blocos, rugido do chefe espaçado na final, portal nas duas
  viagens, explosão de TNT/cristal e morte do dragão.
- `README.md` e `TESTE-WINDOWS.md` atualizados (passo 12 novo: ouvir,
  M/[ ]/N, persistência do `audio.cfg`, música para aprovar/reprovar).

### O que foi verificado de verdade (nesta VM Linux)
- `cargo test --release` — **165/165 passaram** (157 anteriores + 8
  novos em `tests/audio.rs`: duração/amplitude sem clipping/envelope
  de todos os sons, variação por seed, material por bloco, chuva e
  música em loop sem clique nas pontas, mixer com teto de vozes/pan/
  soft-clip/expiração, loop contínuo que suaviza e some,
  espacialização e config round-trip com lixo tolerado — tudo sem
  dispositivo). Dois bugs reais pegos e corrigidos pelos testes:
  seeds vizinhos colidiam no RNG (100 e 101 soavam idênticos) e o
  crossfade da chuva clicava no loop.
- `cargo build --release --features render` — **compilou** (Linux,
  binário de 8.361.304 bytes), sem warnings.
- `cargo build --release --features render,audio --target
  x86_64-pc-windows-gnu` — **compilou** com o cpal 0.15.3/WASAPI, sem
  nova instalação pesada; `.exe` PE32+ x86-64 de 7.258.112 bytes.
  Ou seja: a dependência de áudio **não** quebrou o build Windows,
  então ela entra ligada no pacote (feature continua existindo para
  compilar sem som se um dia precisar).
- **Pacotes regenerados** (conferidos com `unzip -l`, extração de
  teste, presença de `audio.rs`/`tests/audio.rs` e do passo 12,
  ausência de `target/`/save/`audio.cfg` no fonte e `sha256sum -c`
  OK):
  - `jogo-fonte-2026-12-12.zip` — 486.707 bytes, 75 arquivos.
    SHA-256: `0302fc34f8f36814c54eca639c26c543d80352d51ed81351a15d8c5d65ec5544`
  - `jogo-windows-2026-12-12.zip` — 2.919.504 bytes (`.exe` com áudio
    + `jogar-exe.bat` + README + TESTE-WINDOWS atualizados).
    SHA-256: `f20e35bb6a43163cc2c56cf6f8de4571c2d1dc73eedeed0a2aec85e8d2dba292`
  - Checksums em `SHA256SUMS-2026-12-12.txt`, ao lado dos zips.

### Limitações / o que NÃO foi verificado
- **O áudio nunca foi ouvido**: esta VM não tem caixa de som nem
  dispositivo; síntese/mixer/config só foram validados por teste de
  lógica e compilação (inclusive o cross-compile Windows com cpal).
  Timbre, volume relativo entre sons, chuva, trovão e principalmente
  a **música** (desligada por padrão) só o ouvido do David valida —
  `TESTE-WINDOWS.md`, passo 12. Se algum som ficar irritante, é
  ajuste de parâmetro em `audio.rs`, não retrabalho.
- **A janela continua nunca tendo aberto nesta VM** e o **`.exe`
  nunca foi executado**: abertura, FPS, sombra, biomas/clima e agora
  a saída de áudio de verdade no Windows/GTX 1650 dele continuam
  pendentes do teste dele.
- **Filtragem da modlist pelo David continua pendente**; áudio é base
  que não muda com a filtragem.
- Contido de propósito: sem reverb/oclusão por parede (só distância
  e pan), sem som de nadar/queima contínua/aldeão falando, porta que
  aldeão abre é silenciosa, trovão sem atraso pela distância, música
  é um loop só de 16 s (sem variação por bioma/dimensão).

### Próximos passos sugeridos
1. David testar no Windows (`TESTE-WINDOWS.md`): abertura/FPS/sombra/
   F5-F9, passo 11 (biomas/clima/estruturas) e passo 12 (áudio:
   linha `Audio: saida aberta`, materiais, M/[ ]/N, persistência,
   música para aprovar ou reprovar). Qualquer som estranho, anotar
   qual e quando.
2. David filtrar a modlist (tirar/adicionar) para fechar os
   diferenciais (GTCEu x Modern Industrialization, magia/espaço/
   armas etc.).
3. Conforme a filtragem e o teste: ajustar timbres/volumes pelo
   ouvido dele, iglu/cabana/ruína, renascer o chefe, ou a próxima
   camada do diferencial escolhido.

## Casca do jogo e experiência de abertura — 2026-12-12 (madrugada)

Rodada da casca: o jogo não abre mais direto no survival; abre numa
tela inicial própria, com mundos múltiplos, pausa, configurações,
morte/respawn, carregamento e erro amigável. Título provisório
**VOXEL DO DAVID** (constante `GAME_TITLE` em `src/shell.rs`, fácil de
trocar quando o David escolher o nome definitivo).

### O que entrou

- **Tela inicial** (`src/render/shell_ui.rs` + layouts puros em
  `src/shell.rs`): panorama do terreno gerado orbitando devagar ao
  fundo (câmera própria, sem HUD de survival), título com sombra e
  filete dourado, botões **Jogar, Novo mundo, Configurações, Sair**,
  navegação por mouse (hover/clique) e teclado (setas/W-S + Enter).
  Sem nenhum mundo salvo, Jogar fica desabilitado e nada trava.
- **Mundos múltiplos**: cada mundo em `mundos/<slug>/` com
  `mundo.dvxl` + `meta.cfg` (nome/seed/modo). Criar com nome e seed
  digitável (número ou texto — texto vira seed por FNV-1a+splitmix
  documentado; vazia = aleatória) e modo survival/criativo; listar
  com nome, modo, seed, data e tamanho; abrir (clique duplo na linha
  ou Enter); apagar só com confirmação. Nome de pasta sanitizado
  (acentos dobrados, traversal neutralizado, reservados do Windows
  protegidos, slug único com -2/-3). O save antigo solto
  `mundo.dvxl` é **copiado** para `mundos/mundo-antigo/` na primeira
  abertura — o original nunca é apagado nem sobrescrito, e a
  migração é idempotente.
- **Pausa de verdade**: Esc no jogo abre o menu (Continuar,
  Configurações, Salvar e sair para o título) e o update para —
  mundo, mobs, clima, fluidos e streaming congelam. Fechar a janela
  jogando/pausado salva o mundo atual antes.
- **Configurações persistidas** em `configuracoes.cfg`: preset
  gráfico, raio, volume, mudo, música liga/desliga + volume,
  sensibilidade do mouse, FOV, inverter Y e dificuldade. O
  `audio.cfg` antigo é importado na primeira vez e mantido em
  sincronia (teclas rápidas P/+/-/M/[ ]/N continuam valendo e
  atualizam o arquivo). Arquivo com lixo/NaN é tolerado e limitado.
- **Dificuldade simples e documentada**: pacífico = nenhum hostil
  nasce nem machuca (hostis vivos somem ao ligar; passivos continuam);
  fácil = dano hostil ×0,5, teto de hostis 6; normal = ×1, teto 12;
  difícil = ×1,5, teto 18. Vale para mob, contato do chefe e
  projéteis hostis; queda/lava/fogo/fome não mudam.
- **Morte/respawn**: morrer solta itens/XP onde caiu, abre a tela de
  morte (Renascer no spawn/cama ou Salvar e sair) com o mundo parado
  atrás. **Carregamento simples** ao criar/abrir mundo e ao trocar de
  dimensão (a tela desenha antes do trabalho pesado). **Save
  corrompido** vira tela de erro amigável e o arquivo fica intacto —
  nunca é apagado nem sobrescrito pelo erro.
- Testes novos `tests/casca.rs` (16): sanitização, seed digitada,
  lista/criação/exclusão de mundos em pasta temporária, migração do
  save antigo por cópia, configurações ida-e-volta/clamp/ajuste,
  dificuldade (multiplicador/teto/spawner com teto 0), navegação e
  layouts dos menus.

### Verificação real desta rodada

- `cargo test --release`: **181/181** (165 anteriores + 16 da casca).
- `cargo build --release --features render,audio`: compilou (Linux).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; `.exe` de 7.366.144 bytes.
- Pacotes regenerados e checksums atualizados (ver
  `SHA256SUMS-2026-12-12.txt`).

### Limitações honestas

- **A janela nunca abriu nesta VM** (sem tela/GPU): telas, panorama,
  navegação e pausa só foram validados por compilação e testes de
  lógica/layout — o visual de verdade é o teste do David no Windows
  (`TESTE-WINDOWS.md`, passo 13).
- **O `.exe` nunca foi executado** e **o áudio nunca foi ouvido**
  (música continua desligada por padrão até ele aprovar).
- **Teste no Windows e filtragem da modlist continuam pendentes.**
- Contido de propósito: sem ícone próprio, sem tela de créditos, sem
  renomear mundo pela interface, carregamento é uma tela simples
  (sem barra de progresso real por chunk), panorama usa o mundo de
  fundo padrão (não o último mundo jogado).

### Próximos passos sugeridos

1. David testar no Windows: passo 13 (título, criar/listar/apagar
   mundo, pausa congelando, configurações persistindo, morte,
   carregamento) + passos anteriores (FPS/sombra/biomas/áudio).
2. David escolher o nome definitivo do jogo (troca de uma constante)
   e filtrar a modlist para fechar os diferenciais.

## 2026-12-12 (madrugada) — Alquimia e efeitos: suporte de poções, efeitos reais, aranha/coelho/ghast, save v14

Rodada pedida pelo David antes de dormir, com atualizações durante a
noite (celular no silencioso). Mecânicas no modelo clássico, código,
nomes e texturas próprios, sem copiar código/assets da Mojang ou de
mods. Lógica pura em `src/alchemy.rs`, separada da renderização.

### O que entrou

- **Suporte de poções funcional**: receita vara de blaze sobre 3
  pedregulhos, tela própria (ingrediente em cima, pó de blaze ao lado,
  3 garrafas embaixo, barra de progresso, cargas e dica do próximo
  passo), shift-clique para o slot certo, 1 garrafa por slot sempre
  (conservação: pilha de garrafas nunca é destruída pelo preparo).
  Cada passo leva 20 s, prepara com a tela fechada, 1 pó de blaze =
  20 preparos; ingrediente e carga só são gastos na conclusão e só a
  garrafa que transforma muda. Quebrar dropa o conteúdo.
- **Garrafa de vidro** (3 vidros em V = 3), enche mirando água sem
  consumir a fonte ou no caldeirão com água (esvazia o caldeirão, sem
  níveis parciais). **Beber** segurando botão direito por 1,6 s com
  barra no HUD; soltar/trocar de slot cancela sem consumir; garrafa
  vazia volta. **Arremessável** voa como projétil, quebra em bloco ou
  mob e aplica em área de 4 blocos com força por distância, no jogador
  e nos mobs (cura/dano/veneno em mob funcionam; veneno em mob mata).
- **Poções e efeitos reais**: cura/dano instantâneos, regeneração,
  força, velocidade, salto, resistência ao fogo (lava/fogo não
  machucam), visão noturna (clareia céu/névoa/luz só no desenho, pisca
  no fim), respiração aquática (ar não gasta), fraqueza, veneno (para
  em 1 de vida no jogador) e lentidão. Caminho clássico água +
  verruga = estranha, ingrediente do efeito, redstone alonga, pedra
  luminosa sobe nível II, pólvora arremessa (75% da duração), olho
  fermentado corrompe (velocidade→lentidão, cura/veneno→dano,
  água/estranha→fraqueza). Ícones com nome/nível/tempo no canto do
  HUD. Maçã dourada dá regeneração II por 5 s.
- **Ingredientes e mobs contidos**: verruga infernal nasce madura na
  areia de almas do infernal e cultiva nela (2–4 madura); cenoura e
  melancia na roça da vila e em trocas (fazendeiro cenoura/fatia,
  clérigo garrafa/baiacu), cenoura planta na terra arada, semente de
  melancia da fatia, caule maduro gera bloco ao lado, 9 fatias = bloco,
  cenoura/melancia dourada/reluzente com 8 pepitas; **aranha** nova no
  escuro dropa olho garantido + fio (sem escalar parede ainda);
  **coelho** passivo pulando de dia dropa carne (assa) e pé raro
  (10%); **ghast** voador novo no infernal mantém distância, atira
  bola de fogo e dropa lágrima garantida; baiacu em baú de navio e no
  clérigo nível 5. Substituições documentadas: olho fermentado com
  fungo infernal (sem cogumelo ainda), creme de magma com bloco de
  magma + pó (sem slime ainda).
- **Save v14**: efeitos ativos do jogador com tempo restante e resto
  do pulso, conteúdo/cargas/progresso de cada suporte por dimensão
  (ativa e inativas). Saves v1–v13 carregam sem efeitos/suportes.
- Testes novos `tests/alquimia.rs` (14): IDs ida-e-volta sem duplicar,
  grafo de receitas, modificadores, suporte conservando itens,
  efeitos/expiração/sem rebaixar, beber/veneno, fogo/água,
  arremessável em área, crafting/fornalha, agricultura nova, drops e
  ghast atirando, fontes (vila/navio/infernal), HUD e save v14.

### Verificação real desta rodada

- `cargo test --release`: **195/195** (181 anteriores + 14 de alquimia).
- `cargo build --release --features render,audio`: compilou (Linux).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; `.exe` de 7.451.136 bytes.
- Pacotes regenerados e checksums atualizados (ver
  `SHA256SUMS-2026-12-12.txt`).

### Limitações honestas

- **A janela nunca abriu nesta VM** (sem tela/GPU): tela do suporte,
  ícones de efeito, visão noturna e modelos de aranha/coelho/ghast só
  foram validados por compilação e testes de lógica/layout — o visual
  de verdade é o teste do David no Windows (`TESTE-WINDOWS.md`,
  passo 14).
- **O `.exe` nunca foi executado** e **o áudio nunca foi ouvido**
  (música continua desligada por padrão até ele aprovar).
- **Teste no Windows e filtragem da modlist continuam pendentes.**
- Contido de propósito: sem cogumelo/slime/pesca ainda (substituições
  acima), aranha sem escalar parede, caldeirão sem níveis parciais,
  sem partículas de efeito nem animação de gole além da barra, ghast
  sem explosão de terreno (bola de fogo só machuca/empurra).

### Próximos passos sugeridos

1. David testar no Windows: passo 14 (suporte, beber/arremessar,
   efeitos, mobs novos, save com efeito ativo) + passos anteriores.
2. David escolher o nome definitivo do jogo e filtrar a modlist para
   fechar os diferenciais (GTCEu × Modern Industrialization, magia,
   espaço, armas).

## 2026-12-12 (manhã) — Chefe wither, farol e élitros: save v15

### O que entrou

- **Esqueleto wither** na plataforma da fortaleza infernal: mob alto
  (2,4) e escuro com espada de pedra no modelo de caixas, dano 5 e
  **murcha** de 10 s ao bater. Dropa osso (0–2), carvão (0–1) e
  **crânio wither raro (2,5%)**; 5 de XP. Teto próprio de 3 na
  fortaleza, além do teto de hostis da dificuldade. Efeitos novos no
  fim da tabela (IDs estáveis): **murcha** (pode matar, diferente do
  veneno), **pressa** (+20%/nível de velocidade de quebra, ligado na
  quebra de verdade) e **resistência** (−20%/nível de dano recebido).
- **Invocação e chefe wither** (`src/wither.rs`, lógica pura): T de
  areia de almas (4) + 3 crânios em cima invoca ao colocar o último
  crânio, nos dois eixos; um chefe por dimensão (com um vivo o T fica
  intacto). Nasce carregando 3,5 s invencível e explode ao terminar.
  300 de vida, barra de vida no topo, voa atrás do alvo mais próximo
  entre jogador/aldeão/golem sem pathfinding, contato 8 + murcha +
  empurrão, **crânios explosivos** (8 + murcha, quebram bloco em raio
  contido e acertam aldeão/golem também). Abaixo de meia vida ignora
  dano de projétil — ainda não há arco, mas poção arremessável de dano
  já respeita a regra. Morte dropa **estrela do vazio** + 50 de XP.
  Destruição configurável pela dificuldade: pacífico não quebra nem
  ataca, fácil inicial 2/crânio 1, normal 3/1, difícil 3/2; dano
  escala como o dos outros hostis. Modelo próprio de três cabeças.
- **Farol** (`src/beacon.rs`): receita vidro/estrela/obsidiana,
  pirâmide de blocos minerais 3×3/5×5/7×7/9×9 (ferro/ouro/diamante/
  esmeralda misturados; blocos de ouro/diamante/esmeralda novos,
  9 = bloco e desfaz), céu livre acima, luz 15 e **feixe vertical**
  até o teto do mundo. Escolha contida sem tela nova: clique com item
  de pagamento (barra de ferro/ouro, diamante, esmeralda) consome 1 e
  gira a escolha liberada; sem pagamento mostra estado. Velocidade/
  pressa nível 1 alcance 20, resistência 2/30, força 3/40,
  regeneração 4/50; nível 4 tem efeito II e variantes com regeneração
  secundária. Reaplica a cada segundo em quem está no alcance.
- **Élitros contidos** (`src/flight.rs` + física): sem navio/cidade do
  fim ainda, ficam no **baú no centro de cada ilha externa** (pedestal
  de pedra do vazio, saque uma vez só: élitros + 8 foguetes + 4 frutas
  do coro + 2 diamantes). Equipam no peito (0 de armadura, durabilidade
  432), **Espaço no ar abre as asas**, planar segue o olhar (mergulhar
  acelera, subir afunda), **foguete de papel** (papel + pólvora = 3) no
  botão direito dá empurrão de 1,2 s e ganha altura; fora do planar
  não consome. Gasta 1 de durabilidade/s planando, para em 1, pouso
  planando seguro (só mergulho rápido machuca).
- **Save v15**: chefe wither vivo (vida/posição/velocidade/carga) e
  faróis (posição/efeito/regeneração secundária) por dimensão, ativa e
  inativas. Saves v1–v14 carregam sem chefe/sem escolha de farol;
  migração v14 montada à mão nos testes. Planando não persiste.
- Testes novos `tests/wither_farol_voo.rs` (9): IDs/receitas,
  murcha/pressa/resistência, esqueleto e drop raro, invocação nos dois
  eixos, chefe em lógica pura, pirâmide/alcance/céu, planar/foguete,
  baú de ilha externa e save v15 + migração v14.

### Verificação real desta rodada

- `cargo test --release`: **204/204** (195 anteriores + 9 novos).
- `cargo build --release --features render,audio`: compilou (Linux).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; `.exe` de 7.516.160 bytes.
- Pacotes regenerados e checksums atualizados (ver
  `SHA256SUMS-2026-12-12.txt`).

### Limitações honestas

- **A janela nunca abriu nesta VM** (sem tela/GPU): modelos do chefe/
  esqueleto, feixe do farol, planar e barra do chefe só foram
  validados por compilação e testes de lógica — o visual de verdade é
  o teste do David no Windows (`TESTE-WINDOWS.md`, passo 15).
- **O `.exe` nunca foi executado** e **o áudio nunca foi ouvido**
  (música continua desligada por padrão até ele aprovar).
- **Teste no Windows e filtragem da modlist continuam pendentes.**
- Contido de propósito: sem arco ainda (resistência a projétil vale
  para poção arremessável e fica pronta), chefe sem pathfinding e com
  destruição menor que a clássica, um chefe por dimensão; farol sem
  tela própria (pagamento gira a escolha) e feixe sólido fino só
  dentro dos chunks carregados; élitros sem navio do fim (baú de ilha
  externa), sem modelo de asas em primeira pessoa e sem reparo ainda.

### Próximos passos sugeridos

1. David testar no Windows: passo 15 (esqueleto, invocação/luta,
   farol, élitros/foguete, save) + passos anteriores, anotando FPS.
2. David escolher o nome definitivo do jogo e filtrar a modlist para
   fechar os diferenciais (GTCEu × Modern Industrialization, magia,
   espaço, armas).

## 2026-12-12 (manhã) — Janela branca no Windows: causa achada e corrigida + log de diagnóstico

Sintoma relatado pelo David às 10:42: abrir o `jogo-voxel-david.exe`
no Windows 11 abria o terminal, uma janela branca por cima, ~2 s e
fechava tudo. A foto do terminal (10:46) trouxe a causa exata: áudio
abriu normal (48000 Hz, 2 canais) e depois
`thread 'main' panicked ... wgpu error: Validation Error ... In
Device::create_sampler, label = 'atlas-sampler', Invalid filter mode
for minFilter: Nearest. When anisotropic clamp is not 1 (it is 4),
all filter modes must be linear.`

### Correção (prioridade)

- O sampler do atlas pedia `anisotropy_clamp = 4` com mag/min
  `Nearest` (preset Bonito = 4, Ultra = 8) — combinação inválida no
  wgpu, panic antes do primeiro frame. Para manter a textura
  pixelada nítida, o atlas agora usa `Nearest` com
  `anisotropy_clamp = 1` em **todos** os presets (Leve/Bonito/Ultra);
  anisotropia > 1 exigiria tudo `Linear` e borraria o pixel.
- Auditoria: só existiam dois `create_sampler` no projeto (atlas e
  sombra). Os dois agora nascem de configuração pura em `src/perf.rs`
  (`GraphicsSettings::atlas_sampler`/`shadow_sampler` +
  `SamplerConfig::is_valid_wgpu`), com um único construtor de cada em
  `render/mod.rs`; combinação inválida futura é forçada para
  anisotropia 1 com aviso no log em vez de derrubar o jogo.
- Teste de regressão novo em `tests/perf_visual.rs`
  (`samplers_de_todos_os_presets_sao_validos_no_wgpu`): valida os três
  presets e confirma que a combinação exata que quebrou é detectada.

### Endurecimento de inicialização (para nunca mais fechar calado)

- `src/diag.rs` novo: `jogo.log` ao lado do executável desde o
  primeiro instante (fallback: pasta atual, depois temp; rotação para
  `jogo.log.old` acima de ~2 MB), com timestamp, etapa de
  inicialização, adapter/backend escolhido e panic hook com mensagem,
  local, thread, etapa e backtrace.
- `main.rs`: pasta de trabalho = pasta do `.exe`; `catch_unwind` em
  volta do jogo; erro/panic mostra mensagem amigável, pede o
  `jogo.log` e espera Enter antes de fechar (`JOGO_SEM_PAUSA=1`
  desliga a pausa). Release com `panic = "unwind"`, `strip = false`,
  `debug = 1` para backtrace legível.
- GPU (`render/mod.rs`): tenta backends em ordem **DX12 → Vulkan →
  OpenGL/GL**, cada tentativa logada e protegida por `catch_unwind`;
  adapter high-performance → low-power → fallback de software; loga
  nome/backend/driver/limites; usa os limites do próprio adapter;
  listas vazias de formato/alpha/present-mode não panican mais;
  `on_uncaptured_error` e device-lost vão para o log; error scopes de
  validação/OOM em volta da criação de surface/shaders/atlas/
  pipelines, para um backend ruim cair para o próximo em vez de
  matar o processo. Sem `expect` no caminho de abertura.
- Áudio nunca derruba: abertura do cpal/WASAPI sob `catch_unwind`,
  erro de dispositivo/stream/config vira log e segue sem som,
  callback de áudio protegido e lock envenenado recuperado.
- `TESTE-WINDOWS.md`, `README.md` e `jogar-exe.bat`: instrução de
  enviar o `jogo.log` da pasta do executável se fechar de novo.

### Verificação real desta rodada

- `cargo test --release`: **205/205** (204 anteriores + 1 regressão
  de sampler).
- `cargo build --release --features render,audio`: compilou (Linux).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou. Com `debug = 1` o `.exe` inchou para 59 MB; voltou para
  `debug = 0` mantendo `strip = false` (símbolos para backtrace sem
  tabelas de linha — o panic já grava arquivo:linha no log).
- Pacotes fonte/Windows, checksums e executável solto em `entrega/`
  regenerados.

### Limitações honestas

- A causa do fechamento está provada pela foto do terminal e a
  correção é direta, mas o jogo **ainda não abriu no Windows do
  David**: pode existir um segundo problema atrás do primeiro (o
  panic acontecia antes do primeiro frame). Se fechar de novo, o
  `jogo.log` mostra a última etapa e o erro exato.

## 2026-12-12 — Interface: fonte 5x11 com acentos e menus sem sobreposição

Feedback real do David com foto das Configurações em 1280x720
(11:42): o jogo abriu e o panorama atrás estava bonito, mas a fonte
3x5 ampliada e o painel estreito deixavam tudo bagunçado — título
CONFIGURACOES sobre o texto de ajuda e rótulo sobre o valor em
várias linhas (MUSICA+DESLIGADA, VOLUME DA MUSICA+%, etc.), sem
acentos.

### O que foi feito
- **Fonte bitmap 5x11 própria** em `hud.rs` (nenhum asset de
  terceiros): maiúsculas, minúsculas com descendentes, dígitos,
  pontuação e acentos do português (á à â ã é ê í ó ô õ ú ç e
  maiúsculas), sombra sutil de um pixel para ler sobre o mundo.
  `text_width` conta caracteres, não bytes; `fit_px_h`/
  `push_text_fitted` encolhem o texto para caber na caixa em vez de
  estourar por cima do vizinho. Números de pilha/XP usam a mesma
  fonte (a 3x5 saiu).
- **Painel largo** (`menu_panel_rect`, ~666 px em 1280x720 contra
  ~310 px antes) para mundos/criar/configurações, título e ajuda em
  linhas separadas com respiro, linhas de configuração largas com
  rótulo à esquerda e valor à direita e `px_h` calculado do texto
  real (`settings_row_text_px`). Tela de configurações virou
  geometria pura em `shell::build_settings_screen`.
- Textos acentuados em toda a interface (CONFIGURAÇÕES, GRÁFICOS,
  MÚSICA, VISÃO, NÃO, PACÍFICO/FÁCIL/DIFÍCIL, VOCÊ MORREU, NÍVEL,
  SUPORTE DE POÇÕES, GRAVAR PADRÃO...), subtítulos em caixa normal e
  nome de mundo exibido na caixa que ele digitou.
- HUDs de terminal/CPU/comércio/encantamento/alquimia/bigorna/
  máquina: títulos, status, rodapés e linhas longas encolhem para
  caber no painel; nome do item no terminal reserva o espaço da
  quantidade. Barra do chefe desceu um pouco para o nome caber.
- **Prévia headless** `src/bin/preview_ui.rs`: rasteriza as telas
  (configurações/título/pausa/amostra da fonte) em PPM 1280x720 sem
  GPU. Conferida visualmente nesta VM: sem sobreposição, acentos
  legíveis. PNGs salvos em `previa-configuracoes.png` e
  `previa-fonte.png` na pasta do projeto. (A diagonal fina no fundo
  da prévia é artefato do rasterizador da prévia, não do jogo.)

### Verificação real desta rodada
- `cargo test --release`: **212/212** (205 anteriores + 7 novos em
  `tests/interface.rs`: cobertura da fonte, largura por caracteres,
  rótulo/valor das configurações sem se tocar em 6 aspects
  incluindo 1280x720, painel/título/ajuda sem sobreposição, rótulos
  de botão cabendo, geometria das configurações e HUDs com texto
  longo dentro da tela).
- `cargo build --release --features render,audio`: compilou (Linux).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; pacotes fonte/Windows, checksums e executáveis em
  `entrega/` (`jogo-voxel-david-corrigido.exe` e
  `jogo-voxel-david.exe`) regenerados.
- `TESTE-WINDOWS.md` ganhou o **passo 16** (conferir a interface
  nova e mandar foto nova das Configurações).

### Limitações honestas
- A prévia headless prova o layout da geometria pura, mas **não é a
  tela no Windows do David**: fonte/renderização na GPU dele, FPS e
  o panorama atrás do painel só a foto nova dele confirma.
- Digitar nome/seed continua só com letras sem acento (teclado);
  acento aparece nos textos do jogo e em nomes já salvos.
- Filtragem da modlist continua pendente.

## Reforma visual e animações (2026-12-12, feedback real do David)

Feedback dele jogando: "a textura ta bem feia e simples no jogo tbm, e
sem animação nenhuma"; depois "ta melhorando, só precisa refinar mais
as texturas, quero bem detalhado" e "a textura dos itens em inventario,
hud, barra de vida e fome ainda estão bem ruins tambem". Régua dele:
Minecraft Java vanilla sem mods, gráficos no máximo, roda acima de
120 FPS fácil no PC dele (GTX 1650 4 GB) — nosso jogo nativo mira
qualidade pelo menos comparável mantendo desempenho igual ou melhor.
FPS real dele antes da reforma: batendo 180 (teto do monitor), F3 com
147 FPS/6,8 ms no Bonito (raio 6, sombra 1024).

### Texturas (64×64, variantes por posição)
- Tiles subiram de 16×16 para **64×64** (desenho-base 32×32 + passe de
  detalhe fino de 1 px por material: fibras, veios, micro-rachaduras,
  grãos, nós, pregos, brasas). Paleta natural sem neon (grama média
  ~#6c974a), ruído periódico em 3 escalas (sem emenda), lateral da
  grama com faixa irregular/raízes, casca com placas/sulcos/nós, topo
  com anéis, folhas com aglomerados e **furos transparentes (~11%)**,
  minérios com veios encravados dessaturados, lã bege com mechas.
- **Variantes por posição**: 28 tiles naturais repetidos ganharam 3
  desenhos extras cada (mesma paleta, ruído deslocado); o fragment
  shader escolhe pela hash da célula do bloco (estável entre
  chunks/saves) sem quebrar o greedy meshing — no meshing os quads
  explodiam (plataforma 4×4 de grama: 40 quads em vez de 6). Atlas: 249 tiles base
  (inclui 4 de rachadura de quebra) + 84 variantes = **333 camadas**,
  ~7 MB de VRAM com mips. Mips com média premultiplicada por alpha +
  reforço de cobertura (copa não some longe nem ganha franja preta).
- Sampler continua **Nearest + anisotropia 1** (teste travando; foi a
  causa do primeiro crash). Tiles legados de itens/máquinas (~180)
  reaproveitam o desenho 16×16 com dessaturação/teto de croma/grão —
  coerentes, mas menos detalhados que os de mundo (próximo alvo).

### Céu, luz e sombra
- Novo passe de céu (shader fullscreen): gradiente horizonte→zênite,
  sol com disco+halo, lua oposta, estrelas com cintilação, nuvens fbm
  em camadas com deriva/silver lining (Leve desliga), brilho de
  amanhecer/entardecer, dither anti-banding, mesmo tonemap do mundo.
- Sombra do sol bem mais visível: piso 0,35→0,22 e força 0,85 no
  Bonito (sombra cheia ~0,34 da luz do céu, era ~0,51), normal bias,
  fade na borda do shadow map. Saturação perto do neutro
  (1,00/1,04/1,08), tonemap de ombro suave, névoa na cor do horizonte.
- Água com correnteza/ondulação no shader + brilho especular do sol e
  fresnel; lava com deslize/pulso; lâmpada/pedra luminosa emissivas.
- **Preset Bonito subiu** com a folga medida: raio 6→**7**, sombra
  1024/64→**1536/80**. Leve continua a saída (sem sombra/vento/nuvens,
  partículas 200); Bonito partículas 600, Ultra 1200.

### Animações
- **Mão/item em primeira pessoa**: braço + item segurado (bloco vira
  cubinho), balanço ao andar, golpe ao quebrar/colocar/atacar (0,25 s),
  mergulho ao pousar e ao trocar de slot, idle sutil. Passe próprio
  com profundidade limpa (não entra na parede).
- **Rachadura progressiva** ao quebrar (overlay de 4 estágios).
- **Partículas** com teto por preset: quebrar (28 fragmentos do tile
  do bloco), colocar, pousar (anel de poeira), correr (passos), acertar
  mob; quicam/assentam no chão e somem com fade.
- **Mobs animados**: pernas/braços girando no pivô com amplitude pela
  velocidade (quadrúpedes em diagonal), zumbis/pigzombies/wither
  skeleton com braços esticados, golpe, respiração/idle, corpo sobe e
  desce. Drops giram e flutuam. **Vento** no vertex shader: folhas e
  plantas balançam leve (também na sombra), desligado no Leve.

### HUD e inventário
- **Ícones pixel-art próprios 16×16** por item (30 padrões: ferramentas
  diagonais com cabo/brilho, comidas, barra, gema, pó, balde, poção,
  livro, armadura, arco/flecha, ovo, osso, papel, planta, célula tech)
  com contorno/sombreamento/especular; **bloco vira miniatura
  isométrica** (topo com a cor do topo — grama verde em cima).
- Moldura de slot com bevel/gradiente, selecionado dourado pulsante,
  encantado roxo com faíscas; **corações e coxinhas refeitos** com
  contorno/brilho e metade legível; barra de XP e de quebra com
  gradiente/segmentos; mira com contorno; **bolhas de ar** submerso;
  efeitos com símbolo próprio por tipo.

### Prévias headless (conferidas visualmente nesta VM)
- `previa-texturas.png` — folha de contato de todos os tiles +
  variantes (2116×3040).
- `previa-hud.png` e `previa-hud-inventario.png` — HUD survival e
  inventário com itens variados (1280×720).

### Limitações honestas
- Nada disso foi visto ainda no Windows do David: sinal de rotação de
  membros/mão, cor do céu com tint de bioma/clima, acne/peter-panning
  da sombra e FPS final só a foto/F3 dele confirma.
- Variantes são escolhidas no shader só em face de bloco (plano em
  coordenada inteira); entidade/drop usa o tile-base.
- Cabeça dos mobs ainda não gira com o idle (pernas/braços/corpo sim);
  tiles de itens/máquinas menos detalhados que os de mundo.

### Verificação real da reforma visual
- `cargo test --release`: **259/259** (212 anteriores + 47 novos:
  visual_texturas 13, visual_anim 19, visual_hud 9, visual_ceu 6;
  testes antigos atualizados p/ tiles 64×64, raio 7 do Bonito,
  moldura dourada e SlotView com ícone). Inclui validação naga dos
  shaders (mundo/sombra/HUD/céu) e sampler Nearest+anisotropia 1.
- `cargo build --release --features render,audio`: compilou (Linux).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; executável de 12.767.833 bytes em `entrega/`
  (`jogo-voxel-david-corrigido.exe` e `jogo-voxel-david.exe`), pacotes
  fonte/Windows e checksums regenerados e verificados (`unzip -t`).
- Bench headless (seed 20261212, raio 7): 225 chunks, 234.982 quads
  (1.044/chunk), geração 3,78 ms/chunk, meshing 6,12 ms/chunk nesta
  VM — variantes no shader não inflam quads.
- `TESTE-WINDOWS.md` ganhou o **passo 17** (comparar a vista da
  floresta, F3 nos presets, mão/rachadura/partículas, inventário/HUD,
  mobs, água/vento/noite).

## Correção: mundo sumido + faixa no topo, texturas 16-bit e itens 3D (2026-12-12, tarde)

Feedback real do David com vídeo logo após a reforma visual: "textura
ta bugada", "quando movo o mouse pra baixo aquela faixa de cima
aparece", "não ta renderizando nada tambem" — só céu, sol, nuvens e
HUD; ao olhar para baixo surgia no topo uma faixa larga com textura
de lava/minérios.

### Causa exata e correção
O passe da mão/item (viewmodel, novo na reforma visual) reutilizava o
`uniform_buffer` do mundo: escrevia os uniforms da mão com
`queue.write_buffer` depois de gravar o passe do mundo no encoder,
mas antes do `submit`. No wgpu, `write_buffer` não faz parte do
encoder — ele executa antes do próximo submit, então a última
escrita valia para o encoder inteiro e **o mundo era desenhado com a
projeção da mão** (câmera na origem, far 10). O terreno sumia e só a
geometria perto da origem sobrevivia à projeção: a faixa de
lava/minérios no topo, que o frustum culling (correto, com a câmera
de verdade) incluía/excluía conforme o pitch. Nos menus o viewmodel
está vazio, por isso o panorama renderizava. Não era limite de
camadas do atlas (333 ≪ 2048 do DX12/Vulkan na GTX 1650), nem
variante por hash, nem ordem céu/mundo.

Correção: buffer e bind group próprios para o viewmodel
(`viewmodel_uniform_buffer`/`viewmodel_bind_group`), escritos junto
dos outros uniforms antes do submit; `apply_graphics_settings`
recria os dois bind groups. Auditoria: cada buffer agora é escrito
uma única vez por frame. Regressão em
`tests/regressao_mundo_viewmodel.rs` (buffer separado, pose da mão
na tela nos extremos de swing/aspecto, camadas do atlas e mapa
tile→índice do shader, paleta 16-bit, ícone 3D).

### Texturas 16-bit (pedido do David: menos "8 bits", mais "16 bits")
- Rampa de **5 tons** por superfície (sombra fria azul/roxo, dois
  tons intermediários, luz quente) em vez de rampa de 3.
- Grão fino suave (ruído interpolado) em vez de sorteio por pixel.
- Acabamento no detalhe 64×64: gradiente de volume por ruído largo,
  sombra esfriando / luz esquentando, e **paleta quantizada RGB555
  com dithering ordenado de Bayer 4×4** — tons intermediários pelo
  dither, como na pixel art de SNES. Sem custo de FPS (só geração).
- Folha de contato regenerada: `previa-texturas.png`.

### Itens com volume 3D (pedido do David)
- Bloco no slot: faces isométricas com **gradiente por vértice**
  (luz no alto, sombra descendo), arestas iluminadas e **sombra de
  contato** sob o cubo.
- Ferramenta/material/comida: **parede extrudada** escura deslocada
  (espessura + sombra no slot) e **bevel** de luz/sombra nas bordas
  horizontais da silhueta.
- Mão e item dropado: sombreamento por face diferenciado
  (frente/esquerda mais claras, trás/direita mais escuras).
- Prévias regeneradas: `previa-hud.png`, `previa-hud-inventario.png`.
  Custo conferido: HUD survival 10.980 vértices, inventário cheio
  31.194 (tetos 12.000/34.000, buffer 65.536).

### Verificação real
- `cargo test --release`: **264/264** (259 + 5 de regressão novos).
- `cargo build --release --features render,audio`: compilou (Linux;
  2 warnings pré-existentes de padrão inalcançável no legado).
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; executável novo em `entrega/`
  (`jogo-voxel-david-corrigido.exe` e `jogo-voxel-david.exe`),
  pacotes fonte/Windows e checksums regenerados e verificados.
- Prévias de texturas/HUD conferidas visualmente nesta VM.
- **Não visto no Windows do David**: a confirmação é ele abrir,
  olhar para baixo/cima e o mundo estar lá sem a faixa, com F3/FPS.
  `TESTE-WINDOWS.md` ganhou o **passo 18**.


## Texturas do David via `textures.zip` (2026-12-12, noite)

O David enviou `textures.zip` (2,7 MB, 3305 arquivos), a pasta de
texturas dele zipada com `textures/block/…`, `textures/item/…`,
`textures/entity/…`, `textures/gui/…` na raiz — sem o prefixo
`assets/minecraft/`. O carregador externo (`src/texpack.rs`, regra
dura mantida: nenhum asset de terceiros embutido nem distribuído;
só leitura em tempo de execução do arquivo dele) só reconhecia o
layout canônico e o nome `texturas-minecraft.jar/.zip`, então o
arquivo dele carregava **0/207 tiles, 0/202 ícones, HUD 0/10**
(medido com o zip real via harness em `/tmp`, antes da alteração).

### O que mudou

- Layouts aceitos em ZIP/JAR e pasta: `assets/minecraft/textures/…`,
  `minecraft/textures/…` e `textures/…`, na raiz ou com pasta extra
  por cima; em conflito vence o layout mais canônico. Pasta também
  pode ser a própria `textures/`/`minecraft/`/`assets/` apontada
  direto (busca de raízes limitada a 4 níveis, sem symlink).
- Descoberta ao lado do executável/pasta atual ganhou `textures.zip`
  e pasta `textures`, **depois** dos nomes que já existiam
  (`texturas-minecraft.jar/.zip`, `texturas-minecraft/`, `assets/`)
  para não mudar a prioridade atual. Env `TEXTURAS_MINECRAFT`
  continua com prioridade e `nenhum`/`off` desliga.
- Correções de mapeamento conferidas no zip real: piglin
  zumbificado é `entity/piglin/…` (não `entity/zombie/…`); poção
  arremessável usa o mesmo `item/potion_overlay` da comum (não
  existe `splash_potion_overlay`, o líquido ficava cinza); rostos
  de enderman/wither skeleton são folha 64×32; crânio de wither
  vira recorte do rosto da folha da entidade (tile e ícone, com
  `crop` novo no `ItemIconSpec`).
- Buffer de HUD do render: 65536 → **262144 vértices**. Com pacote,
  cada ícone 16×16 vira até 1536 vértices e o baú cheio (63 slots)
  passava de 98 mil — o teto antigo truncava a tela.
- Prévias headless agora usam o pacote descoberto/env:
  `preview_texturas` aplica o pacote no atlas e `preview_hud`
  nomeia os itens de exemplo (chave do ícone do pacote).
- Fixture PNG entrelaçada dos testes era inválida (PNG comum com o
  byte de interlace trocado); substituída por Adam7 sintético de
  verdade, mesmo padrão de pixels.

### Validação com o arquivo real dele

- Depois: **207/207 tiles, 201/202 ícones, HUD 10/10, sem avisos**.
  Único ícone sem equivalente: **cama** (`item/red_bed` não existe
  no pacote; continua procedural, como máquinas tech/cinética,
  baú e pele dos mobs).
- Descoberta pelo nome conferida: `textures.zip` ao lado do
  executável é achado sem env; `TEXTURAS_MINECRAFT=off` desliga.
- Prévia combinada `previa-texturas-zip.png` (HUD survival,
  inventário e folha de tiles, gerada com o zip dele e conferida
  visualmente nesta VM): grama tingida com franjinha, folhas
  verdes com furos, vidro transparente, água azul, lava,
  corações/fome/ar/XP e ícones do pacote corretos. A prévia é só
  para ele conferir; o zip dele não entrou em nenhum pacote.
- Testes novos em `tests/pacote_texturas.rs`: layouts em zip e
  pasta (incl. pasta extra, conflito de layout e `mytextures/`
  rejeitado), descoberta/prioridade e as correções de mapeamento
  (splash tingida, piglin, crânio). Fixtures sintéticas geradas no
  teste, nenhum asset real no repositório.

### Verificação real
- `cargo test --release`: **289/289** (inclui os 11 de
  `tests/pacote_texturas.rs`). Na primeira rodada completa, um
  teste antigo (`base3`) falhou porque caminho de vila achata 1
  bloco abaixo da altura crua e o teste lia isso como caverna
  furando a superfície; a asserção passou a aceitar piso sólido
  em `surface - 1` (caverna só escava até `surface - 4`) e a
  suíte inteira passou na rerodada.
- Cross-compile Windows (`x86_64-pc-windows-gnu`, render+audio):
  compilou; executável novo distinto
  `jogo-voxel-david-v-texturas.exe` (**12.963.792 bytes**;
  anterior 12.775.184) em `entrega/` e na raiz do projeto, sem
  sobrescrever os anteriores. Pacotes fonte/Windows e checksums
  regenerados e verificados (`unzip -t`), sem o `textures.zip`
  dele nem a prévia dentro.
- **Não visto no Windows do David**: ele coloca o `textures.zip`
  ao lado do executável novo, abre, confere a linha do `jogo.log`
  (207/207 tiles, 201/202 ícones) e manda foto/F3 no Bonito.
  FPS só o PC dele confirma. `TESTE-WINDOWS.md` ganhou o
  **passo 19**.

## Correção das 6 fotos + direção de arte + pacote de texturas externo (2026-12-12, tarde)

Feedback do David com 6 fotos (14:05): "a textura ta bem bugada e o jogo
ta rodando a 100 fps"; depois (14:06) que graficamente ainda está muito
amador e distante do objetivo (Bedrock/Dungeons), e (14:07) decisão de
usar as texturas da instalação do Minecraft dele via pacote externo
local, sem embutir asset de terceiros.

### Causas e correções
- **Cacto oco / formas não-cúbicas**: winding invertido nas faces
  laterais de `push_shape_box` (meshing.rs) — a frente era descartada
  pelo cull e via-se o interior. Afetava escada, laje, porta, baú,
  tocha, cama. Corrigido + face encostada no mesmo bloco ocultada
  (cacto empilhado sem prateleira interna).
- **Arbusto quadriculado / grama alta em riscos**: planta era caixa com
  sprite nas 6 faces, no passe translúcido (alpha 0,99), e o alpha do
  mipmap caía abaixo do discard em xadrez. Agora planos cruzados em X
  (cutout opaco, 4 quads), sprites 32×32 grossos com volume e
  `tile_mip` preservando cobertura de cutout.
- **Faixa de vidro**: alpha de vértice 0,35 + verso desenhado no passe
  translúcido. Agora alpha da textura manda (moldura opaca, centro
  ~0,04), verso de vidro/gelo/farol descartado, fresnel suave.
- **Vila**: telhado era anel único de escadas + lajes soltas; agora
  quadril concêntrico em 3 níveis sobre forro, vigas, fundação,
  calçada. Caminho suavizado (sem fosso), praça/poço/lamparinas com
  acabamento, tábuas sem pontinhos, caminho sem franja verde.
- **Aldeão com grade**: cruz de destaque repetida na roupa e rosto nas
  6 faces da cabeça. Agora túnica com dobras/gola/avental por
  profissão, rosto só na frente, chapéu por profissão, braços
  cruzados; aldeão/golem sobem degrau de 1 sem pular. Composteira com
  tiles por face e composto assentado. Tocha na mão vira lâmina fina
  com o desenho, não cubo esticado.
- **Árvores**: copa era placa quadrada de camadas 5×5; agora disco
  arredondado com borda irregular, folhas pendentes, galhos e copa de
  carvalho em 4 camadas (só em chunk novo).
- **Areia borrada**: não era UV (greedy já repete 1/bloco); era mip
  sem anisotropia no rasante. Anisotropia manual barata no shader
  (`textureSampleGrad`, derivada limitada 4:1).
- **Cor**: grama lima (tint verde +14%), lagoa pálida (alpha 0,65 +
  fresnel), troncos lavados (névoa cedo demais). Paleta coesa nova,
  tint contido, água mais funda/azul, névoa mais tarde e azul.

### Performance (100 FPS → meta >120 no Bonito)
Causas: raio 7 (225 chunks) + sombra 1536/80 + céu com fbm de nuvens
na tela inteira atrás do mundo + PCF 9 taps. Correções: Bonito
recalibrado (raio 6 = 169 chunks, sombra 1280/64 mais nítida por
texel), céu depois dos opacos só onde há céu visível, PCF 4 taps,
hash de nuvem inteiro. Bench headless: quads 234.982 → ~180 mil na
mesma base (−23%), shadow map −31% de texels. FPS final só o F3 do
David confirma.

### Pacote de texturas externo (decisão do David)
Novo `src/texpack.rs`, zero dependências novas (ZIP/inflate/PNG
próprios): procura `texturas-minecraft.jar`/`.zip`, `textures.zip` ou
pasta `assets/`/`textures/` ao lado do .exe, mapeia 207 tiles, 202
ícones de item e sprites de HUD dos nomes vanilla, com tingimento
onde o vanilla usa cinza, fallback procedural para o que faltar
(tech/mods, baú, cama) e log no `jogo.log`. Sem o arquivo, o jogo é
100% procedural. Nenhum asset de terceiros embutido ou distribuído.

### Verificação
- `cargo test --release`: **289/289** (novos: geometria_plantas 6,
  perf_textura_cor 5, pacote_texturas 11, regressões de vila/aldeão/
  tocha). Build `render,audio` e cross-compile Windows: ver entrega.
- Prévias regeneradas e conferidas: `previa-texturas.png`,
  `previa-hud.png`, `previa-hud-inventario.png`.
- **Não visto no Windows do David**: ele confere pelo passo 20 do
  TESTE-WINDOWS (deserto, plantas, vila, árvores em mundo novo, F3 no
  mesmo lugar das fotos, com e sem `textures.zip`).

## TechCraft: FPS + HUD + menu + mobs com entity (2026-12-12, 15:05-15:30)

Decisões do David nesta rodada: o jogo se chama **TechCraft**
(15:09); "não se preocupe com o tempo que levar, mas faça tudo com a
maior excelencia possivel" (15:10) — escopo completo, sem corte por
pressa. Foto das 15:05 com o `textures.zip` carregado e visual
aprovado ("ai sim mano, parabens"), mas FPS 80 no Ultra/raio 8/
sombra 2048 sobre copa de floresta, corações/coxinhas enormes se
sobrepondo, animais ainda procedurais e menu principal "bem amador".

### Diagnóstico do FPS (antes de mexer)

- 85.650 quads desenhados é pouco para a GTX 1650; o frame de
  12,5 ms não era geometria da vista principal.
- **Occlusion refeita todo frame**: `connectivity_map()` construía
  um HashMap de 2.312 seções, clonava o conjunto ativo e rodava a
  BFS de visibilidade (com HashMap/HashSet por vizinho) mesmo com o
  jogador parado. Bench headless novo (seed 20261212, raio 8):
  **11,3-14,2 ms/frame nesta VM** só nisso.
- **Passe de sombra redesenhava a cena inteira todo frame**: todos
  os casters opacos do frustum da luz (distância 96 no Ultra ≈ mundo
  inteiro de raio 8; mundo tem 326.146 quads no bench) num mapa
  2048, em ordem arbitrária de HashMap.
- **Seções opacas em ordem arbitrária**: copa distante desenhada
  antes da próxima gerava overdraw de fragmento (textura + PCF) que
  o teste de profundidade poderia ter rejeitado de graça.
- Atlas **já tinha mipmaps** (7 níveis, alfa premultiplicado) e não
  há passe de bloom/post — hipóteses descartadas por leitura.
  Vsync não explicava 80 FPS (não é degrau de 180/90/60).
- `PIOR 500.0MS` era o pior frame **desde a abertura**, travado no
  teto de 0,5 s — quase certamente stall de carregamento, não o
  regime atual. Agora decai com o tempo (~2 s).

### Otimizações (sem corte visual, presets intactos)

- **Cache de occlusion** (`VisibleCache`): BFS só recalcula quando
  muda a seção da câmera, a versão dos chunks (upload/remoção),
  o tamanho do conjunto ativo ou o raio. Bench: 11,3-14,2 ms →
  **~0,002-0,017 ms/frame** parado (599 acertos/1 erro em 600).
- **BFS em grade densa**: quando recalcula (andando/streaming), a
  BFS usa arrays indexados por aritmética em vez de HashMap por
  vizinho: miss de ~11-14 ms → **~5,5 ms nesta VM** (ainda inclui
  clonar o mapa no bench; no jogo o mapa nem é reconstruído).
- **Cache do shadow map** (`ShadowCache`): redesenha no máximo a
  cada 100 ms, ou antes se a matriz da luz mudar além de ~1/3 de
  bloco, chunk subir/sair, preset/resolução mudar. Amostragem usa a
  **mesma matriz** com que o mapa foi desenhado (sombra não
  desloca; só envelhece ≤100 ms — sol anda devagar, vento idem).
  Bench 600 frames a 80 FPS: **70 redesenhos parado / 72 andando**
  em vez de 600. Casters ordenados do mais perto do sol para o mais
  longe quando redesenha.
- **Opacos front-to-back**: seções ordenadas por distância à câmera
  para o depth test rejeitar copa escondida antes do fragmento.
- HUD: buffer de conversão reusado (sem alocação nova por frame).
- **F3 ganhou diagnóstico**: linhas `SOMBRA n SECOES q QUADS HUD v
  ENT v` e `CPU UPD/STR/HUD/DRW ms` (update, streaming, montagem
  HUD/entidades, draw+submit) — a próxima foto do David diz onde o
  frame vai sem precisar de outra rodada de chute.

### HUD corrigido

Causa: ícones de status com 11x10 "px" faziam cada fileira ter
0,354 NDC de largura; vida+fome somavam mais que a hotbar inteira
(0,618 NDC) e se sobrepunham no centro — exatamente a foto.
Geometria nova nas proporções vanilla (`status_row_geometry`):
slot 20px, ícone 9px, passo 8px (fileira de 10 = 81 dos 182px da
hotbar), vida à esquerda, fome/ar à direita, nível de XP no vão
central. Teste trava não-sobreposição em 4:3, 16:9, 21:9, 1:1 e
0,8. Prévia headless **com o pacote dele** conferida visualmente:
`previa-hud-techcraft.png`.

### Menu principal TechCraft

`GAME_TITLE = "TECHCRAFT"` (janela acompanha), título grande
bicolor TECH/CRAFT com sombra/contorno, splash "100% offline!",
subtítulo, botões com bevel/sombra/hover (JOGAR verde quando há
mundo), rodapé `TechCraft v-fps - offline singleplayer` +
`feito por David`. O fundo opaco que cobria o panorama saiu: agora
vinheta/gradiente translúcido sobre o mundo orbitando, legível em
panorama claro e escuro. Todos os fluxos mantidos (JOGAR só com
mundo, NOVO MUNDO, CONFIGURAÇÕES, SAIR; pausa/morte/configurações
compartilham o desenho sem regressão). Prévias conferidas:
`previa-menu-techcraft.png` (+ `-noite`, `-4x3`, `-ultrawide`).

### Mobs com textura de entidade do pacote

12 tiles novos com desenho procedural próprio (aranha/rosto,
coelho/rosto, ghast/rosto, rosto do zumbi, corpo/perna da ovelha,
torso/pernas do porco-zumbi, túnica do aldeão);
`TILE_BASE_COUNT` 253→265, `TILE_COUNT` 337→349. Mapeamentos
`entity/...` para porco, ovelha (+lã overlay), zumbi, porco-zumbi,
aldeão (túnica/profissões com overlay correto — antes o recorte de
profissão era 100% transparente), golem, enderman (+olhos overlay),
blaze, aranha (+olhos), coelho, ghast, wither-skeleton. Com o zip
real: **227/227 tiles** (antes 207/207), 201/202 ícones, sem
avisos. `mob_vertices` trocado para os tiles novos (geometria e
animação intactas). Prévia conferida: `previa-mobs-pacote.png`.
Fora, por limite real: dragão e corpo do wither-chefe (folhas
grandes sem face simples; rosto do wither já mapeado), rabinho do
coelho (branco coerente), máquinas tech/cinética, baú e ícone da
cama (sem equivalente no pacote). Nenhum asset embutido: leitura em
runtime do arquivo do David, fallback procedural tile a tile.

### Verificação e entrega

- `cargo test --release`: **295/295** (novos: cache de sombra,
  cache de occlusion, decaimento do PIOR, geometria das fileiras
  de status, recortes entity/overlays com folhas sintéticas).
- Bench headless (seed 20261212, raio 8, 289 chunks, 326.146 quads):
  occlusion 11,3-14,2 ms → ~0,01 ms/frame parado; sombra 600 →
  ~70 redesenhos/600 frames; HUD com pacote 9.966 vértices.
  Headless não prova FPS de GPU — quem confirma é o F3 do David.
- Compatibilidade: pastas de save/mundos, `jogo.log` e
  configurações **não mudaram de lugar**; só a marca virou
  TechCraft. Executável novo `techcraft-v-fps.exe` (**13.010.297 bytes**;
  anterior `jogo-voxel-david-v-texturas.exe` 12.963.792) na raiz e
  em `entrega/`, anteriores devem ser ignorados/apagados. Pacotes
  fonte/Windows e checksums regenerados e verificados (`unzip -t`),
  sem o `textures.zip` dele nem prévias dentro.
- `TESTE-WINDOWS.md` ganhou o **passo 21**: foto do menu, HUD,
  animal de perto, F3 no Ultra no mesmo lugar da foto das 15:05 e
  F3 no Bonito para comparar com os 147.

## TechCraft v-modelos: proporções dos animais/mobs (2026-12-12, 15:41)

Feedback do David com 3 fotos da v-fps: "os animais estão feios e
deformados, mas com a textura (parece erro no modelo). o jogo voltou
para 180 fps cravado e o menu ta bom." FPS e menu aprovados; o
problema era geometria: ovelha era um cubo de lã engolindo a cabeça
(cabeça com tile de lã nas laterais), coelho tinha 1,08 de altura
para hitbox de 0,5 com orelhas de 0,42, torsos humanoides com 0,68
de largura, golem com 2,04 de envergadura, aranha com 2,24.

### O que mudou

- **Novo `src/mob_model.rs`**: a geometria dos 12 mobs saiu da casca
  de GPU e virou módulo puro — lista de caixas nas proporções
  clássicas (16px = 1 bloco), cada parte com pivô de rotação
  (quadril/ombro/pescoço). A casca só transforma em vértices; a
  prévia headless e os testes usam as mesmas caixas. Animação
  mantida e completada: cabeça agora usa o `head_pitch/head_yaw` da
  pose (pastar abaixa de verdade, idle olha ao redor) e orelhas
  tremem com `ear_l/ear_r` — antes a pose era calculada e ignorada.
- **Ovelha**: pele 8×6×14px sob lã como camada (11×9×15), cabeça
  estreita 6×6×8 de pele projetada à frente com capuz de lã no topo,
  orelhas planas, pernas finas 3px. Novo tile `TILE_SHEEP_SKIN`
  (procedural + recorte da lateral da cabeça no pacote; atlas
  266 base/350 camadas, shader de variantes atualizado). Com o zip
  real: **228/228 tiles**, 201/202 ícones.
- **Coelho**: corpo 5×6×7px, cabeça 6×5×4 com focinho, orelhas
  finas 1,5×5×1 inclinadas para fora, patas dianteiras curtas, pés
  traseiros compridos, rabinho. Total ~0,88 (corpo na hitbox 0,5).
- **Porco**: corpo 10×8×16, cabeça 8×8×8 um pouco abaixo do topo do
  corpo, focinho saliente, pernas 4×6×4. Altura 0,875.
- **Zumbi/porco-zumbi**: humanoide clássico (pernas/torso/braços
  4/8/4px, cabeça 8px, total 2,0); porco-zumbi ganhou focinho e
  orelhas planas girando com a cabeça.
- **Aldeão**: túnica 8px com saia, braços cruzados, cabeça 8×10×8,
  nariz 2×4×2, chapéus por profissão mantidos.
- **Golem** (torso 20px, braços longos, cabeça pequena, 2,625),
  **enderman** (pernas/braços longos, 2,875), **aranha** (abdômen/
  cefalotórax/cabeça + 8 pernas de dois segmentos, envergadura
  2,0), **blaze** (cabeça 8px + 12 hastes em 3 anéis),
  **ghast** (cubo 2,75 + 9 tentáculos em grade 3×3),
  **wither-skeleton** (2,375, espada girando com o braço).
  Dragão e wither-chefe não mudaram (modelos próprios contidos,
  fora das fotos); telas de mundos/criar mundo seguem no estilo
  antigo, como já registrado.
- **Prévia nova `preview_modelos`**: rasteriza em software as
  mesmas caixas do jogo, frente/lado/3/4 de cada mob, com e sem
  pacote. Conferidas visualmente uma a uma
  (`previa-modelos-pacote.png`, `previa-modelos-procedural.png`); a
  primeira versão da prévia pegou orelhas girando para dentro
  (trapezoide) e pernas-pilar na ovelha — corrigidos antes da
  entrega.
- **Testes novos `tests/modelos_mobs.rs`** (7): travam altura/
  largura contra a hitbox, cabeça da ovelha projetada e sem tile de
  lã, orelhas do coelho, torso humanoide de 8px, pastar abaixando a
  cabeça e perna girando no quadril. Um teste antigo lia os tiles
  do aldeão no fonte do render; agora lê em `mob_model.rs`.

### Verificação e entrega

- `cargo test --release`: **302/302** verdes (295 + 7 novos).
- Cross-compile Windows (render+audio, x86_64-pc-windows-gnu): OK.
  Executável novo `techcraft-v-modelos.exe` (**13.018.147 bytes**;
  anterior `techcraft-v-fps.exe` 13.010.297) na raiz e em
  `entrega/`, `BUILD_LABEL = "v-modelos"` no rodapé do menu.
  Pacotes fonte/Windows e checksums regenerados e verificados
  (`unzip -t`), sem o `textures.zip` dele nem prévias dentro.
- **Não visto no Windows do David**: ele confere pelo passo 22 do
  TESTE-WINDOWS (ovelha e coelho de frente/lado, qualquer mob que
  encontrar, F3 rápido para confirmar os 180).

## TechCraft v-modelos2 + teclas/tela cheia + sons + arquivos + atualizador (2026-12-12, 16:10)

Feedback da v-modelos (8 fotos): bonecos ainda bugados — porco com
cabeça/corpo fundidos, olhos baixos e focinho achatado; ovelha de
lã enorme, cabeça deslocada e pernas-pilar; coelho fundido;
zumbi de braços abertos para os lados. HUD confirmado bom, chuva
ok. Pergunta do David: "não tem como pegar os modelos prontos do
Java?" Resposta: modelo de entidade do Java **não é arquivo** no
`.jar` (bloco/item são JSON; entidade é código de caixas). Na
mesma rodada ele pediu: correr no Shift/agachar no Control, tela
cheia, sons originais pelo caminho das texturas, aproveitar os
arquivos do Minecraft original ("pega oq dá e adapta oq não dá",
registrado no PLANO.md) e atualizador automático via GitHub
releases (repo público `DavidSantos-44/techcraft` criado por ele).

### Modelos: caixas com UV de folha estilo vanilla
- Causa do bug: cada face amostava um tile/recorte inteiro da
  folha (rosto esticado, olhos baixos). Agora cada parte é caixa
  (dimensões px, pivô, rotação) com **offset UV na folha
  `entity/...`** e desdobramento padrão de caixa; cada face
  amostra o retângulo exato dela. Folhas (17) viram camadas extras
  do atlas (367 camadas), compostas no texpack (lã, tipo/profissão
  do aldeão, olhos de enderman/aranha); sem pacote, folha
  procedural nossa no mesmo layout. Log: `17/17 folhas de
  entidade` com o zip dele (228/228 tiles, 201/202 ícones).
- Todos os 12 mobs redefinidos nas medidas clássicas: porco
  (cabeça 8px separada, focinho 4×3×1 saliente, corpo deitado
  10×16×8, pernas 4×6×4), ovelha (pele sob lã inflada, cabeça
  6×6×8 projetada, capuz, pernas 4×12×4 com lã só em cima),
  coelho (cabeça 5×4×5, nariz 1px, orelhas 2×7×1, escala 0,88),
  zumbi humanoide com **braços para a frente** (bug achado: o
  sinal do swing jogava o braço levantado para trás), porco-zumbi
  piglin (cabeça 10px, focinho, orelhas), aldeão (cabeça 8×10×8,
  nariz, túnica+avental em camada, braços cruzados, chapéu por
  profissão), golem (folha 128), enderman, aranha (8 pernas de um
  segmento), blaze, ghast, wither-skeleton. Dragão e wither-chefe
  seguem os modelos anteriores (fila autorizada).
- Prévias frente/lado/3-4 conferidas uma a uma com e sem pacote
  (`previa-modelos2-pacote.png`, `previa-modelos2-procedural.png`).

### Teclas e tela cheia
- **Shift corre, Control agacha** (sneak de verdade no chão,
  1,3 m/s, ganha do sprint) e desce voando/nadando; tudo que era
  modificador de mundo (forçar bloco, comércio, filtro de
  conduíte...) virou Control; shift-clique de UI e Shift+Q
  continuam Shift. Textos/README atualizados.
- **F11** alterna tela cheia sem borda em qualquer tela + opção
  TELA CHEIA nas configurações, persistida. Comportamento real da
  janela só o Windows dele confirma.

### Sons externos
- `src/soundpack.rs` + lewton (Vorbis puro): lê em runtime a
  pasta `assets` da instalação dele (`indexes`+`objects`) ou
  `sons-minecraft.zip`/`sounds/` etc. ao lado do exe; 49 eventos
  mapeados (quebrar/colocar/passos por material, comer, dano, XP,
  clique, porta, baú, chuva, trovão, portal, explosão, mobs,
  chefe) com variação de pitch/volume; decode sob demanda com
  cache; fallback procedural sempre; log com cobertura X/49.
  Instrução: copiar `%appdata%\.minecraft\assets` para a pasta
  do exe.

### Arquivos vanilla (auditoria + ganho rápido)
- `AUDITORIA-ARQUIVOS-VANILLA.md`: tabela categoria → ganho →
  custo → decisão + roadmap (loot, tags, models/blockstates,
  particles/font...). Validado nos arquivos reais que ele mandou
  (`assets.zip` e zip de `data/`): parser 4.953/4.953
  models+blockstates, 101/101 blocos com blockstate, en_us
  resolve 226/226 nomes, receitas convertidas 109+17 de 1.291,
  loot 94/101. `.class` não lido/descompilado.
- `src/vanilla_data.rs`: parser JSON próprio, fonte jar/zip por
  seek + pasta + índice de assets, mescla por peça, bake na
  abertura (em fundo). Lang ligado na exibição de nomes
  (oficial com acento quando o pt_br vier dos objects; jar só
  tem en_us). Receitas convertidas como dados; trocar a fonte do
  crafting é próxima etapa. Ideal p/ ele: jar inteiro renomeado
  `texturas-minecraft.jar` ao lado do exe.

### Atualizador automático
- `src/updater.rs` (ureq+rustls, SHA-256 próprio): consulta em
  fundo `github.com/DavidSantos-44/techcraft/releases/latest/
  download/techcraft-manifest.json`, botão ATUALIZAR na tela
  inicial quando há versão maior (nunca downgrade), download com
  progresso, hash+tamanho conferidos antes da troca, backup
  `techcraft-backup.exe`, só o exe troca, relança sozinho.
  `atualizador.txt` com `off` desliga. Versão atual: 2
  (v-modelos2). `publicar-release.sh` + `ATUALIZADOR.md`: falta
  publicar a primeira release (binário sobe manual pela web/gh;
  ele baixa manualmente só essa primeira versão com atualizador).
  HTTPS ao vivo não provável do sandbox (proxy MITM); no PC dele
  é o caminho padrão do rustls.

### Verificação e entrega
- `cargo test --release`: **350/350** verdes (302 + 48 novos:
  modelos/UV, teclas/tela cheia, sons, dados vanilla,
  atualizador). Cross Windows ok.
- Executável novo `techcraft-v-modelos2.exe` (**18.411.194
  bytes**; anterior `techcraft-v-modelos.exe` 13.018.147 — cresceu
  pelo cliente HTTPS/rustls e decodificador Vorbis) na raiz e em
  `entrega/`, `BUILD_LABEL = "v-modelos2"`. Pacotes fonte/Windows
  e `CHECKSUMS-2026-12-12.txt` regenerados e verificados
  (`unzip -t`), sem texturas/sons/dados dele.
- **Não visto no Windows do David**: ele confere pelos passos
  23–26 do TESTE-WINDOWS (fotos ovelha/porco/coelho/zumbi,
  Shift/Ctrl, F11, pasta `assets` p/ sons, F3 nos 180).
- Autorização dele (16:51): se demorar a voltar, continuar na
  fila (telas de mundos no estilo novo, dragão/wither-chefe em
  caixas, integração profunda de receitas/loot/tags/models),
  cada etapa com testes/prévia/exe novo e PROGRESSO atualizado.

## TechCraft v-telas-chefes: telas no estilo novo + dragão/wither em caixas (2026-12-12, noite)

Etapa da fila autorizada pelo David (continuar sem ele, excelência,
exe novo distinto, prévia conferida, testes completos). Não inclui
loot/tags/receitas/models de bloco (próximas etapas) nem publicação
no GitHub.

### Telas antigas no estilo do menu principal
- Mundos e criar mundo saíram do desenho chapado da casca
  (`draw_buttons`/`worlds_hud`/`create_hud` removidos) e viraram
  geometria pura em `shell.rs` (`build_worlds_screen`,
  `build_create_screen`), com os mesmos botões bevel/hover/
  selecionado/desabilitado legível do título, painel azul-noite
  com fio dourado/verde sobre o panorama, losango no selecionado
  e rodapé `TechCraft v-telas-chefes`. Confirmação de apagar virou
  painel sobre a lista escurecida. Nome/detalhe do mundo não se
  sobrepõem mais (fonte recalculada p/ a altura da linha).
- Configurações: linhas com contorno/moldura por estado/gradiente/
  bevel iguais aos botões + rodapé. Pausa/erro ganharam rodapé;
  morte ganhou tela própria (`build_death_screen`, véu vermelho,
  título maior); carregamento ganhou rodapé. Inventário/comércio
  (e fornalha/baú/etc. via `push_panel`): painel TechCraft
  (sombra, fio dourado, gradiente azul-noite, fio verde), véu
  azul-noite no lugar do preto, linhas de comércio com moldura por
  estado, layout mais largo e oferta+estado numa linha só (duas
  linhas se sobrepunham na fonte do HUD).
- Nenhum fluxo/tecla/clique mudou: mesmos retângulos de botão,
  campos e linhas (só o comércio ganhou linhas mais altas/largas).
- Prévias headless conferidas uma a uma em 16:9 e extremos
  (mundos 4:3, criar/configurações ultrawide, carregamento 4:3):
  `previa-telas-*.png` na raiz do projeto. As primeiras rodadas
  pegaram nome/detalhe sobrepostos e comércio apertado —
  corrigidos antes da entrega.

### Dragão e wither-chefe em caixas estilo vanilla
- Novas folhas de entidade (21 no total): dragão 256x256 com a
  folha de olhos composta, wither normal/armadura/invulnerável
  64x64 — tudo lido em runtime do pacote dele, fallback procedural
  no mesmo layout (olhos brilhantes, membrana com forma, faíscas
  de armadura). Log com o zip real: 21/21 folhas, 228/228 tiles,
  201/202 ícones.
- `mob_model::dragon_parts`: corpo 24x24x64, pescoço de 5
  segmentos, cabeça 12x5x16 + mandíbula 12x4x16 abrindo, chifres/
  narinas, cauda de 8 segmentos afinando e ondulando, asas de
  dois segmentos (osso + membrana plana com alfa da folha, dos
  dois lados) batendo no ombro, pernas recolhidas. Escala 0,75
  das medidas clássicas (envergadura ~10,8, comprimento ~8,7).
- `mob_model::wither_parts`: cabeça central 8x8x8, laterais 6x6x6
  nos ombros olhando para lados alternados, caixa torácica
  20x10x6 (geometria 18), coluna/cauda de 4 segmentos afinando e
  balançando; folha troca por estado (invulnerável carregando,
  armadura abaixo de meia vida). Hitboxes/sombra inalterados;
  custo: 40/10 caixas (1.440/360 vértices) num passe que já
  existe, sem passe novo — FPS só o F3 dele confirma.
- Prévias frente/lado/3-4 com pacote real e sem pacote conferidas
  (`previa-chefes-pacote.png`, `previa-chefes-procedural.png`):
  primeira rodada pegou asas em V extremo/desconectadas, cauda
  com buracos e cabeças do wither flutuando — corrigidos.
  Limite honesto: a folha do dragão (256) é reduzida p/ a camada
  64 do atlas, como as demais; olho/membrana leem, sem detalhe
  fino de perto.

### Verificação e entrega
- `cargo test --release`: **357/357** verdes (350 + 7 novos em
  `tests/telas_chefes.rs`: layout sem sobreposição em 5
  proporções, geometria/UV dentro da folha, animação de asas/
  mandíbula/cauda/cabeças, folhas procedurais). No caminho, um
  teste antigo pegou o rodapé novo 0,02 abaixo do limite da tela
  — corrigido e suíte inteira rerodada verde.
- Cross Windows (render,audio, x86_64-pc-windows-gnu): executável
  novo `techcraft-v-telas-chefes.exe` (**18.446.036 bytes**;
  anterior `techcraft-v-modelos2.exe` 18.411.194) na raiz e em
  `entrega/`, `BUILD_LABEL = "v-telas-chefes"`, updater
  `CURRENT_VERSION = 3`. Pacotes fonte/Windows e
  `CHECKSUMS-2026-12-12.txt` regenerados e verificados
  (`unzip -t`), sem texturas/sons/dados dele nem prévias dentro.
- **Não visto no Windows do David**: ele confere pelo passo 27 do
  TESTE-WINDOWS (telas, foto dos chefes, F3 nos 180).

## TechCraft v-dados: loot/tags/receitas vanilla no runtime (2026-12-12, noite)

Integração profunda dos dados do arquivo dele (jar renomeado/
`assets.zip`/pasta com `data/` ao lado do exe), lidos em runtime
e bakeados uma vez na abertura antes do 1º frame; nada da Mojang
embutido/copiado/publicado, `.class` nunca lido. Sem arquivo,
fallback completo para as tabelas próprias (comportamento
anterior intacto). Bake medido nos arquivos reais dele:
**~115 ms** (zip de `data/` completo); custo de frame zero —
drop/craft/fundição são eventos.

### Loot tables (`src/vanilla_loot.rs`, novo)
- Motor do subconjunto que cobre nossos blocos/mobs/baús: pools
  rolls/bonus_rolls, entradas item/empty/tag/tabela aninhada/
  alternatives/group/sequence com peso/quality, condições
  (toque suave/fortuna/saque via match_tool/table_bonus/
  random_chance_with_enchanted_bonus, survives_explosion,
  random_chance, killed_by_player, block_state_property,
  entity_properties de fogo/presença, inverted/any_of/all_of) e
  funções com condições próprias (set_count, apply_bonus nas 3
  fórmulas, enchanted_count_increase, explosion_decay,
  furnace_smelt, limit_count). Sorteio determinístico por
  posição/mob/baú.
- Regra dura: tabela só entra se converter **inteira** (todo
  item/condição/função com equivalente nosso); senão fallback
  integral da tabela própria daquele bloco/mob/baú, contado e
  com motivo no `jogo.log`. Mapa explícito bloco/mob/baú nosso ↔
  id vanilla, variantes de estado inclusas (cama/porta/laje/
  escada/pistão/bigorna/culturas com idade exata no maduro).
- Runtime: quebra e bloco sem apoio via `survival::block_drops`
  (cultura/folhas/grama sem duplicar extras), explosão de
  TNT/wither rola loot vanilla com decay (sem arquivo, explosão
  continua sem drop), morte de mob com `killed_by_player`
  propagado (ataque/poção do jogador sim; ambiente/golem/wither
  não) e fogo para `furnace_smelt`, baús de templo/navio/vila/
  ilha externa tentam a tabela vanilla e caem no saque próprio.
  Tech/cinética/digital e funil preservados (sem equivalente).
- Cobertura real (arquivos dele): **blocos 159/163** variantes
  mapeadas convertidas (fallback: ardósia/`cobbled_deepslate`,
  composteira/`bone_meal`, flor do coro, grama alta/
  `location_check`), **mobs 9/12** (ovelha preservada de
  propósito — lã sem tosquia; zumbi e coelho fallback por
  batata/couro de coelho sem equivalente), **baús 0/5** (todos
  têm item sem equivalente; saque próprio continua, élitros
  garantidos). Mudanças de equilíbrio intencionais e logadas ao
  usar o arquivo: pérola/vara/olho/lágrima deixam de ser
  garantidos, gerador de blaze não dropa (tabela vazia), lapis
  4-9, folhas muda 5%/maçã 0,5%, trigo/cenoura/verruga pelas
  fórmulas vanilla. XP continua próprio.

### Tags
- Resolver recursivo com teto de profundidade/ciclo/orçamento,
  `required:false` tolerado, registros block/item/entity_type
  bakeados em conjuntos por bloco/item/mob nosso. Cobertura
  real: **365/365 arquivos** desses registros, 2.915 valores,
  413 resolvidos para equivalente nosso, 0 ciclos.
- Usos: ingrediente de receita por tag sem tabela manual
  (representante determinístico: canônico conhecido ou menor
  id), ferramenta certa por `mineable/*` + `needs_*_tool`
  combinada sem afrouxar a exigência própria (tier = maior dos
  dois), entrada/predicado de loot por tag só quando resolve
  por completo.

### Receitas/fundição mescladas
- Runtime crafting usa próprias primeiro (tech/cinética/digital
  e adaptações intactas) + vanilla convertidas de grade nova;
  duplicada exata não duplica, conflito de mesma grade a própria
  vence — tudo contado no log. Fundição centralizada em
  `furnace::smelt_recipe` (fornalha/tech/cinética/UI): própria
  vence conflito, vanilla entra para entrada nova.
- Cobertura real: **111 receitas + 18 fundições convertidas**
  de 1.291 arquivos (antes 109+17; tags destravaram +2/+1);
  mescla **+28 receitas novas, 82 duplicadas, 1 conflito**
  (tábuas: tronco→2 da variante de bambu vs nossas 4 — nossa
  venceu), **+8 fundições novas, 0 conflitos**.

### Verificação e entrega
- `cargo test --release`: **364/364** verdes (357 + 7 novos em
  `tests/loot_tags_receitas.rs`, fixtures sintéticas: toque
  suave/fortuna/explosão, casos conhecidos e fallback inteiro,
  mob com contexto e exceção da ovelha, tags recursivas/ciclo/
  ferramenta, mescla sem duplicar/perder própria, baú
  vanilla/fallback, sem arquivo tudo próprio). Validação real
  opcional (`TECHCRAFT_ASSETS_REAIS`/`TECHCRAFT_DATA_REAIS`)
  verde com os números acima. Sem UI visível nova nesta etapa
  (sem prévia).
- Cross Windows (render,audio, x86_64-pc-windows-gnu):
  executável novo `techcraft-v-dados.exe` (**18.626.396 bytes**;
  anterior `techcraft-v-telas-chefes.exe` 18.446.036) na raiz e
  em `entrega/`, `BUILD_LABEL = "v-dados"`, updater
  `CURRENT_VERSION = 4`. Pacotes fonte/Windows e
  `CHECKSUMS-2026-12-12.txt` regenerados e verificados
  (`unzip -t`), sem texturas/sons/dados dele nem prévias dentro.
- **Não visto no Windows do David**: ele confere pelo passo 28
  do TESTE-WINDOWS (log de cobertura, quebrar/matar/craftar/
  fundir, F3 nos 180). Pendências: models/blockstates de bloco
  (próxima etapa da auditoria), baús vanilla dependem de itens
  que não temos (sela/batata/mapa...), saque/looting e tesoura/
  tosquia não existem como sistema (semântica pronta no loot).

## TechCraft v-modelos-bloco: models/blockstates reais nos blocos não-cubo (2026-12-12, noite)

Etapa do roadmap 3 da auditoria, retomada após interrupção por
restart: o parcial encontrado já tinha o resolvedor, o mapa, o
meshing, os testes, o bench, a prévia e os rótulos de build; faltava
conferir visualmente, corrigir e entregar. Correções desta retomada:
a prévia headless projetava espelhado e descartava a face da frente
na vista lateral (o pistão parecia invertido — era a prévia, não o
jogo), a rotação de UV de face estava no sentido inverso (faixa de
madeira da lateral do pistão ia para o fundo; o mesmo sentido acerta
o `uvlock` do topo da escada), bigorna/rebolo ganharam o facing que
põe o eixo longo do modelo em X (igual à colisão nossa), o vento
voltou a balançar planta cross do modelo (topo em y inteiro anulava
o peso por `fract(y)`; agora o UV marca o topo) e um teste antigo de
contagem de tiles foi atualizado. Sem GitHub nesta etapa.

### Conversão (`src/vanilla_model.rs`, novo)
- Lê em runtime, do arquivo dele ao lado do exe (jar renomeado,
  `assets.zip`, pasta `assets`), só os blockstates do mapa explícito
  + modelos referenciados + cadeia de `parent` (216 arquivos no
  arquivo real, nunca os 3.894 modelos). Resolve parent, variáveis
  de textura `#...`, `elements` (caixas, faces, UV declarado ou
  padrão, rotação de element com rescale, rotação de UV, `cullface`,
  `shade`, `tintindex`, `ambientocclusion`) e blockstate
  `variants`/`multipart` (com `when` OR/AND e alternativas `a|b`)
  para os estados que os nossos blocos têm. Bake uma vez na
  abertura: **~36–42 ms** medidos no `assets.zip` real.
- Regra dura igual ao loot: bloco só usa o modelo se converter
  **inteiro** (blockstate, cadeia, toda textura com tile nosso,
  todo element válido); senão geometria própria daquele bloco,
  contado com motivo no `jogo.log`. Nada da Mojang embutido,
  copiado para repo/pacotes ou publicado; `.class` nunca lido;
  colisão continua nossa (`shape_boxes`).
- Cobertura real: **111/111 blocos do mapa convertidos, 1.007 quads
  bakeados, 0 fallback de conversão**. Mapa: tocha/tocha de
  redstone, muda, grama alta, flor, arbusto morto, cana, fungo
  infernal, trigo/cenoura/verruga/caule de melancia (4 estágios),
  porta (16), lajes simples (4), escadas retas (8), fio de redstone
  (16 potências + braços por vizinho do multipart), alavanca,
  botão, placa de pressão, pistão recolhido/estendido/cabeça (12),
  bancada, fornalha (frente norte), estante, mesa de encantamento,
  bigorna (3 danos), composteira nível 4, rebolo, atril, suporte de
  poções, funil, caldeirão vazio/com água, farol, terra arada,
  caminho de terra, camada de neve, cacto, ovo do dragão, flor do
  coro, moldura do portal final com/sem olho, portal (2 eixos).
  Não temos cerca/muro/portão/alçapão/lanterna/trilho como bloco.
- Fora do mapa de propósito (fallback próprio documentado): baú,
  cama (8), crânio de wither, portal final, cristal do vazio
  (entidade no vanilla, model sem `elements`), caule do coro
  (multipart por vizinho; a flor converte), laje dupla e cubos
  comuns (greedy é o caminho certo), fluidos e tech/cinética/
  digital/cabo/conduíte (sem equivalente).

### Meshing/render
- Caminho rápido do cubo intacto: o greedy só pula bloco que tem
  modelo bakeado (não-cubos, que já iam caixa a caixa, mais meia
  dúzia de estações de cubo cheio com faces distintas — bancada,
  fornalha, estante, pistão, farol). Quad bakeado compacto
  (cantos/UV/tile/normal/shade/cull/tint): meshing só translada,
  tinge e emite. `cullface` só descarta contra vizinho cubo opaco
  cheio (nunca abre buraco contra forma parcial); luz da célula
  vizinha na direção da face para bloco opaco, da própria para o
  resto; tint de bioma só onde o modelo pede `tintindex`, potência
  no fio; farol só a casca de vidro vai no passe translúcido.
  27 tiles novos de textura de modelo (fundo/lateral de fornalha e
  pistão, interior de composteira/funil/caldeirão, atril, rebolo,
  suporte, etc.): com pacote, 255/255 tiles; sem pacote, procedural
  nos mesmos tiles e geometria própria de antes. Sem AO por vértice
  em quad arbitrário (igual às caixas próprias de antes).

### Bench headless antes/depois (mesma seed/cena)
- Mundo gerado seed 20261212, raio 4, 81 chunks: sem modelos
  100.236 quads, meshing 4,07 ms/chunk; com modelos 100.876 quads
  (+0,64%), 4,10 ms/chunk — dentro do ruído, caminho do cubo sem
  regressão. Bake de abertura ~36–42 ms, custo de frame zero além
  dos quads.
- Cena densa de formas (chunk com 2.048 blocos não-cubo, pior
  caso): sem 19.549 quads; com 23.934 (+22% de quads, forma
  oficial tem mais detalhe). Meshing com modelos não ficou mais
  lento (quads prontos x caixa a caixa): 2,61 ms contra
  3,13–3,50 ms na primeira amostra e 5,59 contra 5,66 ms na
  segunda (máquina ruidosa). FPS real só o F3 dele confirma.

### Prévias conferidas
- `previa-modelos-bloco-pacote.png` e
  `previa-modelos-bloco-procedural.png` (52 cenas, frente/lado/3-4,
  rasterização em software da mesh real do meshing): conferidas uma
  a uma com e sem pacote. Com pacote, forma/UV corretos (escada nas
  3 direções, porta fechada/aberta/leste, pistão plataforma na
  direção e faixa lateral encostada nela, fio em cruz com braços,
  estações, culturas, portal, farol com casca de vidro). Sem
  pacote, fallback próprio intacto (estações procedurais continuam
  cruas como antes, sem deformação nova).

### Verificação e entrega
- `cargo test --release`: **374/374** verdes (364 + 9 em
  `tests/modelos_bloco.rs` + 1 unitário: parent/texturas/winding,
  rotação de escada/laje, plataforma do pistão e faixa de UV, eixo
  de bigorna/rebolo, vento no topo da planta, multipart e braços do
  fio, fallback inteiro, meshing com cull/luz/braços, pasta com
  assets, `is_full_cube` = `shape_boxes`). Validação real opcional
  (`TECHCRAFT_ASSETS_REAIS`) verde: 111/111, 1.007 quads, 216
  arquivos, bake 40 ms, fallback vazio.
- Cross Windows (render,audio, x86_64-pc-windows-gnu): executável
  novo `techcraft-v-modelos-bloco.exe` (**18.747.636 bytes**;
  anterior `techcraft-v-dados.exe` 18.626.396) na raiz e em
  `entrega/`, `BUILD_LABEL = "v-modelos-bloco"`, updater
  `CURRENT_VERSION = 5`. Pacotes fonte/Windows e
  `CHECKSUMS-2026-12-12.txt` regenerados e verificados
  (`unzip -t`), sem texturas/sons/dados dele nem prévias dentro.
- **Não visto no Windows do David**: ele confere pelo passo 29 do
  TESTE-WINDOWS (log de cobertura 111/111, foto dos blocos de
  frente e 3/4, encostar em parede, sem arquivo volta ao próprio,
  F3 nos 180). Pendências: item 3D na mão/inventário (`display` do
  model), baú/cama/crânio (entidade), AO por vértice em quad
  arbitrário, canto de escada e dobradiça de porta (sem estado
  nosso), direção de fornalha/atril/rebolo/bigorna fixa.

## Publicação de texto no GitHub — tentativa bloqueada (2026-12-12, noite)
Com a autorização do David, preparei em `github-publicacao/` o texto
para o repo público `DavidSantos-44/techcraft`: README do projeto/
atualizador, `ATUALIZADOR.md`, `publicar-release.sh` e
`techcraft-manifest.example.json` (valores reais da v-modelos-bloco:
versão 5, 18.747.636 bytes, SHA-256
0fb47f91ecc0f64ca7a27968868584ed8f124f877d1046194f79c2efe82cdb7b).
A leitura do repo pelo conector funciona (README atual é só
"# techcraft", commit inicial 3ecf9b0), mas o push de texto foi
recusado pelo GitHub: `403 Resource not accessible by integration`
ao criar a tree — nada foi publicado e o README remoto segue
inalterado (verificado depois). Provável causa: o repositório ainda
não está selecionado/permitido na instalação do app do Muse na
conta dele. Para destravar: David inclui `techcraft` na seleção de
repositórios do app e aí republicamos os 4 arquivos de texto de
`github-publicacao/`. A release com o binário continua manual
(upload do `techcraft.exe` + manifesto pela web ou `gh`), como
registrado em ATUALIZADOR.md; nenhum asset/dado Mojang foi ou será
publicado.

## Build de correção v-correcoes — integração das 4 frentes (2026-12-13, madrugada)

Integração, numa build só, das correções dos problemas reportados
pelo David, implementadas e testadas isoladamente em frentes
paralelas, mais o pendente do overlay de olhos da aranha:

1. **Faces/rostos dos mobs**: causa era o winding invertido da
   face inferior (-Y) em `mob_model.rs::part_faces` — em corpo
   inclinado ela vira a frente do animal e o backface culling
   apagava a frente. Corrigido, junto com UVs de
   coelho/aranha/dragão/wither que amostravam região transparente
   e as orelhas da ovelha. Na integração: o overlay de olhos da
   aranha em `texpack.rs` (folha de entidade em `sheet_specs`)
   apontava para `entity/spider/spider_eyes`, mas no pacote real
   é **`entity/spider_eyes.png`** (confirmado no `textures.zip`
   dele); corrigido para o caminho real com fallback para o
   antigo nos dois lugares (tile e folha), via
   `overlay_candidates` — custo só na abertura, zero por frame.
2. **Sons**: mapeamento 49→59 eventos, stems modernos corrigidos
   (ex.: `click_stereo`, `random/glass`), 12 vozes por espécie,
   seleção do índice de assets por cobertura real com merge, e
   log diagnóstico `sons externos:` dizendo o que ficou
   procedural e por quê.
3. **Selva**: classificação apertada (selva só com temp > 0,75 e
   umidade ≥ 0,60; gradiente savana/floresta quente no meio),
   selva de 14,5% → 5,6% da terra firme, galho não cruza
   fronteira de bioma, copa/densidade de selva. Chunk já gerado
   não muda — vale para área nova.
4. **Criativo/mouse/voo**: tela CRIATIVO paginada 9×5 (7
   páginas) com todo o `ItemRegistry`, busca e pegar
   stack/shift-clique; `close_ui` recaptura o ponteiro só ao
   voltar ao jogo (fechar inventário já gira a câmera sem
   clicar); espaço 2x (janela de 350 ms) alterna o voo criativo,
   espaço sobe, Control desce, Shift acelera.

### Verificação e entrega

- Suíte completa `cargo test --release`: **395/395 verdes**
  (0 falhas, 1 ignorado; antes 374 — os novos são das frentes,
  incl. `criativo_mouse_voo`). Sem conflito entre frentes em
  `render/mod.rs`. `cargo check --release --features
  render,audio` limpo.
- Prévias finais conferidas visualmente: 
  `previa-correcoes-modelos.png` (pacote real dele: 255/255
  tiles, 201/202 ícones, 21/21 folhas de entidade; porco, ovelha
  e coelho de frente/lado/3-4 com rosto completo, olhos
  vermelhos da aranha visíveis com o caminho novo),
  `previa-correcoes-modelos-procedural.png` (sem pacote, rostos
  completos também), `previa-correcoes-criativo.png` e
  `previa-correcoes-criativo-busca.png` (CRIATIVO 9×5, página
  1/7; busca "conduite" achando os tech). Prévia com textura dele
  fica só na raiz do projeto, fora de qualquer pacote.
- Cross Windows (render,audio, x86_64-pc-windows-gnu): executável
  novo **`techcraft-v-correcoes.exe`** (**18.813.579 bytes**;
  anterior `techcraft-v-modelos-bloco.exe` 18.747.636; SHA-256
  `5a0d58300ad71b9eb02faa4d40ac2ea56ac780395e3ddd4c76a21f751c4f0747`)
  na raiz e em `entrega/`, sem sobrescrever builds anteriores.
  `BUILD_LABEL = "v-correcoes"`, updater `CURRENT_VERSION = 6`
  (`CURRENT_LABEL` coerente), `jogar-exe.bat` apontando para o
  exe novo. Nada de custo por frame novo.
- Pacotes `jogo-windows-2026-12-13.zip` e
  `jogo-fonte-2026-12-13.zip` + `CHECKSUMS-2026-12-13.txt`
  regenerados e verificados (`unzip -t`), sem
  textures.zip/assets/jar/dados dele nem prévias com textura
  dele dentro. Nada publicado no GitHub nesta etapa.
- **Não visto no Windows do David**: ele confere pelo **passo
  30** do TESTE-WINDOWS (fotos porco/ovelha/coelho de frente e
  lado; sons clique UI/vidro/vozes ovelha-coelho-aldeão/
  quebrar-colocar-passo, mandando as linhas `sons externos:` do
  `jogo.log` se algo seguir procedural; árvore de selva só em
  selva, em área nova; criativo abrir/pegar itens incl.
  tech/fechar e girar câmera sem clicar; espaço 2x voar, espaço
  sobe, Control desce, espaço 2x pousar; F3 cravado 180 FPS).

- **v-visual (updater 7, 2026-12-12 noite)**: feedback das fotos —
  golem lavado/mãos flutuando, aldeão estranho, cama com lateral de
  terra, baú liso, ícones próprios pobres ao lado dos vanilla.
  Causas e correções: folha 128 do golem era reduzida por média
  (lavava olhos/trepadeiras) → redução nearest; braços do golem
  tinham vão de 0,5px do torso → encostados, modelo redesenhado
  nas proporções vanilla (2,61 de altura); aldeão 2,16 → 1,98 com
  chapéu só nas profissões com camada opaca; todos os mobs
  revisados em prévia 5 ângulos com culling (pacote e procedural).
  Cama, baú, crânio e cristal viraram modelo de entidade com as
  folhas `entity/bed`, `entity/chest`, `entity/end_crystal` do
  pacote dele (24/24 folhas), fallback procedural no mesmo layout;
  na mão, miniatura do modelo. Ícones: bloco vira cubo isométrico
  3D com tiles reais (~60 itens), cama/baú compostos das folhas de
  entidade — cobertura com o pacote dele 201/202 → **203/203**;
  tech/cinética/digital com 10 desenhos novos 16×16 (placa, fio,
  máquina, conduíte, armazenamento, engrenagem, eixo, correia,
  roda d'água, manivela). Bug achado: nome de exibição era usado
  como chave de ícone (ícone caía em procedural quando o lang
  mudava o nome) — corrigido; nomes próprios com acento/maiúscula
  ("Placa de cobre", "Gerador a carvão"). Exe
  `techcraft-v-visual.exe` 18.859.694 bytes, sha256 8a22773b…,
  **401/401 testes**, `release-v7/` pronta para publicar (teste do
  atualizador a partir da v6). Limitação: frente do baú fixa para
  o norte (bloco sem estado de direção). Próxima build: reforma
  do worldgen geográfico (v8) — direção permanente no PLANO.md
  (geografia real superior ao vanilla, ecossistema vivo,
  ambientação forte); auditoria pronta: altura 256 com Y exibido
  −64, save v16 com migração +96, hidrologia por traçado
  determinístico com cache regional.

## v8 v-geografia (2026-12-13) — worldgen geográfico + release automática

- **Profundidade vanilla**: altura 256, Y exibido = interno −64
  (bedrock −64, mar 63, ardósia abaixo do 0). Skip de seções
  vazias/opacas em meshing/luz/conectividade/snapshot com resumos
  por seção; igualdade de luz/mesh provada por teste contra
  referência célula a célula.
- **Save v16 + migração**: mundo antigo desloca +96 com subsolo
  novo gerado embaixo dos chunks editados, bedrock antiga vira
  ardósia cavável, backup `.bak` criado uma vez sem sobrescrever,
  todas as posições persistidas deslocadas (auditoria completa).
- **Relevo/clima**: continentalidade (oceano profundo, plataforma,
  costa, planície costeira, interior), erosão, cordilheiras por
  ruído em crista, zonas climáticas por latitude, lapso térmico
  (neve em pico), sombra de chuva a sotavento, umidade costeira.
  Biomas novos RIO/LAGO/MONTANHAS.
- **Hidrologia**: rios traçados deterministicamente da nascente em
  terra alta úmida, descida por gradiente com meandro, afluentes
  somando vazão, cachoeira em ruptura de perfil, lago em depressão
  com extravasamento, delta só em costa baixa/plataforma rasa,
  estuário alargando na foz, várzea/sedimento nas margens.
  Largura W≈4,5√Q e profundidade D∝Q^0,35 (geometria hidráulica,
  escala comprimida). Cache regional LRU; chunk frio = quente e
  ordem de geração não muda o mundo (testes de propriedade).
- **Subsolo**: entradas de caverna, túneis spaghetti/noodle,
  cavernas amplas com pilares, ravina, aquífero (lençol freático),
  lava profunda, minérios por faixa com variantes de ardósia e
  esmeralda só em montanha. Blocos novos append-only 234–242.
- **Atualizador**: causa raiz do botão invisível corrigida (poll
  todo frame em qualquer tela), botão dourado pulsante no topo da
  pilha, pílula de dica abaixo dos botões, teste de regressão
  título+manifesto e de não-sobreposição em 16:9/4:3/ultrawide.
  Prévia da tela inicial com botão conferida.
- **Release automática**: fonte no repo + GitHub Actions
  (`.github/workflows/release.yml`): tag `vN` compila no
  windows-latest, gera manifesto da fonte única
  (`updater::CURRENT_VERSION/LABEL`), recusa tag divergente e
  release duplicada. `COLABORACAO.md` incluído na raiz do repo.
- **Números**: 423/423 testes; bench VM raio 4: geração
  8,43 ms/chunk, meshing 8,51 ms/chunk, 323.803 quads (terreno de
  spawn montanhoso/com cavernas expostas; ~1,7× o total anterior
  nesta VM compartilhada — meta era 1,6×, registrada sem maquiagem;
  no Ryzen do David com threads de meshing o custo de frame é
  upload/draw). Exe `techcraft-v-geografia.exe` 18.988.636 bytes,
  SHA-256 3f647b20…cb0b, updater 8.
- **Prévias conferidas**: bacia (nascente Y145 → 9 cachoeiras →
  3 lagos → afluente → delta → mar), corte superfície→bedrock,
  caverna, montanha nevada (pico Y149), delta, título com botão.
- **Aproximações honestas**: drenagem traçada sobre relevo pronto
  (não Priority-Flood regional da revisão GPT — ficou para depois),
  lagos circulares demais, distributários de delta retos,
  cachoeira sem lâmina animada/spray ainda, rio longo (>~768
  blocos da nascente) pode faltar num tile distante, fortaleza
  antiga migrada fica na altura antiga enquanto a nova nasce funda.

## v9 v-icones (2026-12-13) — ícones próprios + item na mão

- **Biblioteca de materiais** (`jogo/src/icones.rs`, novo): 7 rampas
  de 5 níveis do dot (aço/ferro/cobre/latão/madeira/borracha/
  energia) + circuito; contorno cromático 1 px, silhueta primeiro,
  alpha binário/nearest. Os 13 desenhos do dot (issue #2/PR #5)
  convertidos de `dot-icones/*.json` para código Rust próprio
  (grade+legenda+paleta), com ajustes da prévia: correia com realce
  interno, placa com rebites, pó com contorno escuro. Sem desenho
  do dot, desenhados na mesma biblioteca: circuito, cabo (3 tiers),
  pó (3), placa cobre/ouro, engrenagem grande, célula 4k/16k,
  conduíte avançado/elite — 23 ícones planos mapeados aos itens
  reais; todo item próprio tem ícone ou máquina (teste).
- **Máquina colocável = miniatura 3D do bloco**: 16 máquinas com
  carcaça comum e glifo frontal próprio 8×8 (motor/gerador/
  controlador/terminal do dot; bateria/triturador/fornalha/
  compressor/drive/interface/cpu/caixa/moedor/prensa/misturador/
  serraria novos), ampliado p/ 12×12 no painel. A frente do bloco
  no mundo (`texture.rs`) usa os mesmos pixels — ícone e bloco não
  divergem. Inventário desenha vista 3/4 (frente larga + topo +
  lateral); cursor do mouse agora usa o mesmo caminho do slot
  (antes ignorava pacote e ícone próprio).
- **Viewmodel refeito** (`jogo/src/viewmodel.rs`, novo): auditoria
  achou a causa das "texturas bugadas" — item não-cúbico era caixa
  0,32×0,60 com tile de bloco esticado nas 6 faces. Agora três
  categorias: plano extrudado pela máscara alfa (frente/verso +
  paredes seguindo a silhueta, inclusive furos internos de
  engrenagem/correia/roda, espessura 1/16, runs fundidos),
  ferramenta extrudada em pose handheld, bloco/objeto-entidade
  como modelo 3D/miniatura. Sprite = pacote do David (runtime) ou
  desenho próprio; sem desenho, tile do item (fim do amuleto
  genérico; tocha ganhou ícone próprio). Malhas de 202 itens +
  UV_DEBUG geradas uma vez no carregamento e em cache (camadas
  extras de sprite no atlas: 613 camadas no total); por frame só
  transforma vértices. Escala física fixa por categoria
  (resolução não dobra o item), pose sem invadir a mira (teste de
  projeção 16:9/4:3/ultrawide), luz leve modulada pela luz local
  com piso, passe próprio com depth limpo mantido.
  `TECHCRAFT_UV_DEBUG=1` troca o sprite da mão pela textura
  diagnóstica assimétrica (cantos coloridos, diagonal, furo).
- **Números**: 433/433 testes (423 + 10 novos em
  `tests/icones_viewmodel_v9.rs`: rampas, silhueta/contorno/
  dominante 12–15, cobertura dos itens próprios, glifos distintos,
  extrusão com furo, escala×resolução, categorias/poses, cache,
  UV_DEBUG), 1 ignorado; `cargo check --features render,audio`
  limpo. Exe `techcraft-v-icones.exe` **19.029.504 bytes**,
  SHA-256 `0f13c625…2928c5`, updater 9/`v-icones`, raiz + `entrega/`
  + `release-v9/` (exe + manifesto v9) pronta, **sem push** —
  aguarda aprovação do David. Pacotes fonte/Windows +
  `CHECKSUMS-2026-12-13.txt` regenerados e verificados
  (`unzip -t`), sem arquivos do David nem prévias com textura dele.
- **Prévias conferidas visualmente** (laboratório novo
  `preview_icones`): `previa-icones-contato.png` (cor + silhueta +
  1× + miniaturas), `previa-icones-criativo-{procedural,pacote}.png`
  (grade criativa lado a lado; com pacote 264/264 tiles, 212/212
  ícones), `previa-viewmodel-{procedural,pacote}.png` (3 categorias
  × repouso/lado/verso/3-4 + UV_DEBUG). Correções da prévia:
  glifo de máquina ilegível → painel/glifo maiores e frente larga;
  triturador/compressor/moedor escuros → contraste; tocha-moeda →
  ícone de tocha + fallback de tile.
- **Não visto no Windows do David**: ele confere pelo **passo 33**
  do TESTE-WINDOWS. Limitações honestas: drop no chão e item na
  correia continuam cubinho com tile (não extrudados); frente da
  máquina no mundo passa pela naturalização legada (dessatura/
  grão leve) — inventário é pixel exato; tiers MV compartilham o
  visual da máquina base; engrenagem grande é variante de material
  da mesma silhueta.

## v10 v-ecossistema (2026-12-13) — ecossistema atrás de chave de desenvolvimento

- **Chave**: `TECHCRAFT_ECOSSISTEMA=1` (ou `jogar-ecossistema.bat`
  novo). Desligada (padrão) o jogo se comporta como a v9: nenhum
  passo ecológico, nenhuma materialização, spawner passivo normal e
  save gravado em **v16 byte a byte** (teste compara os bytes com a
  API antiga). F3 mostra `ECO OFF (TECHCRAFT_ECOSSISTEMA=1 LIGA)`.
- **Núcleo portado** (`jogo/src/ecossistema.rs`, novo, sem dependência
  nova): modelo do simulador do dot com parâmetros calibrados
  intactos — população regional persistente, região 512×512, células
  64×64 de biomassa logística compartilhada com margem de 65%,
  reprodução suprimida `max(0,1−(N/K)²)`, predação por
  fome/saciedade Holling III, carcaças 1–3 dias, um casal reprodutor
  por alcateia, ano = 48 dias, conservação exata, extinção local sem
  spawn mágico. Adaptação documentada: regiões dinâmicas sob demanda
  (3×3 ao redor do jogador, semeadas uma vez a 77% de K, nunca
  ressemeadas) em vez da grade fixa 2×2 do laboratório.
- **Terreno real → capacidade**: célula amostra bioma/altitude/
  umidade do worldgen v8 em 3×3 pontos; clima/água/qualidade da
  região derivam das médias. Primeira versão punia duas vezes
  (cobertura E clima baixos: K de 3,7 ovelhas na região do spawn) —
  corrigido após a prévia: região do spawn (seed 20261212) ficou
  qualidade 0,53, K ovelha 8,8, K lobo 5,8; região de oceano ao lado
  qualidade 0,06, K ~0,5, vazia. Corredor derivado da fronteira real
  (amostra a cada 32 blocos, abre com ≥25% de terra transponível):
  não atravessa oceano/abismo; construção do jogador (cerca/fosso)
  ainda NÃO fecha corredor regional — confinamento real espera a
  navegação completa (PR #4 do dot), etapa seguinte.
- **Passo fora do frame**: thread trabalhadora dona do estado;
  thread principal publica comandos (garantir regiões, passo na
  virada do dia — inclui dormir na cama —, morte visível) e consome
  instantâneos/eventos em lote a ~4 Hz. Chuva/tempestade entra como
  ambiente global (crescimento/água). Log resumido por lote no
  `jogo.log` (`ecossistema dia N: +X nascimentos, Y mortes...`).
- **Projeção visível**: ovelha/porco/coelho (espécies com modelo no
  jogo) materializam dos registros — máx. 1 entidade por ID, teto
  48, entrada pela âncora da manada (ponto determinístico que
  vagueia e é ajustado para terra firme) a ≤56, saída a >60 com
  posição guardada e prioridade de retorno dos mesmos IDs,
  filhote nasce perto da mãe materializada, nunca em cima do
  jogador. Manada básica: coesão/separação via direção de passeio.
  Com a chave ligada o spawner não gera passivo espontâneo (uma só
  população). Morte pelo jogador/ambiente entra no ledger
  (`remove_animal`); morte do modelo remove a entidade no lote.
  **Limitação honesta**: galinha/vaca/lobo/raposa ainda não têm
  modelo no jogo — vivem no registro regional e no F3, sem corpo;
  sem caça animada (predação resolvida no modelo), sem navegação
  completa, sem confinamento por cerca, âncora é abstração da
  posição da manada (não posição individual persistente fora da
  projeção), regiões nunca são removidas (exploração longa cresce
  o estado/save), ambiente climático é global (não por região).
- **Save v17**: seção do ecossistema depois do clima, só quando há
  estado; mundo antigo sem ecossistema abre normal; primeira
  gravação v17 num mundo v16 copia o arquivo anterior para `.bak`
  sem sobrescrever; com a chave desligada, estado já gravado é
  preservado intacto ao salvar. Snapshot ecológico textual
  versionado com checksum e validação (formato do dot adaptado).
- **Debug**: linha no F3 com dia/região/populações por espécie/
  materializados/biomassa e estado da chave.
- **Números**: **445/445 testes** (433 + 12 novos em
  `tests/ecossistema_v10.rs`: determinismo, conservação, equilíbrio
  10 anos sem extinção global, save/load com continuação idêntica,
  extinção sem spawn mágico + recolonização por corredor, bioma→
  capacidade/corredor, chave desligada = save v16 idêntico + v17
  preserva estado, backup, spawner sem passivo, materialização sem
  duplicação com histerese, espécies sem modelo abstratas,
  trabalhador passo/remoção/F3), 1 ignorado;
  `cargo check --features render,audio` limpo. Exe
  `techcraft-v-ecossistema.exe` **19.211.030 bytes**, SHA-256
  `2a537ad6…a953e`, updater 10/`v-ecossistema`, raiz + `entrega/` +
  `release-v10/` (exe + manifesto v10) pronta, **sem push** —
  aguarda aprovação do David. Pacotes fonte/Windows +
  `CHECKSUMS-2026-12-13.txt` regenerados e verificados
  (`unzip -t`), sem arquivos do David nem prévias com textura dele.
- **Prévias conferidas visualmente** (laboratório novo
  `preview_ecossistema`): `previa-ecossistema-mapa.png` (3×3 regiões
  reais ao redor do spawn, células tingidas por biomassa, corredores
  abertos/fechados, âncoras com contagens após 96 dias: N/K
  47–87%, biomassa média 63%, região de oceano vazia com corredores
  fechados) e `previa-ecossistema-manada.png` (38 materializados de
  68 registros, manadas de ovelha/porco agrupadas nas âncoras, raios
  48/56/60). Correções da prévia: mapeamento de capacidade
  suavizado, âncora ajustada para terra firme (caía em lago),
  materialização proibida a <6 blocos do jogador, prioridade de
  retorno dos mesmos IDs.
- **Não visto no Windows do David**: ele confere pelo **passo 34**
  do TESTE-WINDOWS (ligar pelo `jogar-ecossistema.bat`, F3 ECO ON,
  achar manada, caça com conta persistente, mundo antigo + `.bak`,
  log do dia, FPS 180).

## v11 v-ambience — campo ambiental e imersão (2026-12-13)

- **Dot entregou**: PR #6 (issue #3) com campo ambiental headless;
  revisado e adaptado (não cópia): correção de geometria das frentes
  (região 1536, centro sorteado na região, sigmas maiores — no
  protótipo um ponto azarado quase nunca chovia), relógio do jogo
  (dia 600 s), altitude interna (mar 127), 12 biomas 1:1.
- **Módulo puro** `src/ambience.rs`: frentes elípticas determinísticas
  seed+posição+relógio, orografia barlavento/sotavento, temperatura
  base+estação+hora−altitude comprimida, chuva/neve mista perto de
  0 °C, filtro suavizado por variável, superfícies 4×4
  molhado/neve sem dívida de chunk, abrigo contínuo por sondas,
  neblina de vale analítica, pool de partículas com teto por tipo
  (≤640). Custo medido ~72–90 µs/frame simulado (orçamento 0,20 ms).
- **Integração**: clima regional substitui o sorteio global (estado
  Weather derivado do campo a 4 Hz, compatível com save/fogo/
  caldeirão/hostil); áudio com loops separados chuva direta (externo
  do David/fallback), chuva no teto e vento, mistura contínua
  aberto→árvore→beiral→casa→caverna por sondas de céu; precipitação
  dosada pela frente, inclinada pelo vento, mistura chuva/neve por
  índice, oclusão por heightmap + céu aberto; neblina de vale no
  shader do mundo e faixa no horizonte do céu; vento escala o sway
  da vegetação e deriva as nuvens; lua com fase, Via Láctea,
  estrelas sem cintilar; partículas ambientes desenhadas (folha,
  vaga-lume, spray, pólen, poeira, respingo); F3 mostra temperatura/
  vento/neblina. Superfícies avançam 3×3 chunks a 1 Hz (estado ainda
  não persistido no save nem tinge o chão — limitação honesta).
- **Números**: **466/466 testes** (445 + 15 do módulo + 6 de
  integração em `tests/ambience_v11.rs`), 1 ignorado;
  `cargo check --features render,audio` limpo; cross Windows OK
  (mingw reinstalado após restart da VM). Exe
  `techcraft-v-ambience.exe` **19.262.943 bytes**, SHA-256
  `db508035…2b458`, updater 11/`v-ambience`, raiz + `entrega/` +
  `release-v11/` pronta, **sem push** — aguarda aprovação do David.
  Pacotes/checksums regenerados e verificados, sem arquivos dele.
- **Prévias conferidas**: `previa-ambience-chuva-beiral.png` (gotas
  param no telhado; abrigo aberto direta 1,00/teto 0,00, beiral
  0,00/1,00), `previa-ambience-vale-neblina.png` (vale 0,59, pico
  0,00), `previa-ambience-entardecer.png`,
  `previa-ambience-noite.png` (lua em fase, 54 vaga-lumes do pool).
- **Não visto no Windows do David**: ele confere pelo **passo 35**
  do TESTE-WINDOWS.

## v12 v-blocos — cerca, muro, portão, alçapão, lanterna e trilho (2026-12-13)

- **Blocos 243–271** (registro 272): cerca de carvalho (243), muro de
  pedregulho (244), portão fechado/aberto × 4 facings (245–252),
  alçapão baixo/cima × fechado/aberto × 4 dobradiças (253–268),
  lanterna em pé/pendurada (269/270, **luz 15**), trilho (271, sem
  colisão). Itens 593–599 (incl. pepita de ferro, que faltava);
  tiles 302–305 (alçapão, lanterna, trilho reto/curva; atlas 390).
- **Conexão automática**: cerca/muro/portão ligam braços entre si e
  em bloco opaco cubo cheio, derivados dos vizinhos no meshing e na
  colisão (ID único, como cabo/conduíte). Colisão de cerca/muro/
  portão fechado até **1,5** — pulo (ápice ~1,13) não atravessa,
  nem o auto-step sobe (guard por altura da caixa) e a extensão da
  célula de baixo entra em `collision_boxes`; mobs idem. Alçapão
  fino 3/16; trilho lâmina sem colisão, precisa de chão.
- **Modelos do David** (runtime, nada embutido): mapeamentos
  111 → **140** (multipart da cerca/muro = só poste + braços
  `*_side` girados por vizinho; portão/alçapão/lanterna por
  variante; trilho reto/curvas por shape). Se braço/forma faltar,
  cerca/muro/trilho caem **inteiros** no fallback procedural
  (poste+braços próprios, trilho plano com UV girado), nunca
  meio-modelo. Texturas/ícones/nomes/loot/receitas vanilla pelo
  NAME_MAP; fallback procedural desenhado para os 4 tiles novos.
- **Interação**: portão e alçapão abrem/fecham no botão direito
  (som de porta; agachado coloca bloco sem abrir); colocação com
  facing/metade/dobradiça clássicos; lanterna pendura clicando
  embaixo de bloco, em pé exige apoio (cerca vale), cai como item
  se o apoio quebrar. Receitas clássicas: cerca 3, portão 1,
  alçapão 2, muro 6, lanterna (8 pepitas + tocha), trilho 16,
  pepita ↔ barra. Criativo inclui os itens pelo catálogo.
- **Números**: **478/478 testes** (466 + 12 em
  `tests/blocos_v12.rs`: registro, receitas, loot/nomes, conexão,
  forma do trilho, colisão 1,5 com jogador pulando, abrir/fechar,
  colocação/apoio, luz 15 no mundo, criativo, meshing procedural e
  com modelo via fixtures, fallback sem braço), 1 ignorado;
  `cargo check --features render,audio` limpo; cross Windows OK.
  Exe `techcraft-v-blocos.exe` **19.294.586 bytes**, SHA-256
  `11136adf…902af`, updater 12/`v-blocos`, raiz + `entrega/` +
  `release-v12/` pronta, **sem push** — aguarda aprovação do David.
  Pacotes/checksums regenerados e verificados (`unzip -t`), sem
  arquivos dele.
- **Prévia conferida**: `previa-blocos-v12-procedural.png` (linhas
  13–16 do preview_blocos: cerca+portão, canto, portão aberto,
  muro, alçapões, lanternas, trilho reto/curva/espelho).
- **Limitações honestas**: trilho sem junção T/cruz (vira reta no
  eixo com dois lados), sem trilho inclinado, isolado nasce N-S;
  sem carrinho (trilho é construção); muro sempre com poste (sem
  side_tall), portão sem rebaixamento in_wall, dobradiça do portão
  aberto simplificada (encosta na lateral); portão/alçapão sem
  redstone; só carvalho/pedregulho (outras madeiras/pedras depois).
  Vilas/estruturas ficam para a frente seguinte.
- **Não visto no Windows do David**: ele confere pelo **passo 36**
  do TESTE-WINDOWS.

## v13 v-vilas — vilas e estruturas mais ricas (2026-12-13)

- **Estilo por bioma** (`VillageStyle`): carvalho (planície/floresta),
  arenito com telhado plano e caixa d'água (deserto/praia), pinheiro
  com neve no telhado (taiga nevada), acácia (savana), tronco de
  selva (selva). Sítio continua procurando lugar plano fora de
  rio/lago/montanha (6 candidatos determinísticos, v8).
- **Casas variadas por profissão**: ferreiro 7×5 com chaminé de
  pedregulho, fornalha e bigorna fora; bibliotecário parede alta
  com estantes e lanterna pendurada; fazendeiro com varanda de
  cerca e composteira; clérigo com caldeirão e jardim murado.
  Lanterna ao lado de cada porta.
- **Estruturas novas**: plantação cercada com portão, canal de
  irrigação com passarelas de alçapão, baú de colheita; curral
  cercado com portão, cocho, abrigo de lajes e lanterna pendurada;
  barraca de mercado com toldo de lã, balcão de alçapões e baú;
  poço com anel de muro e lanterna pendurada; bancos na praça;
  postes de lanterna (cerca + lanterna luz 15) nos cantos da praça
  e a meio caminho de cada rua; caminhos diagonais para
  plantação/curral/mercado. Baús com saque único: 4 casas +
  plantação + mercado = 6.
- **POIs reserváveis** (`PoiKind`/`PoiBook`): cama, estação, praça,
  plantação, curral e mercado com capacidade por tipo, dono,
  renovação e expiração. Rotina usa: fazendeiro na plantação,
  reunião na praça ao entardecer, mercado/curral no passeio;
  reserva transitória no aldeão (save inalterado).
- **Números**: **484/484 testes** (478 + 6 em `tests/vilas_v13.rs`),
  1 ignorado; `cargo check --features render,audio` limpo; cross
  Windows OK. Exe `techcraft-v-vilas.exe` **19.311.815 bytes**,
  SHA-256 `6533e771…15c9`, updater 13/`v-vilas`, raiz + `entrega/`
  + `release-v13/` pronta, **sem push** — publicação v8–v12
  aguarda aprovação do David no cartão do GitHub. Pacotes/
  checksums regenerados e verificados (`unzip -t`), sem arquivos
  dele.
- **Prévia conferida**: `previa-vila-v13.png` (vista de cima +
  elevação da vila real perto do spawn: praça, casas, mercado,
  curral e plantação cercados, lago sem invadir).
- **Limitações honestas**: sem pathfinding (aldeão anda reto ao POI
  e pode encostar na cerca do curral/plantação; portão não abre
  sozinho para ele), curral sem animais próprios (ecossistema é
  quem povoa), uma planta de vila por estilo (sem variantes de
  tamanho de vila), mercado sem vendedor fixo.
- **Não visto no Windows do David**: ele confere pelo **passo 37**
  do TESTE-WINDOWS.

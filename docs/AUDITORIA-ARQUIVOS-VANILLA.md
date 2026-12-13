# Auditoria de arquivos vanilla aproveitáveis — TechCraft

Data: 2026-12-12. Frente: auditoria + ganho rápido (lang pt_br e
receitas) em `jogo/src/vanilla_data.rs`, com desempenho em primeiro
lugar.

## Princípio (David, 2026-12-12)

> **"Pega oq dá e adapta oq não dá"** — o que existe como arquivo na
> cópia dele, o jogo lê em runtime e aproveita; o que não existe como
> arquivo (modelos de entidade, IA, física, comportamento),
> replicamos com código próprio.

Regras que valem para todas as categorias abaixo (as mesmas do
pacote de texturas):

- **Nada embutido nem distribuído.** O jogo só lê, em runtime, arquivo
  que o próprio David colocou ao lado do executável. Sem arquivo, o
  jogo funciona igual com os dados próprios (fallback sempre).
- **Carregar uma vez na abertura e converter (bake)** para tabelas
  compactas próprias. Nada de interpretar JSON por frame, por chunk
  ou por clique: custo de frame alvo é **zero**; custo de abertura é
  pago uma vez e registrado no `jogo.log`.
- **Mapa explícito nosso ↔ vanilla.** Só entra o que tem equivalente
  claro no nosso registro (item/bloco/mob). O resto é pulado e
  contado no log, nunca chutado. Item tech/cinética/digital nosso
  não tem equivalente vanilla e continua com nome/receita próprios.
- **Identidade interna não muda.** Nosso nome PT sem acento continua
  sendo a chave interna (ícone do texpack, classificação do HUD,
  save). Nome vanilla é só exibição.

## Onde as coisas realmente moram (o ponto que muda o plano)

A cópia do David tem **três** lugares, não um:

| Lugar | O que tem | O que NÃO tem |
|---|---|---|
| `.jar` do cliente (`versions/<versão>/<versão>.jar`) | texturas, modelos, blockstates, `data/` inteiro (receitas, loot, tags, worldgen), `sounds.json`, fonte, colormap, `lang/en_us.json` | **pt_br** (só en_us), **arquivos .ogg** de som |
| `assets/objects` do launcher (endereçado por `assets/indexes/*.json`) | **lang de todos os idiomas (pt_br)**, **sons .ogg**, unihex da fonte, ícones | modelos, receitas, loot, tags (isso é do jar) |
| Resource pack / pasta extraída | o que o pack trouxer (`assets/minecraft/...`) | `data/` (datapack é outro formato) |

Consequência prática: **só o jar não dá pt_br, e só a pasta `assets`
não dá receitas.** O carregador novo (`vanilla_data.rs`) já mescla
fontes por peça: receitas podem vir do jar e o pt_br da pasta
`assets`, na mesma abertura. O `textures.zip` que o David já enviou
(só texturas) é pulado sem erro nessa busca.

### Atualização 2026-12-12: o `assets.zip` que o David enviou

Ele enviou `assets.zip` (4,8 MB, 8.603 arquivos) extraído do jar
dele: `assets/minecraft/models` (3.894), `blockstates` (1.063),
`textures` (3.305, mesma base do `textures.zip`), `particles` (100),
`atlases`, `font`, `shaders` e `lang/en_us.json` (só en_us).
**Não contém `data/`** (receitas/loot/tags/worldgen) **nem sons**,
e o pt_br não veio (fica nos `objects` da instalação, como previsto
acima). Ajuste de decisão:

- **Já na mão dele, candidatos reais de próxima build:** models +
  blockstates, partículas (definições + sprites) e font. O parser
  JSON próprio foi validado contra esses arquivos reais e a
  cobertura dos nossos blocos foi contada (ver "Validação no arquivo
  real" no fim) — sem copiar asset dele para o repositório/pacotes.
- **Atualização seguinte (mesmo dia):** o David enviou também o jar
  1.21.1 sem o `assets/` (23 MB, 15.418 arquivos, pasta extra por
  cima): `data/minecraft/` completo — recipe 1.291, loot_table
  1.199, tags 553, worldgen 973, structure 1.337, advancement
  1.415, enchantment 43, painting_variant, damage_type etc. — mais
  os `.class` ofuscados, que **não são lidos nem descompilados**
  (comportamento continua código nosso; só JSON de `data/` é
  usado). Com os dois zips, temos os arquivos reais completos para
  testar tudo, exceto sons e pt_br (objects da instalação).
  Receitas/loot/tags estão, portanto, **na mão para testar parser e
  medir cobertura** (números reais no fim deste documento).
- **Formato aceito ao lado do exe (escolha documentada):** o ideal
  para o David é **um arquivo só: o jar inteiro renomeado**
  (`texturas-minecraft.jar` ou `dados-minecraft.jar`), que traz
  `assets/` + `data/` juntos. Os zips separados que ele enviou
  (`assets.zip`, zip com `data/`) também são aceitos e mesclados por
  peça, com ou sem pasta extra por cima, junto da pasta `assets` do
  launcher quando houver. pt_br e sons continuam vindo dos
  `objects` da instalação.

Layouts aceitos hoje para dados (igual ao espírito do texpack):
`texturas-minecraft.jar/.zip`, `dados-minecraft.jar/.zip`,
`texturas-minecraft`, pasta `assets`, `textures.zip`, `textures` ao
lado do exe ou na pasta atual; ou `DADOS_MINECRAFT=<caminho>`
(arquivo ou pasta; `nenhum`/`off` desliga). Dentro da fonte:
`assets/minecraft/lang/pt_br.json`, `minecraft/lang/...`, `lang/...`,
índice de assets do launcher, e `data/minecraft/recipe/...`
(1.21+) ou `recipes/...` (pré-1.21), com ou sem pasta extra por cima.

## Tabela de decisão

Custo de abertura/memória são estimativas de ordem de grandeza para
jar 1.21.x, a confirmar pelo `jogo.log` na máquina do David; custo de
frame é o desenho (bake), não medição.

| Categoria | Onde fica | Ganho de criação | Custo (abertura / memória / frame) | Decisão | O que o David coloca ao lado do exe |
|---|---|---|---|---|---|
| **Lang pt_br** | `assets/minecraft/lang/pt_br.json` — na prática nos `assets/objects` do launcher (jar só tem en_us) | Nomes oficiais com acento/maiúscula de 226 itens/blocos/mobs nossos, sem inventar tradução; fonte única para tooltip, tela de morte, comércio etc. | Parse de ~1–2 MB uma vez (ms); bake guarda só os nomes mapeados (<100 KB); frame: lookup HashMap só ao desenhar rótulo | **Adotar agora — feito** (`vanilla_data.rs`; falta ligar na UI, ver abaixo) | Pasta `assets` copiada da `.minecraft` **ou** `DADOS_MINECRAFT` apontando para a `.minecraft`/`assets`; alternativa: extrair o pt_br para `assets/minecraft/lang/pt_br.json` |
| **Receitas** | `data/minecraft/recipe/*.json` no jar (pré-1.21: `recipes/`); **veio no zip de `data/`** | Grade/ingredientes/saída/quantidade oficiais de shaped, shapeless e fundição, em vez de manter tabela manual; cobre o que esquecermos | ~1–3 mil arquivos pequenos: parse+conversão na abertura (dezenas de ms estimados); bake: centenas de receitas próprias (KBs); frame: zero | **Adotar agora — feito como dados** (convertidas e contadas no arquivo real; troca da fonte do crafting é a próxima build) | **Jar completo** renomeado (`texturas-minecraft.jar`/`dados-minecraft.jar`, um arquivo só) ou o zip de `data/` que ele já tem |
| **Loot tables** | `data/minecraft/loot_table/{blocks,entities,chests,gameplay}/*.json` no jar (pré-1.21: `loot_tables/`); **veio no zip de `data/`** | Drop oficial de bloco/mob/baú: quantidades, raro, fortuna/toque suave, saque, explosão — hoje espalhado em `mobs.rs`/`block.rs`/`drops.rs` | ~1 mil arquivos na abertura; bake: tabela por bloco/mob (KBs); frame: zero (só no evento de drop) | **Roadmap 1** (próxima depois de ligar lang/receitas) | Mesmo jar |
| **Tags** | `data/minecraft/tags/{block,item,entity_type,...}/*.json` no jar; **veio no zip de `data/`** | Grupos oficiais: `planks`, `logs`, `mineable/pickaxe`, `needs_iron_tool`, inflamável, folhas… Destrava receita com tag sem tabela manual e ferramenta certa por bloco | ~200 arquivos; bake: bitsets por bloco/item (KBs); frame: zero | **Roadmap 2** (receita hoje usa tabela manual de tags comuns) | Mesmo jar |
| **Models block/item + blockstates** | `assets/minecraft/models/{block,item}/*.json`, `assets/minecraft/blockstates/*.json` no jar — **já veio no `assets.zip`** (3.894 models, 1.063 blockstates) | Forma oficial de bloco não-cubo (escada, laje, porta, tocha, planta, pistão, caldeirão, bigorna, atril, rebolo, suporte de poções, funil, composteira, farol, mesa de encantamento…) e item 3D na mão/inventário | Abertura: resolver cadeia de `parent` de ~1 mil modelos e assar quads (MBs se assar tudo; assar só os nossos blocos); **frame/meshing: risco real** — quad não-cubo muda meshing, AO, luz por face, ordenação de transparente | **Roadmap 3, por subconjunto — candidato real de próxima build** (arquivo já na mão; só blocos nossos não-cubo, cubo continua no caminho rápido atual) | `assets.zip` que ele já tem (ou o jar) |
| **Colormap** | `assets/minecraft/textures/colormap/{grass,foliage}.png` no jar | Tingimento oficial de grama/folhas por bioma (temperatura/umidade), em vez do tingimento fixo de planície atual | 2 PNGs 256×256 na abertura; bake: cor por bioma nosso; frame: zero (cor de vértice no meshing) | **Roadmap 4** (barato, visual) | Mesmo jar |
| **GUI sprites** | `assets/minecraft/textures/gui/sprites/**` no jar (HUD já aproveitado pelo texpack) | Telas oficiais: inventário, bancada, fornalha, baú, encantamento, preparo, botões/widgets | Sprites assados em atlas na abertura; frame: zero além do desenho atual; esforço é layout de cada tela, não o arquivo | **Roadmap 5** (tela a tela) | Mesmo jar |
| **Particle sprites + definições** | `assets/minecraft/particles/*.json` (100, **já veio**) + `assets/minecraft/textures/particle/*.png` no jar/`assets.zip` | Sprite oficial de fumaça, chama, coração, quebra de bloco etc., com a lista de sprites de cada partícula | Atlas pequeno na abertura; frame: o mesmo desenho de partícula de hoje | **Roadmap 6 — candidato real de próxima build** (arquivo já na mão; barato se o sistema de partículas aceitar sprite) | `assets.zip` que ele já tem |
| **Paintings** | `assets/minecraft/textures/painting/*.png` + `data/minecraft/painting_variant/*.json` (1.21+) | Quadros colocáveis oficiais (arte + tamanho) | Atlas na abertura; frame: zero; falta sistema de quadro (entidade/bloco, colocação) | **Roadmap 7** (ganho depende de criar o sistema) | Mesmo jar |
| **Font** | `assets/minecraft/textures/font/ascii.png` + `assets/minecraft/font/default.json` — **já veio no `assets.zip`**; unihex nos `objects` | Fonte oficial com acentos e larguras certas | Atlas de glifos na abertura; frame: zero; esforço médio (providers, avanço, unihex) e nossa fonte 5×11 já cobre acento PT | **Roadmap 8 — candidato real** (arquivo já na mão; só se a fonte atual incomodar) | `assets.zip` que ele já tem (+ pasta `assets` para unihex) |
| **Worldgen / dimensões / biomas** | `data/minecraft/worldgen/**`, `dimension/`, `dimension_type/`, `structure/*.nbt` no jar | Parâmetros de bioma (cor, temperatura, spawns), tipo de dimensão e peças de estrutura (.nbt) oficiais | Arquivos são **receita para um motor que é código** (density functions, features, noise): adotar fiel = reimplementar o motor de geração; abertura/memória grandes, frame de geração em risco | **Não adotar o motor**; roadmap seletivo: parâmetros de bioma/dimensão assados e, um dia, estruturas `.nbt` com mapa de blocos | Mesmo jar (só para o seletivo) |
| **Sons** | `assets/minecraft/sounds.json` no jar; `.ogg` nos `assets/objects` | Som oficial por evento | — | **Já em andamento** (outro agente: `audio`/`soundpack`); só referenciado aqui | Pasta `assets` / índice do launcher (como o pt_br) |
| **Texturas** | `assets/minecraft/textures/**` no jar ou zip extraído | Tiles, ícones e HUD oficiais | — | **Já feito** (`texpack.rs`: 207/207 tiles, 201/202 ícones) | `textures.zip` atual já basta; jar também serve |

## O que NÃO é arquivo (replicar com código próprio)

Nenhum arquivo da cópia dele entrega isto — é código do jogo
original, e continua sendo código nosso:

- **Modelos e animações de entidade** (caixas/UV são código Java;
  as texturas `entity/*.png` são arquivo e já são lidas). Frente dos
  modelos de mob em andamento.
- **IA e comportamento**: pathfinding, metas, aggro, rotina de
  aldeão, comércio (tabela de trocas é código), spawn rules além da
  lista de spawners do bioma.
- **Física e colisão**: forma de colisão de bloco/entidade, movimento,
  fluidos, projéteis. O model JSON desenha; quem colide é código.
- **Redstone**: propagação, delay, pistão empurrando — comportamento.
- **Geração de mundo**: noise, density functions como motor,
  features (árvore, minério, caverna) — o JSON só parametriza tipos
  registrados em código.
- **Propriedades de item/bloco**: dureza, resistência, luz emitida,
  stack máximo, durabilidade, velocidade de ferramenta, fome/
  saturação, dano. Não estão nos arquivos de dados (receita/loot só
  referenciam o id). Nossa tabela continua sendo a fonte.
- **Regras de sistema**: encantamento (definição virou dado em
  1.21, mas o efeito é código), preparo de poções, combate, XP,
  fome, clima, ciclo dia/noite.

## Detalhes e riscos por categoria

### Lang pt_br (feito)
- Parser JSON próprio com limites (32 MB, profundidade 64, 2 M nós);
  arquivo quebrado vira aviso no log e fallback, nunca crash.
- Bake guarda **só** os nomes mapeados (`NAME_MAP`, 226 entradas
  com alternativas para renomeação entre versões, ex.
  `zombified_piglin`/`zombie_pigman`). O resto das ~7 mil chaves é
  descartado: memória mínima e nenhuma tentação de usar chave sem
  mapa.
- Código de formatação `§x` é removido; valor não-string é ignorado.
- **Integração pendente (próxima build, arquivo de UI):** trocar
  `def.name` por `vanilla_data::display_name_or(def.name)` **só onde
  o nome é mostrado ao jogador** (tooltip do inventário, nome do
  item na mão, mensagens). Nunca onde o nome é chave interna
  (`texpack::item_icon`, `hud::classify_icon`). Chamar
  `vanilla_data::global()` na abertura, junto do texpack, para o
  bake ficar fora do primeiro frame. A fonte do HUD já desenha
  acentos do português, então "Pão"/"Maçã" renderizam.
- Risco: baixo. Pior caso é nome oficial diferente do nosso apelido
  (ex.: nosso "tronco" vira o nome do carvalho) — é o comportamento
  desejado e reversível desligando a fonte.

### Receitas (feito como dados)
- Formatos aceitos: shaped (pattern+key), shapeless e smelting;
  ingrediente como string, `{"item":...}`, `{"id":...}` (1.20.5+),
  `{"tag":...}`, `#tag` e lista de alternativas; resultado
  `{"id","count"}` ou `{"item","count"}`.
- Id vanilla resolve pelo nosso nome + registro de itens; variantes
  que unificamos (madeiras, minério de ardósia, lajes/escadas de
  outras madeiras) colapsam e são **deduplicadas** por assinatura.
- Tipo sem sistema nosso (blasting, smoking, campfire,
  stonecutting, smithing, transmute) e id sem equivalente são
  pulados e contados (`recipes_seen`/`recipes_skipped` no log).
- **Não trocou o runtime nesta build**: `crafting::recipes()` e
  `furnace::smelt_recipe()` continuam valendo. Próxima build: se
  `vanilla_data::global()` tiver receitas, mesclar com as nossas
  (as nossas tech/cinética/digital não existem no vanilla e têm de
  continuar; em conflito de mesma saída/grade, decidir e registrar)
  e testar com o David antes de aposentar a tabela manual.
- Risco: médio-baixo. Receita oficial pode mudar equilíbrio que
  ajustamos (quantidade/ingrediente) — por isso a troca é build
  própria com teste, não automática.

### Loot tables (roadmap 1)
- Formato: pools → entries (item/tag/tabela aninhada) com
  conditions (fortuna, toque suave, saque, explosão, ferramenta,
  chance) e functions (set_count, apply_bonus, explosion_decay,
  smelt...). Subconjunto que cobre bloco/mob nosso é bem menor que
  o formato inteiro; o resto pula com contagem, como receita.
- Bake: por bloco/mob, lista de (item, min, max, condição simples).
  Drop continua evento raro: custo de frame zero.
- Esforço: médio (interpretador de subconjunto + mapa de itens já
  existe do lang/receitas). Risco: semântica de condição mal lida
  mudar drop silenciosamente — mitigar com teste por bloco/mob
  conhecido e fallback para a tabela atual quando a tabela vanilla
  não converter inteira.

### Tags (roadmap 2)
- Arquivo é lista de ids com referência `#outra_tag` e flag
  `required`. Resolver recursivo com teto, assar bitset por
  bloco/item nosso. Barato e destrava: ingrediente de receita sem
  tabela manual, `mineable/*` + `needs_*_tool` para ferramenta
  certa, `logs`/`leaves`/`planks` para geração e comportamento.
- Esforço: baixo-médio. Risco: baixo (dado declarativo).

### Models + blockstates (roadmap 3, subconjunto)
- Model JSON: `parent` (cadeia), `textures` (variáveis `#all`),
  `elements` (caixas com faces/UV/rotação), `display` (mão,
  inventário, chão). Blockstate: `variants`/`multipart` por estado.
- O ganho real é bloco não-cubo nosso ganhar a forma oficial. O
  custo real não é parsear: é o **meshing** aceitar quad arbitrário
  com luz/AO por face sem derrubar o caminho rápido do cubo, e o
  item 3D entrar no inventário/mão. Fazer por subconjunto (primeiro
  estações de trabalho e plantas/tocha, que já têm geometria
  especial), medindo FPS no F3 a cada passo, como no texpack.
- Colisão continua nossa (model não colide).
- Esforço: alto. Risco de desempenho: o maior da lista — por isso
  não é ganho rápido e não entra sem medição.
- **Feito (v-modelos-bloco, 2026-12-12 noite)**: subconjunto
  não-cubo + estações de cubo com faces distintas, 111/111 blocos
  do mapa convertidos no arquivo real (1.007 quads, 216 arquivos
  lidos), fallback inteiro por bloco, bench headless antes/depois
  no PROGRESSO.md. Pendências: item 3D na mão/inventário
  (`display`), baú/cama/crânio (entidade no vanilla), AO por
  vértice em quad arbitrário.

### Colormap / GUI / particle / painting / font (roadmaps 4–8)
- Todos são "sprite/atlas + layout nosso": arquivo barato, esforço
  está no sistema que consome. Colormap é o mais barato (cor por
  bioma assada, entra no meshing como cor de vértice). GUI sprite
  por tela, sem trocar layout de uma vez. Particle só se o sistema
  atual aceitar sprite sem custo novo por partícula. Painting exige
  sistema de quadro antes. Font por último: a nossa já cobre PT.

### Worldgen (não adotar o motor)
- `worldgen/biome` traz temperatura, umidade, cores e spawners —
  assável como tabela de referência para nossos biomas (cor de
  água/folha, quem nasce onde). `dimension_type` traz altura, luz
  ambiente, teto — assável. Isso é barato e honesto.
- `noise_settings`/`density_function`/`configured_feature` são um
  programa para o motor de geração original. Reimplementar o motor
  para "ler o arquivo" custaria mais que nossa geração inteira e
  colocaria o desempenho de chunk em risco. **Não adotar.**
- Estruturas `.nbt` (vila, templo, fortaleza) são o meio-termo
  interessante um dia: parser NBT binário + paleta de blocos mapeada
  para os nossos + rotação. Esforço médio-alto, ganho visual alto,
  custo só na geração da estrutura. Fica depois de loot/tags/models.

## Roadmap priorizado

1. **Ligar lang na UI + chamar `global()` na abertura** (pequeno;
   destrava o ganho já feito). Depois, **trocar/mesclar fonte de
   receitas** com teste do David.
2. **Loot tables** (subconjunto bloco/mob/baú) com fallback.
3. **Tags** assadas em bitset; aposentar tabela manual de tags de
   receita e usar `mineable/needs_*` na ferramenta.
4. **Colormap** por bioma.
5. **Models/blockstates por subconjunto** não-cubo, com medição de
   FPS por etapa; item 3D na mão/inventário só depois.
6. **GUI sprites** tela a tela; **particle sprites**.
7. **Paintings** (sistema + sprites) e **font** oficial, se fizer
   falta.
8. **Seletivo de worldgen**: parâmetros de bioma/dimensão assados;
   estruturas `.nbt` como projeto próprio. Motor de worldgen:
   não adotar.

## O que o David precisa colocar ao lado do exe

O `assets.zip` que ele já enviou pode ir ao lado do exe como está
(models/blockstates/particles/font para as próximas builds; para
lang/receitas ele não basta). Para o ganho já feito funcionar
inteiro, faltam **duas peças** (uma vez só, cópia — não mover o
original):

1. **Receitas/loot/tags**: o mais simples é uma cópia do **jar
   inteiro** renomeada para `texturas-minecraft.jar` (um arquivo só
   com assets+data; serve também para texturas) ou
   `dados-minecraft.jar`. Os zips separados que ele já enviou
   (`assets.zip` + zip de `data/`) também funcionam mesclados.
2. **Nomes pt_br** (e sons): cópia da pasta `assets` da
   `.minecraft` ao lado do exe (é onde o pt_br mora, nos
   `objects`), **ou** variável `DADOS_MINECRAFT` apontando para a
   `.minecraft` dele. Só o jar/`assets.zip` não traz pt_br — nesse
   caso o log avisa e os nomes próprios continuam, sem quebrar
   nada.

Conferência rápida: abrir o jogo e olhar o `jogo.log` — a linha
`dados vanilla: ...` diz quantos nomes resolveram e quantas receitas
converteram/pularam. `DADOS_MINECRAFT=off` volta tudo ao próprio
sem apagar arquivo.

## O que foi implementado nesta frente

- `jogo/src/vanilla_data.rs` (novo): parser JSON próprio com
  limites; leitor de fonte jar/zip **por seek** (só diretório
  central + entradas que interessam; o jar inteiro nunca vai para a
  memória; inflate reutilizado do `texpack`, já público), pasta
  extraída e índice de assets do launcher; mescla de fontes por
  peça; `NAME_MAP` (226 nomes) com bake do lang; conversão de
  receitas shaped/shapeless/smelting para `crafting::Recipe` /
  `furnace::SmeltRecipe` com deduplicação e contagem de puladas;
  API `global()` / `display_name()` / `display_name_or()` com log
  via `diag::info`.
- `jogo/tests/dados_vanilla.rs` (novo): fixtures sintéticas
  (nenhum arquivo real) de parser, lang, índice de assets, receitas,
  jar sintético, mescla, fonte só-de-texturas, arquivo quebrado,
  env off e ordem de descoberta; mais a garantia de que todo nome
  do `NAME_MAP` existe no registro de item/bloco/mob.
- `audit_assets()` no mesmo módulo: contagem por categoria,
  validação do parser nos models/blockstates e cobertura de
  blockstate dos nossos blocos — ferramenta de decisão, não roda na
  abertura do jogo. `assets.zip` entrou nos nomes de descoberta.
- Este documento. Nenhum arquivo das frentes paralelas
  (mob/textura, teclas/tela cheia, sons) foi tocado; em `lib.rs`
  entrou só a linha `pub mod vanilla_data;`.

## Validação no arquivo real (2026-12-12)

Rodado com `audit_assets()` sobre os arquivos que o David enviou
(leitura em runtime, nada copiado para o repositório):

**`assets.zip`** (8.448 entradas de arquivo): models de bloco 2.137,
models de item 1.754, blockstates 1.062, definições de partícula 99,
sprites de partícula 229, arquivos de font 12, texturas 2.933.
Parser JSON próprio: **4.953/4.953 models+blockstates parseados, 0
falhas**. Cobertura: **101/101 blocos nossos mapeados têm blockstate
oficial** (nenhum faltando). Lang: só en_us (6.881 chaves), e ele
resolve **226/226 nomes do nosso mapa** — ou seja, quando o pt_br
vier dos `objects`, a cobertura esperada é total; o que falta é só
a fonte, não o mapa.

**Zip de `data/` (jar 1.21.1 sem assets)**: recipe 1.290 arquivos,
loot_table 1.178, tags 530, enchantment 42, worldgen 896,
advancement 1.399, structure 1.180. Parser JSON próprio:
**3.040/3.040 JSON de receita/loot/tag/encantamento parseados, 0
falhas** (`.class` não foi lido). Receitas reais convertidas para o
nosso formato: **109 shaped/shapeless + 17 fundições** (de 1.291
arquivos vistos na carga normal; o resto é item sem equivalente
nosso ou tipo sem sistema nosso — pulado e contado, como
desenhado). Loot: **94/101 blocos nossos mapeados têm loot table de
bloco** na fonte. Tags: 3.568 valores, 506 resolvem para item nosso
(o resto é conteúdo que ainda não temos). Leitura completa dos dois
arquivos reais pela auditoria levou ~1,5 s no total — e a auditoria
parseia tudo; a carga normal do jogo lê só lang+receitas.

## Implementado na v-dados (2026-12-12, noite)

Loot tables, tags e receitas/fundição saíram do roadmap e estão
no runtime (`src/vanilla_loot.rs` + `vanilla_data.rs`), bake uma
vez na abertura (~115 ms no zip de `data/` real), fallback
integral para tabelas próprias quando a tabela vanilla não
converte inteira. Cobertura real: loot blocos 159/163 variantes
mapeadas, mobs 9/12 (ovelha preservada sem tosquia; zumbi/coelho
fallback), baús 0/5 (item sem equivalente em todos); tags
365/365 arquivos block/item/entity_type (413/2.915 valores
resolvidos); receitas 111 + 18 fundições convertidas, mescla
+28 novas/82 duplicadas/1 conflito (tábuas, própria venceu) e
+8 fundições novas. Detalhes e decisões no `PROGRESSO.md`
(seção v-dados). Resta do roadmap: models/blockstates de bloco.

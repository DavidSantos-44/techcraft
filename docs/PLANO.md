# Projeto Voxel do David — plano inicial

Data: 2026-12-12
Status: base ampla feita em 2026-12-12 — fundação, mundo em streaming, survival/construção/redstone, performance/visual, encantamento/preparo, dimensão infernal/portal, tech unificada, armazenamento digital com autocrafting recursivo, cinética própria, vila/aldeões/comércio, dimensão final com chefe, biomas por temperatura/umidade, clima dinâmico e estruturas de bioma (templo/navio), alquimia e efeitos com suporte de poções/aranha/coelho/ghast, chefe wither invocado em T de areia de almas, farol com pirâmide mineral/feixe/efeitos, élitros em baú de ilha externa com planar e foguete de papel, save v15 com migrações e áudio procedural próprio (síntese por código, música desligada por padrão) — ver `PROGRESSO.md`. Pendentes: teste do David no Windows e filtragem da modlist por ele.

## Objetivo
Criar um jogo único e exclusivo para o David, o mais idêntico possível ao Minecraft e aos mods que ele usa em mecânica, progressão e comportamento, mas unificado e otimizado desde o início para o PC dele:
- Acer Nitro 5 AN515-45-R91A
- Ryzen 5 5600H, GTX 1650 4 GB, 16 GB RAM dual channel, Windows 11
- Monitor externo 180 Hz (meta inicial: 1080p estável, sem estourar VRAM)

Sem estimativa de tempo: fazer pedaço por pedaço e ir vendo como fica. David disse em 2026-12-12 que atualmente tem muito tempo livre para dedicar a isso.

## Decisões do David (2026-12-12)
- 100% offline, singleplayer apenas. Sem acesso online, sem multiplayer, sem servidor.
- Idêntico, não apenas parecido: mecânicas, progressão e comportamento iguais aos do Minecraft e dos mods, na medida do possível.
- Unificado: o que os mods têm de semelhante vira um sistema só (um tubo, uma energia, um armazenamento); só se mantém separado o que cada mod tem de diferente/único.
- Passo a passo: primeiro o jogo base, depois os sistemas dos mods, um pedaço de cada vez.

## Princípio do David (2026-12-12): "pega oq dá e adapta oq não dá"
- O que existe como **arquivo** na cópia dele (texturas, sons, lang,
  modelos/blockstates de bloco, receitas, loot, tags...), o jogo lê
  em runtime do arquivo dele ao lado do executável e aproveita —
  carregando uma vez na abertura e convertendo para tabelas próprias
  (bake), zero custo por frame, fallback procedural/próprio sempre,
  nada embutido nem distribuído.
- O que **não** existe como arquivo (modelos de entidade, IA,
  física, comportamento, geração de terreno, redstone), replicamos/
  adaptamos com código próprio até ficar igual. `.class` do jar não
  é lido nem descompilado.
- Auditoria categoria a categoria: `AUDITORIA-ARQUIVOS-VANILLA.md`.
- Atualizador automático via releases do GitHub dele
  (`DavidSantos-44/techcraft`): ele não baixa mais exe manualmente
  para substituir na pasta (ver `ATUALIZADOR.md`).

## Como tratar o "idêntico"
- Mecânica, receitas, progressão, números e comportamento: replicar igual.
- Código da Mojang/dos mods: não copiar; escrever o nosso que se comporta igual.
- Visual vanilla: caminho possível é ler os assets da cópia legal do próprio David no PC dele, como o Horizon faz, em vez de distribuir assets. Para mods, recriar o visual/comportamento.
- Uso pessoal e offline, sem distribuição, reduz o problema, mas não autoriza copiar código/assets de terceiros para distribuir.

## Decisões que dão a leveza
- Offline/singleplayer: sem rede, sem sincronização, sem servidor separado
- Sem API de mods: conteúdo embutido e orientado a dados
- Sistemas unificados de energia, fluidos, itens e armazenamento
- Mundo, renderização e entidades pensados para 4 GB de VRAM
- Orçamento de performance: RAM bem abaixo dos 8 GB do modpack atual e VRAM com folga

## Fases, cada uma jogável
1. Fundação: janela, câmera, chunk, quebrar/colocar bloco, colisão, salvar mundo
2. Mundo: terreno infinito, cavernas, minérios, árvores, dia/noite, iluminação
3. Survival: inventário, crafting, ferramentas, vida/fome, mobs, agricultura, redstone, dimensões, encantamento — conforme o inventário do que ele usa
4. Tech unificado: energia, máquinas, tubulação única, armazenamento/automação
5. Diferenciais de cada mod, um por vez: cinética do Create, rede do AE2, processamento do Mekanism/GTCEu, espaço, etc.

## Próximo passo: inventário de unificação
Usar a modlist de 321 mods (`modlist-5acafec9.txt`, 2026-12-04) e classificar cada mod em:
- Biblioteca/performance/QoL: não vira conteúdo, vira requisito do motor
- Duplicado: entra no sistema unificado
- Único: entra como diferencial
- Não usa / não quer: fora

## Stack e visual (decidido em 2026-12-12)
- Linguagem: Rust. Muse faz todo o código; David gerencia, testa e decide.
- Motor próprio, sem engine pesada: janela/entrada, renderização via wgpu (Vulkan/DirectX 12 no Windows), chunks e meshing multithread, dados orientados a cache.
- Visual puxado para Bedrock/Minecraft Dungeons, esteticamente bonito, com shader embutido e leve: cor vibrante com color grading, sombras suaves, névoa, bloom leve, água bonita, céu e luz dinâmica.
- Beleza com orçamento: presets Leve / Bonito / Ultra. O preset Bonito é o alvo no PC do David; efeito caro entra só se couber no orçamento de GPU/VRAM da GTX 1650 4 GB.

## Decisões pendentes do David
1. Confirmar a lista do que é indispensável do vanilla no inventário
2. David vai filtrar a modlist: tirar o que não usa e adicionar o que quer, e enviar a lista nova para reclassificação

## Direção permanente (2026-12-12, noite): geografia real, natureza real, imersão

David: o mundo está raso (poucas cavadas e já bedrock), sem sistemas
de cavernas/túneis, e o worldgen é pobre. A reforma NÃO é imitar o
vanilla: é **superar o vanilla com geografia fiel à realidade**,
mundo vivo e ambientação forte. Frentes permanentes, nesta ordem:

1. **Worldgen geográfico (v8)**: profundidade estilo vanilla
   (superfície ~y64, bedrock ~y-64, deepslate, minérios por faixa),
   relevo com lógica (cadeias de montanhas contínuas, vales,
   planaltos, falésias, planície costeira, praia, plataforma
   continental, oceano profundo), biomas com transição suave
   (temperatura/umidade/continentalidade/erosão, lapso térmico de
   altitude, sombra de chuva), vegetação por bioma, estruturas
   coerentes, cavernas/túneis/ravinas com entradas, lava/água
   subterrânea. Save antigo compatível (migração; área editada
   preservada, área nova com geografia nova), 180 FPS mantidos.
2. **Hidrografia de verdade**: rios nascem em altitude (nascente em
   montanha/colina), curso descendente contínuo escavando vale,
   meandros em planície, afluentes se juntando (rede de
   drenagem/bacia hidrográfica), cachoeiras onde o relevo quebra
   (queda com espuma e poço embaixo), lagos em depressões, foz
   desaguando no mar com delta/estuário, largura/profundidade
   crescendo rio abaixo. Água sempre do alto para o baixo: nunca
   rio subindo morro nem cortando seco. Erosão/sedimento: encosta
   erodida, sedimento em foz/várzea, solo fértil perto de rio,
   cascalho/areia nas margens.
3. **Ecossistema vivo** (depois do worldgen; habitat depende dele):
   manadas sociais (pastar, líder, fuga conjunta, filhote seguindo
   mãe), cadeia alimentar e predação reais (predador caça, presa
   foge, saciedade e fome, carcaça/restos, jogador na cadeia),
   ciclo de vida (reprodução, crescimento, envelhecimento, morte
   natural) com população equilibrada por comida/território —
   estável em simulação longa headless. Habitat por bioma/clima,
   herbívoro perto de água/pasto, predador seguindo manada,
   atividade dia/noite por espécie, vegetação viva (grama/flores se
   espalhando, muda crescendo). Simulação por distância (perto
   detalhada, longe resumida), teto de entidades, 180 FPS.
4. **Ambientação/imersão** (junto/depois, builds próprias): clima
   regional vivo (frentes de chuva/tempestade se movendo, chuva/
   neve/neblina por bioma/altitude/estação, trovão/raio/vento),
   efeitos no mundo (poças, solo molhado, rio enchendo, neve
   acumulando/derretendo, gelo, vegetação balançando, partículas:
   folhas, pólen, vagalumes, poeira, spray de cachoeira), luz e
   atmosfera (nascer/pôr do sol, hora dourada, névoa de vale/rio ao
   amanhecer, céu noturno com fases da lua, nuvens com vento),
   paisagem sonora em camadas (vento, chuva por intensidade e
   abrigo, rio/cachoeira por distância, pássaros de dia,
   grilos/sapos à noite, trovão distante vs perto; sons do pacote
   dele quando houver equivalente, procedural no resto), estações
   se viável. Presets Leve/Bonito/Ultra mandam na intensidade;
   Bonito a 180 FPS é a régua.

## Fila pós-v8: polimento de itens + viewmodel (feedback 2026-12-12 23:21)

David: "as texturas dos itens está ficando otima, mas precisa polir e
detalhar mais pra ficar mais parecido, se possivel procure na internet
fotos dos itens para copiar melhor e tambem se atente a textura dos
itens na mão, ta tudo bugado".

1. Ícones próprios (tech/cinética/digital e qualquer procedural)
   redesenhados com mais detalhe e fidelidade ao estilo vanilla —
   referências visuais de itens vanilla como guia de
   proporção/paleta/contorno (desenho nosso; textura real só a do
   pacote dele, nada baixado/embutido de terceiros).
2. Item na mão (viewmodel) bugado: auditar todos os itens segurados
   — textura errada/esticada, orientação, escala, bloco vs item
   plano vs ferramenta 3D, cama/baú miniatura, iluminação. Prévia de
   mão segurando representantes de cada categoria, com pacote e
   procedural, conferida visualmente.
3. Item dropado no mundo e em moldura/suporte (se existir), mesma
   fidelidade.

## Referência da frente ecossistema: revisão GPT Tarefa 2

Resumo completo em `revisao-gpt-ecossistema-resumo.md` (conversa
compartilhada pelo David, resumida 2026-12-13). Base de desenho da
frente "mundo vivo" (depois da geografia v8):

- **População regional persistente como fonte de verdade** — o
  indivíduo visível é amostragem da população da região, não o
  contrário; nada nasce/some porque o jogador olhou ou saiu.
- **Biomassa logística com capacidade de suporte compartilhada**
  entre espécies que competem pelo mesmo recurso.
- **Reprodução com supressão por densidade** (perto da capacidade,
  nasce menos), ciclo de vida e mortalidade natural.
- **Predação por fome/saciedade + resposta funcional Holling III +
  carcaças** (resto aproveitável por necrófagos/jogador).
- **LOD ecológico com conservação populacional exata**: longe =
  números regionais, perto = indivíduos; promover/rebaixar conserva
  o total, sem duplicar nem evaporar animal.
- **Simulador headless antes da IA visual**: equilibrar a matemática
  sem render, com testes de equilíbrio de longo prazo (populações
  estáveis por milhares de ticks, sem extinção/explosão espúria).
- **Calibração em ordem**: recurso → herbívoro → predador, um nível
  trófico por vez, cada um com teste de equilíbrio próprio.

## Referência da frente ícones/viewmodel: revisão GPT Tarefa 3

Resumo completo em `revisao-gpt-arte-viewmodel-resumo.md` (conversa
compartilhada pelo David, resumida 2026-12-13). Base de desenho da
frente logo após a v8 (ícones próprios + item na mão bugado):

- **Biblioteca de materiais com rampas** de cor por material
  (pedra, madeira, metal, cristal...), reutilizada em todos os
  ícones para coerência de paleta com o vanilla.
- **Contorno cromático** (não preto puro): borda escurecida da cor
  do próprio material, como no vanilla.
- **Silhueta primeiro**: forma legível em 16×16 antes de detalhe;
  detalhe entra sem quebrar a leitura.
- **Máquina no inventário como miniatura do modelo 3D** (mesma
  geometria/textura do bloco no mundo, renderizada isométrica),
  em vez de desenho plano separado que diverge do bloco.
- **Viewmodel em três categorias** (bloco, item plano, ferramenta)
  com **extrusão pela máscara alpha** do sprite e **pass próprio**
  de renderização (projeção/iluminação dedicadas, sem vazar para o
  mundo).
- **Diagnóstico UV_DEBUG**: modo que pinta UV/coordenadas para
  achar textura errada/esticada na mão sem adivinhar.
- **Laboratório visual lado a lado com vanilla** (nosso ícone ×
  referência do pacote do David) e **rubrica de aprovação**
  (silhueta, paleta, contorno, detalhe, leitura em tamanho real)
  antes de chamar um ícone de pronto.

## Referência técnica do ecossistema: revisão GPT Tarefa 5 (navegação/IA)

Resumo completo em `revisao-gpt-navegacao-resumo.md` (conversa
compartilhada pelo David, resumida 2026-12-13). Base técnica da
frente do ecossistema, junto com a Tarefa 2:

- **Grafo esparso de superfícies multicamada** com hierarquia
  superfícies → regiões → portais (caverna, ponte, margem de rio
  são camadas/portais, não exceção).
- **Perfis de locomoção por espécie** (altura de passo, nado,
  medo de queda/água, largura do corpo) sobre o mesmo grafo.
- **Atualização incremental com snapshots**: edição de bloco
  invalida só a região afetada; busca roda sobre snapshot
  consistente, nunca sobre mundo mutando no meio.
- **Scheduler de busca com resultado explícito**: "inalcançável
  provado" é diferente de "orçamento estourado" — o comportamento
  (desistir × tentar de novo depois) depende de qual foi.
- **Steering com memória** (não oscilar entre dois obstáculos),
  **líder de manada** como alvo móvel compartilhado, **fuga para
  destino seguro** (não só "para longe": para lugar conhecido e
  alcançável).
- **Percepção em funil**: barato primeiro (distância/direção),
  caro só para quem passou (linha de visão, cheiro, som).
- **LOD com histerese respeitando confinamento**: animal cercado/
  preso não some nem teleporta ao rebaixar de LOD.
- **Testes adversariais headless** (labirinto, penhasco, rio sem
  ponte, cerca com portão) e **overlay de debug** de caminho/
  região/portal para enxergar a decisão da IA.

## Referência da frente ambience: revisão GPT Tarefa 4

Resumo completo em `revisao-gpt-ambience-resumo.md` (arquivo enviado
pelo David, resumido 2026-12-13). Base de desenho da frente de
ambience/imersão (depois do ecossistema):

- **Campo ambiental único compartilhado**: temperatura, umidade,
  vento, precipitação e luz amostrados de um mesmo campo por
  posição/tempo — visual, áudio e gameplay leem a mesma verdade,
  sem cada sistema inventar seu clima.
- **Frentes determinísticas por seed/relógio**: sistema frontal é
  função de (seed, tempo), reproduzível e igual ao recarregar —
  nada de estado escondido que diverge do save.
- **Precipitação GPU ancorada no mundo com oclusão por heightmap**:
  chuva/neve em shader, presa às coordenadas do mundo (não à
  câmera), e não chove dentro de casa/caverna porque o heightmap
  oclui.
- **Superfícies molhadas/neve em células**: umidade e acúmulo por
  célula de superfície com derretimento/secagem graduais, não
  troca binária de textura.
- **Neblina de vale analítica**: densidade por altura/temperatura/
  umidade calculada no shader (inversão térmica no fundo do vale
  ao amanhecer), sem volume caro.
- **Vento no shader**: vegetação e partículas balançam pelo mesmo
  campo de vento, com rajada coerente no espaço.
- **Pool de partículas com teto** global e prioridade (spray de
  cachoeira, folhas, vaga-lumes competem pelo mesmo orçamento).
- **Áudio por buses com abrigo contínuo** (chuva abafa conforme
  cobertura do teto, não liga/desliga) e **emissores de
  rio/cachoeira derivados da hidrologia** (o grafo de rios da v8
  vira fonte sonora posicionada).
- **Ordem de implementação por retorno/custo**: primeiro o que
  mais imerge por milissegundo (luz/céu/neblina), depois
  precipitação, superfícies, partículas e áudio fino.

## Base entregue do ecossistema: simulador headless do dot

Entregue pelo dot do David (2026-12-13): crate Rust independente em
`dot-ecossistema/techcraft-ecossistema/`, relatório em
`dot-ecossistema/techcraft-ecossistema/RELATORIO.md`.
Verificado aqui: `cargo test --offline --release` **11/11 testes**.

Resultados dele: zero extinções globais em 100 seeds × 10 e × 100
anos simulados, conservação populacional exata, recuperação de
corte de 50% da população em 65–126 dias. Fragilidades honestas
registradas: seca mata predador (lobo extingue em 3/100 seeds,
raposa em 13/100), corte de 90% extingue predadores, sensibilidade
alta da raposa aos parâmetros.

Integração (quando a frente do ecossistema chegar, depois da
geografia): ligar atrás de **chave de desenvolvimento** (desligado
por padrão até provar no mundo real), mapeando **bioma →
capacidade de suporte/água** e **corredores reais por espécie**
(rio, costa, cordilheira como barreira/passagem) **antes** de
ligar fauna visível — população regional primeiro, indivíduo
depois, como manda a referência da Tarefa 2.

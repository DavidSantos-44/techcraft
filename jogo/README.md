# TechCraft

TechCraft: jogo voxel offline, singleplayer, feito em Rust do zero, otimizado para o PC
do David (Ryzen 5 5600H, GTX 1650 4 GB, Windows 11). Mecânicas o mais
idênticas possível às do Minecraft e dos mods que ele usa, com os sistemas
duplicados unificados. Código e assets próprios — nada copiado da Mojang
ou de mods.

**Estado atual: casca do jogo (tela inicial com panorama do terreno
gerado, mundos múltiplos com nome/seed/modo, pausa de verdade,
configurações persistidas, tela de morte/respawn, carregamento e erro
amigável de save) + base de construção/armazenamento + redstone básico +
performance/visual (meshing em threads, occlusion culling, presets,
sombra do sol e tela F3) + encantamento/preparo (mesa, bigorna,
obsidiana, balde/fluidos e natação) + dimensão infernal contida com
portal de obsidiana + fundação da tech unificada (energia única com
voltagem/amperagem, conduíte único de item/fluido/energia e máquinas
base) + armazenamento digital unificado com autocrafting recursivo +
fundação cinética própria (eixo/engrenagem/caixa, stress, roda
d'água/manivela/motor elétrico, máquinas mecânicas, correia e funil) +
vila determinística com aldeões, profissões, comércio com esmeralda e
golem de proteção + dimensão final contida (fortaleza subterrânea,
olho do vazio, ilha sobre o vazio, cristais e chefe dragão) +
**biomas por temperatura/umidade com clima dinâmico** (chuva,
tempestade com raio visual e neve) **e estruturas de bioma**
(templo do deserto com armadilha e navio naufragado) + **áudio
procedural próprio** (síntese por código, sem arquivo de som de
terceiros: quebrar/colocar/pisar por material, comer, dano, XP,
clique de UI, porta/baú, fornalha/máquina, chuva e trovão, ambiente
dia/noite, mobs, portal e chefe; música ambiente procedural
**desligada por padrão** até ser ouvida e aprovada).**
Mundo infinito em streaming (geração em threads, frustum culling), subsolo
com cavernas e minérios por profundidade, iluminação por bloco, texturas
procedurais próprias 16×16, ciclo dia/noite, água/vidro translúcidos,
inventário de 36 slots com hotbar, quebrar com tempo e ferramenta certa
(minério exige tier, como no clássico), drops no mundo, crafting 2x2/3x3,
vida/fome com regeneração, dano de queda, morte com respawn e modo
criativo por tecla (voo e paleta de blocos).

E agora: **fundição na fornalha** (combustível com tempo de queima —
carvão/carvão vegetal 80 s, tábuas/tronco 15 s, graveto 5 s; minério
bruto de ferro/cobre/ouro vira barra, areia vira vidro, pedra vira pedra
lisa, tronco vira carvão vegetal, porco cru assa; UI com chama e seta de
progresso; conteúdo e progresso persistem no save e a fornalha funde com
a tela fechada), **experiência** (orbes de minério de gema, fundição e
mobs voando até o jogador, nível e barra no HUD, curva clássica, morte
dropa até 100 de XP), **mobs simples** (porco diurno que passeia, pasta e
dropa carne; zumbi noturno que persegue, bate com cooldown e knockback e
queima sob céu aberto de dia; spawn/despawn por distância e luz, tetos de
8 passivos/12 hostis; modelos de caixas com textura procedural e perna
balançando) e **agricultura mínima** (enxada ara a terra, sementes —
caem de bloco de grama — plantam em terra arada e o trigo cresce por
random tick com luz até colher trigo + sementes para pão; folhas dropam
muda, que plantada vira árvore). Combate é clique esquerdo mirando no mob
(dano por arma: espada de ferro 6, machado bate mais, mão 1).

E agora: **baú** de 27 slots (UI própria com shift-clique entre baú e
inventário, conteúdo persiste no save e dropa ao quebrar; baús vizinhos
ficam separados — baú duplo fica para depois), **cama** (3 lã + 3
tábuas; lã vem da **ovelha**, novo mob passivo diurno que também dropa
carneiro; dormir só à noite e sem monstro perto pula para a manhã e
define o spawn — se a cama sumir, o respawn volta ao spawn do mundo),
**porta de madeira** (2 de altura, abre/fecha no clique, colisão conforme
o estado), **laje e escada** de madeira/pedra (laje embaixo/em cima pela
face clicada, funde em dupla; escada na direção do olhar; jogador sobe
os dois andando, sem pular) e **redstone básico**: pó colocável com
sinal 0–15 caindo 1 por bloco (o brilho do fio mostra a força), tocha de
redstone, alavanca e botão (desliga sozinho em 1 s) como fontes,
**lâmpada de redstone** e **pistão simples** (empurra 1 bloco, recolhe
sem puxar) como saídas. A atualização é localizada, com fila e
orçamento por tick — nada de recalcular o mundo inteiro. Ainda sem
repetidor/comparador/observador e sem a regra de energia forte/fraca em
bloco: a tocha é fonte constante (não inverte sinal ainda).

Performance/visual: **meshing em threads** (snapshot do chunk com borda
de 1 bloco, resultado idêntico ao síncrono, edição durante o trabalho
descarta o resultado obsoleto por número de sequência, upload para a GPU
com orçamento por frame), buffers **por seção de 16³** com frustum +
**occlusion culling conservador** (seção subterrânea selada não desenha;
sem dado de conectividade, desenha — nunca some com o visível),
**presets gráficos Leve/Bonito/Ultra** na tecla **P** (Bonito é o padrão
para a GTX 1650: raio 6, sombra do sol com shadow map 1280/64 e PCF 4 taps,
névoa e saturação do preset; Leve desliga a sombra e corta o raio;
Ultra sobe raio/sombra), **tela de debug F3** (FPS, tempo de frame,
chunks/seções/quads desenhados, fila de meshing, posição, bioma
real com temperatura/umidade, clima, estrutura mais perto, seed e preset, com fonte bitmap 5x11 própria) e
**benchmark headless** (`cargo run --release --bin bench`, ver abaixo).

Reforma visual (2026-12-12): **texturas 64×64 detalhadas** em estilo
pixel-art 16-bit (rampa de 5 tons com sombra fria/luz quente,
gradiente de volume, paleta RGB555 com dithering de Bayer), paleta
natural sem neon, detalhe fino por material e **variantes por posição**
(28 tiles naturais × 4 desenhos, escolhidos pela hash da célula);
**céu desenhado** (gradiente, sol/lua, estrelas, nuvens em camadas —
Leve desliga), sombra do sol forte e suave, água/lava animadas no
shader, **vento** balançando folhas/plantas; **mão/item em primeira
pessoa** com balanço e golpe, **rachadura** ao quebrar, **partículas**
com teto por preset (200/600/1200), **mobs com pernas/braços
animados** e idle, drops girando; **HUD refeito** com ícones
pixel-art por item com volume 3D (bloco = miniatura isométrica com
gradiente por face e sombra de contato; ferramenta/material com
extrusão e bevel), corações/coxinhas
com contorno e brilho, XP segmentado, mira, bolhas de ar e efeitos
com símbolo próprio.

E agora: **encantamento e preparo** — cana-de-açúcar na beira da água
(planta com água ao lado, cresce até 3) vira papel/açúcar; papel +
couro (dropa do porco até a vaca existir) vira livro; estante e **mesa
de encantamento** (livro + 2 diamantes + 4 obsidianas) com estantes no
anel a 2 blocos subindo o poder até 15, três opções com custo de
1/2/3 níveis + 1/2/3 lápis e aleatoriedade determinística pela seed do
jogador (gira a cada uso). Encantamentos com efeito de verdade:
Eficiência, Inquebrável, Fortuna, Toque Suave (Fortuna × Toque nunca
juntos), Afiação e Proteção — esta na **armadura de ferro** nova
(botão direito veste/troca; dano de mob/lava/fogo reduz e gasta a
peça). Ferramentas de **diamante** (obsidiana exige picareta de
diamante). **Bigorna** (3 blocos de ferro + 4 barras) repara com
material, combina dois itens iguais fundindo encantamentos, renomeia
digitando na tela (A–Z, 0–9, espaço), tem teto de 39 níveis e desgasta
com o uso. **Balde** de ferro pega/coloca fonte de água e lava;
fluidos espalham contidos, com orçamento por tick (água até o nível 7,
lava até 3 e mais lenta), secam sem fonte, água infinita com duas
fontes, e água × lava gera obsidiana/pedregulho/pedra no modelo
clássico. Dá para **nadar** (espaço sobe), lava queima e acende fogo
por 15 s, água apaga, submerso gasta ar e afoga, cair na água não
machuca.

E agora: **dimensão infernal e portal**. Monte uma moldura de
**obsidiana de no mínimo 4×5** (cantos opcionais, até 10×10), faça um
**isqueiro** (1 barra de ferro + 1 sílex — sílex cai de ~10% do
cascalho quebrado) e clique com o botão direito na moldura para
acender: o interior roxo translúcido emite luz e se mexe. Fique dentro
dele por ~4 s no survival (instantâneo no criativo) para viajar. Do
outro lado você sai num portal correspondente — achado se já existir
perto, construído novo (4×5 com plataforma) se não — e as coordenadas
seguem a **escala 8:1** clássica: 8 blocos no mundo principal = 1 na
infernal, então ela é o atalho de viagem longa. Quebrar a moldura
apaga o portal. A dimensão infernal tem teto e chão de **rocha
infernal**, mares/rios de **lava**, **quartzo** em veios (para o
comparador/redstone futuro e bloco decorativo), **pedra luminosa**
pendurada no teto (luz 15 sem redstone; quebra em pó luminoso, 4 pós
refazem o bloco), **areia de almas**, cascalho, **magma**, árvores e
fungos carmesim, névoa vermelha, luz ambiente fixa e **sem ciclo
dia/noite**; **água evapora** (balde de água não coloca) e cama não
funciona lá. O mob de lá é o **porco-zumbi**: neutro até apanhar — aí
persegue e bate forte — e dropa carne podre e, às vezes, pepita de
ouro. Morrer lá renasce no mundo principal (os drops ficam lá).
Agora também há uma **fortaleza infernal pequena** determinística
(plataforma e torres de tijolos infernais, dois geradores de blaze;
o **F3** na dimensão infernal mostra `FORTALEZA INFERNAL` com direção,
distância e X/Z/Y): o **blaze** voa/paira, mantém distância e atira
bola de fogo; morto, dropa a **vara de blaze** garantida nesta fase
contida. Quebrar o bloco gerador para aquela fonte.

E agora: **fundação da tech unificada** — um sistema só no lugar dos
vários dos mods. **Energia única com voltagem e amperagem**: baixa
32 V, média 128 V, alta 512 V; máquina de processo puxa 1 A no tier
dela por tick (20 ticks/s), gerador a carvão emite 1 A, bateria guarda
muito e empurra até 4 A. **Cabo por tier** (baixa/média/alta) com teto
de ampères (4/8/16 A) e **perda de voltagem por bloco** (1/2/4 V) —
energia entregue = (voltagem − perda) × ampères, o resto vira calor.
**Sobrecarga segura nesta etapa**: máquina de tier baixo em voltagem
alta **não explode** — o fusível queima, ela recusa energia e para até
você trocar o fusível (botão direito nela com **fio de cobre** na mão);
voltagem abaixo do tier simplesmente não alimenta, e cabo de tier
baixo em voltagem alta não conduz (sem dano). A rede é calculada de
forma localizada (BFS só pelos cabos/conduítes conectados, orçamento
de nós por tick com cursor rotativo) — nada de varrer o mundo todo.
**Máquinas base** orientadas a dados, com tela no mesmo layout da
fornalha (entrada/combustível/saída, barra de energia, seta de
progresso, título com tier/voltagem e aviso de fusível): **gerador a
carvão** (só queima se há espaço no buffer — combustível não é
desperdiçado desconectado), **bateria**, **triturador elétrico**
(minério bruto de ferro/cobre/ouro → **2 pós** em 5 s), **fornalha
elétrica** (pó → barra e as receitas da fornalha comum em 5 s, metade
dos 10 s, gastando energia) e **compressor** (barra → placa).
Variantes de **média voltagem** de todas as máquinas fazem a receita
em metade do tempo gastando na voltagem média. Quebrar máquina dropa
o conteúdo e o item do tier certo; pistão não empurra máquina.
**Conduíte único empilhável** (básico/avançado/elite) transporta
**item, fluido e energia no mesmo bloco**, substituindo os vários
tubos dos mods: canal de item puxa de baú/saída de fornalha/máquina e
empurra para baú/entrada/combustível do gerador ou conduíte vizinho
(4/16/64 itens por operação conforme o tier, sem duplicar nem perder
item); canal de fluido extrai fonte de água/lava do vizinho
(1000 mB), move entre conduítes (100/400/1000 mB por tick, buffer de
4000 mB) e coloca a fonte numa célula de ar (água não coloca na
dimensão infernal — fica no buffer, sem perder); canal de energia
atravessa como cabo do tier, com 1 V/bloco a mais de perda.
**Configuração por face**: botão direito no conduíte gira o modo da
face clicada — automático → extrair → inserir → desligado (extrair =
puxa do vizinho e aceita o empurrão do conduíte vizinho; inserir =
empurra para o vizinho; automático faz os dois; o canal de energia
ignora o modo das faces) — e **Control+botão direito** define o filtro
de item da face como o item da mão (mão vazia limpa o filtro).
Atenção: face em automático encostada em ar coloca fonte de fluido
no ar e puxa saída de máquina — configure as faces da linha.
**Materiais base**: pós de ferro/cobre/ouro, placas, fio de cobre e
**circuito básico** (placeholder de progressão, sem árvore GTCEu
completa ainda). Texturas procedurais próprias novas para máquinas,
cabo, conduíte e materiais.

### Primeira linha tech (gerador → cabo → triturador/fornalha elétrica)

1. Junte barras de ferro e cobre. Faça **placas manuais** (2 barras →
   1 placa, com perda — é o bootstrap) e **fio de cobre** (1 placa de
   cobre → 2 fios).
2. Faça o **gerador a carvão** (placas de ferro + fios + fornalha no
   meio), **cabos de baixa voltagem** (3 fios em linha → 3 cabos) e o
   **compressor** (placas de ferro + pedregulho + pistão) — nenhum
   dos três pede circuito.
3. Coloque gerador → cabo(s) → compressor, ponha carvão no gerador
   (botão direito abre a tela) e barras no compressor: placa sai
   1 barra → 1 placa, sem a perda manual.
4. Com placas baratas, faça o **circuito básico** (placa de ferro no
   meio, fios em cruz, redstone nos cantos) e então o **triturador**
   e a **fornalha elétrica**.
5. Linha completa: gerador → cabo → triturador (minério bruto →
   2 pós) e fornalha elétrica (pó → barra): cada minério vira
   **2 barras**. Bateria no meio guarda o excedente; conduíte único
   (placas de ferro + vidro + redstone → 4) leva item/fluido/energia
   junto quando a linha crescer. Não ligue máquina comum (baixa) num
   gerador de média voltagem: o fusível queima (troca com fio de
   cobre) — máquina média pede cabo/conduíte médio ou melhor.

### Primeira rede de armazenamento digital (controlador → drive → terminal)

Armazenamento digital unificado (um sistema só, no modelo clássico
AE2/Refined Storage): **o conduíte único também carrega os dados** —
não existe cabo de dados separado, e cabo de energia puro **não**
liga a rede digital. Dispositivos encostados um no outro também se
ligam.

1. Depois do circuito básico, faça o **controlador de armazenamento**
   (placas de ferro + circuitos + fios + redstone), o **drive de
   células** (placas + vidro + circuitos + baú), uma **célula 1k**
   (redstone + vidro + fios + circuito; 4k = 1k + circuito + placa de
   ouro, 16k = 4k + circuito + diamante) e o **terminal** (vidro +
   circuitos + placas + fio).
2. Monte: gerador/bateria → conduíte (ou cabo até o controlador) →
   **controlador** → conduíte → **drive** → **terminal** (encostados
   ou ligados por conduíte). Botão direito no drive com a célula na
   mão encaixa a célula (drive guarda até 8; Control+botão direito tira
   célula **vazia** — célula com conteúdo não sai, esvazie pelo
   terminal antes).
3. Botão direito no terminal abre a lista: **digite para buscar**
   (Esc fecha; buscar "ferro" acha a barra de ferro e o bloco de
   ferro), clique numa linha retira uma pilha, botão direito
   retira 1, **shift-clique no inventário deposita**, clique com item
   no cursor sobre a lista deposita. Lista maior que 10 linhas
   **rola com a roda do mouse** (3 linhas por clique da roda) ou com
   **setas/PageUp/PageDown/Home/End**, com barra de rolagem e a faixa
   visível no canto; digitar na busca volta para o topo. O topo mostra
   se a rede está ligada, dispositivos usados, itens/capacidade,
   tipos e custo.
4. Células têm limite de **quantidade e de tipos**: 1k = 1024 itens /
   16 tipos, 4k = 4096/32, 16k = 16384/63. Ferramenta/armadura e item
   encantado/renomeado **não entram** na rede nesta etapa (a recusa é
   avisada, o item volta inteiro).
5. **Interface de armazenamento** encostada num baú/fornalha/máquina e
   ligada à rede pelo conduíte: botão direito gira
   importar → exportar → desligado; **Control+botão direito** define o
   filtro como o item da mão (mão vazia limpa). Importar puxa da
   saída/baú para a rede (8 itens por operação); exportar empurra da
   rede para o baú/entrada da máquina e **exige filtro** (sem filtro
   não despeja nada). Coloque a interface encostada só no alvo
   desejado: ela atende os vizinhos em ordem de face.
6. **CPU de crafting**: botão direito abre a grade 3x3; monte uma
   receita de verdade, clique em **GRAVAR PADRÃO** (gravar não consome
   a grade), depois clique no padrão para pedir 1 lote
   (shift-clique pede 8) — ou shift-clique na linha do terminal.
   A CPU calcula o que falta e produz em 1 s por lote, esperando sem
   consumir pela metade. O autocrafting é **recursivo**: ingrediente
   que também tem padrão (em qualquer CPU ativa da rede) é craftado
   antes, em etapas — ex.: pedir bancada com só tronco na rede faz as
   tábuas e depois a bancada; sobra de lote intermediário fica na rede
   e o faltante mostrado é o item cru que falta para o plano inteiro
   (ex.: baú com 1 tronco faltando 1 tronco, não 4 tábuas). Um
   trabalho por CPU; profundidade máxima de 8 níveis e padrão em
   ciclo são recusados com mensagem, sem consumir nada. PARAR cancela
   devolvendo reservado e saída pronta.
7. Energia/limite: o controlador drena por tick conforme os
   dispositivos (base + por dispositivo + extra com autocrafting
   ativo); sem energia, fusível queimado ou **dois controladores na
   mesma rede**, tudo pausa **sem perder item**. Limite simples no
   lugar de canais: **32 dispositivos ativos por controlador**
   (drive/terminal/interface/CPU contam 1; conduíte não conta) — os
   mais longe ficam offline e o terminal/F3 mostra `X/32`.
   Controlador de média voltagem = comum + circuito + placa de ouro.

### Primeira linha cinética (manivela/roda d'água → eixo → máquina)

Sistema próprio no modelo clássico de rotação/stress — sem código nem
asset de mod. **Eixo** transmite rotação ao longo do eixo dele (a
colocação pega o eixo da face clicada); **engrenagem** engrena com a
vizinha no plano dela invertendo o sentido (pequena→grande cai para
metade da velocidade, grande→pequena dobra); **caixa de transmissão**
vira a esquina invertendo. Cada fonte impõe velocidade (RPM, com
sinal = sentido) e capacidade de **stress**; cada máquina consome
stress. Se o consumo passar da capacidade, a rede inteira **para sem
quebrar nada** (sobrecarga); fontes/engrenagens incompatíveis
**travam** a rede do mesmo jeito seguro. Botão direito em qualquer
peça mostra RPM, stress usado/capacidade e o estado no console;
**Control+botão direito** coloca bloco encostado. A propagação é
localizada, com orçamento de nós por tick — nada de varrer o mundo.

Fontes: **manivela** (botão direito gira por 5 s: 32 RPM, stress 96 —
o jeito de testar sem água nem energia), **roda d'água** (água
parada encostada = 8 RPM/stress 64; água correndo = 16/128; água
caindo = 16/192 — nesta fundação o sentido não vem da direção do
fluxo) e **motor elétrico** (64 RPM, stress 512, drena 32 de energia
por tick — 1 A de baixa voltagem — de gerador/bateria **encostado**
nele; ainda não recebe por cabo/conduíte, e sem energia a rede para).

Máquinas (botão direito com o item da receita na mão coloca na
entrada; mão vazia retira a saída; conduíte também insere/retira):
**moedor cinético** (minério bruto → **1 pó** em 10 s a 32 RPM — mais
devagar e com metade do rendimento do triturador elétrico, de
propósito; pedregulho → cascalho, trigo → açúcar), **prensa
mecânica** (barra → placa em 10 s), **misturador** (cascalho → areia,
cana → 2 açúcares) e **serraria** (tronco → 6 tábuas, tábua → 2
lajes). A velocidade da rede muda o tempo (64 RPM = metade do tempo);
stress insuficiente para a máquina sem perder progresso nem item.

**Correia transportadora reta** (anda para onde você olha ao colocar;
sem curva/subida nesta fundação): encoste um eixo/fonte/máquina
girando nela ou numa correia vizinha para ligar a linha (4 de stress
por correia; a 32 RPM o item anda 1 bloco/s). Botão direito com item
na mão põe a pilha na correia; no fim ela entrega para baú, entrada
de máquina cinética ou fornalha — fim bloqueado segura o item, sem
perder nem duplicar. **Funil** vertical: puxa 1 item do baú/saída/
fim de correia de cima e empurra para correia/baú/máquina/fornalha
debaixo, com espera de 8 ticks entre movimentos.

Monte a primeira linha no criativo (tecla **V** até as páginas
cinéticas da paleta): **manivela → eixo → moedor**, botão direito no
moedor com ferro bruto na mão, botão direito na manivela e veja o
eixo/moedor girando; em ~10 s sai 1 pó (mão vazia no moedor retira).
Depois troque a manivela por **roda d'água com água correndo
encostada** e acrescente **funil + baú em cima da correia → baú no
fim** para ver item andando sozinho. Receitas no survival: eixo =
graveto/tábua/graveto em coluna (saem 2); engrenagem = tábuas em cruz
com graveto no meio; engrenagem grande = engrenagem + 4 tábuas (sem
forma); caixa = engrenagens em cruz com eixo no meio e tábuas nos
cantos; roda d'água = anel de tábuas com eixo no meio; manivela =
eixo + graveto (sem forma); motor elétrico = placas de ferro/fios
com circuito e eixo; moedor = anel de pedregulho com eixo no meio;
prensa = barras/eixo/placas; misturador = tábuas com eixo e balde;
serraria = barras em cima, eixo no meio, tábuas embaixo; correia =
3 lãs em cima de eixo/espaço/eixo (saem 3); funil = barras em volta
de um baú, na forma clássica.

### Vila, aldeões e comércio (esmeralda)

O mundo gera **vilas determinísticas** em terreno plano o bastante perto
da água (região de 160×160, chance + filtro de terreno: na seed padrão
são 26 vilas em 144 regiões — rara, sem poluir; a chance foi
recalibrada quando os biomas mudaram o terreno). Na seed padrão, a
vila mais perto do spawn fica no centro **(53, 75)**, a ~81 blocos; aperte **F3** que a tela de debug mostra
`VILA X Z DIST` da mais próxima (ou `VILA NENHUMA NO RAIO`). Cada vila
tem praça com **poço**, **4 postes de luz** (lâmpada de redstone
acesa), **caminhos de terra** em cruz, **plantação** de trigo com canal
de água e **4 casas** (porta, cama, baú de saque modesto, tocha e a
estação de trabalho do morador). A vila é carimbada em coordenadas de
mundo na geração de cada chunk novo, então casa/caminho cruzando borda
de chunk não tem costura; chunk que você já editou nunca é regenerado
por cima (limite honesto: se a vila cobre vários chunks e você editou
só alguns antes de os vizinhos gerarem, a parte vizinha ainda nasce ao
lado da sua construção). Árvore não nasce dentro da vila.

Cada casa tem um **aldeão** (fazendeiro, ferreiro, bibliotecário e
clérigo — um de cada por vila) e a praça tem um **golem** de ferro que
persegue e bate em hostil perto. De dia o aldeão passeia pela vila e
visita a estação de trabalho; à noite volta para a cama e dorme; se
zumbi chega perto (ou você bate nele), ele **foge** — e o zumbi prefere
mirar o aldeão mais perto. Aldeão/golem não dão despawn: longe de você
eles congelam e persistem no save. Sem reprodução, reputação nem raid
nesta etapa, e a rotina é navegação direta sem pathfinding pesado
(pode enroscar em canto — ele abre a porta da frente, mas não planeja
rota).

**Comércio:** botão direito mirando num aldeão abre a tela de trocas
(**Control+botão direito** força colocar bloco). São 10 ofertas por
profissão (2 por nível, níveis 1–5: novato→mestre; comerciar dá XP ao
aldeão e destrava as próximas). **Esmeralda** é a moeda: venda colheita
e minério (20 trigo, 15 carvão, 4 ferro, 26 carne podre... = 1
esmeralda) e compre comida, ferramenta, livro, estante, bigorna,
diamante, maçã dourada etc. Clicar numa linha executa a troca se você
tiver os itens e espaço — a troca é atômica: sem item ou sem espaço,
nada muda (nem duplica). O **preço sobe com o uso** (+1 a cada 3 trocas
da mesma oferta) e a oferta esgota depois de alguns usos; ela
**descansa** (volta ao preço base) depois de ~4 min, mas só com o
aldeão de dia perto da estação de trabalho dele. Estações craftáveis:
composteira (lajes de madeira), rebolo (gravetos/pedra lisa/tábuas),
atril (lajes + estante), suporte de poções (barra de ferro +
pedregulho — receita própria) e caminho de
terra; aldeão sem profissão perto de estação livre assume a profissão
dela. Maçã dourada = 8 pepitas de ouro em volta da maçã. A página de vila da
paleta do criativo (tecla **V**) tem as estações e o caminho.

### Dimensão final e chefe dragão do vazio

A progressão clássica, contida e com nomes/texturas próprios:

1. **Pérola do vazio**: o **enderman** (alto, neutro) aparece raro à
   noite no mundo principal e na ilha final. Olhar nos olhos dele
   agride; apanhando ou de longe ele **teleporta** para perto de você.
   Morto, dropa 1 pérola garantida nesta fase. Botão direito joga a
   pérola: ao bater, você teleporta para lá (2 de dano no survival).
2. **Pó de blaze**: 1 vara de blaze (fortaleza infernal, acima) vira
   **2 pós** sem forma. **Olho do vazio** = pérola + pó, sem forma.
3. **Achar a fortaleza**: há 3 fortalezas subterrâneas determinísticas
   por seed, em anéis a ~720/840/960 blocos da origem, sala do portal
   no piso **Y=26** (moldura em Y=28). Botão direito com o olho no
   mundo principal joga o olho: ele voa na direção da fortaleza mais
   perto e cai como item de volta (não quebra nesta fase); perto dela,
   sobe quase reto. O **F3** também mostra `FORTALEZA` com direção
   cardinal, distância e X/Z/Y — quando disser `AQUI - CAVE PARA
   BAIXO`, cave. A fortaleza tem sala do portal de tijolos de pedra,
   corredores, salas laterais com estantes/baú/pedra luminosa e lava
   sob o portal.
4. **Ativar**: a moldura é um anel 5×5 sem cantos = **12 molduras**,
   com 1–4 olhos já encaixados por seed. Botão direito com olho numa
   moldura vazia encaixa (consome no survival); com 12, o interior
   3×3 vira portal. Fique dentro dele para viajar.
5. **Ilha final**: você chega numa plataforma de obsidiana/pedra do
   vazio ligada por ponte à ilha central de **pedra do vazio**, céu
   quase preto com **estrelas**, névoa própria, luz fria fixa e **sem
   dia/noite** (relógio congela fora do principal; cama recusa).
   Abaixo é **vazio**: cair dá dano contínuo e mata no survival
   (drops ficam lá; renasce no principal), no criativo volta para a
   plataforma de chegada. Há 8 ilhas externas simples com **coro**
   (caule + flor; a flor dropa **fruta do coro** — comer teleporta
   para um lugar válido perto, se houver) e endermen na ilha.
6. **Chefe**: o **dragão do vazio** (200 de vida, barra no topo da
   tela) voa em círculos ao redor da ilha, mergulha no jogador, bate
   por contato com empurrão e atira bola de fogo de longe. **10
   pilares de obsidiana** têm **cristais** que curam o chefe (1 HP/s
   cada, com feixe de pontinhos até ele): quebre os cristais primeiro
   — cristal quebrado **explode** e machuca quem estiver perto,
   inclusive o dragão. Golpe corpo a corpo mirando no corpo dele
   também acerta. Morto, ele solta **chuva de XP** (12.000), constrói
   o **portal de saída** no centro da ilha com um **ovo decorativo**
   no pilar central e **não renasce** nesta fase. Entrar no portal de
   saída volta para o spawn do mundo principal.

Limites contidos: sem pathfinding do dragão (voo por direção alvo,
sem atravessar pilar de propósito nem pousar), sem animação complexa
(modelo de caixas procedural, asa bate por deslocamento), cristal
colocado na mão pela paleta é decorativo e não cura (só os 10 da
ilha contam), moldura do portal final é inquebrável no survival,
fortaleza/fortaleza infernal/ilha só carimbam em chunk novo — área já
editada de save antigo não ganha estrutura por cima. A página 7 da
paleta do criativo (**V**) tem os blocos desta progressão para teste.

O save (v13) guarda as **três dimensões** (chunks editados e extras de
cada uma — incluindo máquinas/conduítes/energia da tech e a rede
digital inteira (drives/células, interfaces, padrões e trabalho da
CPU), o estado cinético (máquinas, correia, funil, manivela) e a
população da vila (aldeões com profissão/nível/XP/usos de troca, golem,
quais casas já materializaram e quais baús já receberam saque — sair e
voltar não duplica aldeão nem reenche baú) e a progressão final
(chefe derrotado/saída construída, quais cristais restam e o chefe
vivo com vida/posição/fase; projétil em voo não persiste) —,
seed base
com a seed de cada dimensão derivada dela) + jogador inteiro (com XP,
armadura, seed de encantamento); o estado de
redstone/porta/cama/bigorna desgastada persiste na própria variante
do bloco. Saves antigos (v1–v12) continuam carregando — a dimensão
infernal/final, a tech, a rede digital, a cinética e a vila nascem novas/vazias onde não
existiam, e trabalho de autocrafting antigo vira plano de uma etapa.
A v9 também corrigiu uma colisão antiga de IDs de item (108 era barra
de ferro **e** estante): os itens de estante/mesa/bigorna/obsidiana/
cana/bloco de ferro ganharam números novos (400–405) e os materiais
ficaram. Save antigo com esses números carrega como o material, com a
quantidade preservada; bloco já colocado não muda e padrão de
autocrafting antigo é resgatado casando com a receita (detalhes em
`src/save.rs`). Mods específicos inteiros ainda não foram recriados: tech, digital
e cinética são fundações que não mudam com a filtragem da modlist
(pendente do David) — sem contraption/estrutura móvel, trem, braço
mecânico, montagem sequencial nem motor a vapor nesta etapa.

### Biomas, clima e estruturas

O mundo principal agora tem **biomas determinísticos por
temperatura/umidade** (campos de ruído de centenas de blocos derivados
da seed): **planície, floresta, deserto** (areia/arenito, **cacto** que
espeta e **arbusto seco**), **taiga nevada** (pinheiro em cone, camada
de neve no chão e gelo fechando parte da água), **selva** (árvore alta
de tronco/folhas próprios), **savana** (acácia de copa chata),
**praia**, **oceano** e **oceano profundo** (a continentalidade desce o
fundo de verdade longe da costa). A cor da grama, das folhas e da água
muda **aos poucos** com a temperatura/umidade (degradê, sem degrau na
borda do chunk) e a névoa puxa para a cor do bioma. Grama alta e flor
nascem na planície/floresta/selva; troncos de pinheiro viram **tábuas
de pinheiro**, selva/acácia viram tábuas comuns; arenito é 2×2 de
areia e bloco de neve é 2×2 de bolas de neve. O **F3** mostra o bioma
real com temperatura/umidade.

**Clima dinâmico** só no mundo principal: céu limpo, **chuva** e
**tempestade** ocasional alternam com durações sorteadas (a primeira
chuva vem em poucos minutos). O céu escurece aos poucos, a névoa fecha,
a sombra do sol some na chuva e o raio é um **clarão + coluna de luz**
visual, com **trovão e chuva sonoros procedurais** (ver áudio acima). Em bioma frio **neva** em vez de chover
e o **deserto continua seco** mesmo na tempestade. Chuva **apaga o
fogo** no jogador exposto, **enche caldeirão** exposto (7 ferros em U;
balde tira e põe água nele; um nível só por enquanto), hostil **não
queima de dia sob chuva** e na tempestade hostis podem nascer de dia.
Dormir limpa o tempo. Partículas têm teto por preset (140/260/420)
para não pesar na GTX 1650.

Duas **estruturas determinísticas** novas (região de 320 blocos, só
carimbam em chunk novo — chunk editado nunca é sobrescrito; o F3 mostra
a mais perto): **templo do deserto** (pirâmide escalonada de arenito
13×13 com câmara, 2 baús de saque modesto e **armadilha contida**:
placa de pressão no centro sobre TNT enterrada — pisar detona com
explosão de raio pequeno que preserva baú/bedrock; isqueiro direto na
TNT também detona; TNT crafta com pólvora — drop raro do zumbi por
enquanto, sem creeper — e areia) e **navio naufragado** (casco de
pinheiro parcialmente submerso no fundo do oceano, proa quebrada,
mastro, cabine, musgo e 2 baús). Saque entra **uma vez só**: esvaziar,
sair/voltar, recarregar ou quebrar o baú antes de abrir não reenche.

O save subiu para a **v13**: guarda o clima (tipo, tempo restante e
RNG — salvar no meio da chuva e voltar chovendo) e os baús de
estrutura já entregues por dimensão. Saves v1–v12 carregam com clima
limpo e nenhum baú entregue. **Atenção:** o terreno ganhou
continentalidade, então chunk **não editado** de save antigo regenera
com os biomas novos (pode mudar a paisagem ao redor da sua base);
chunk editado é preservado exatamente como estava.

O jogo abre na **tela inicial** do **TechCraft**, com o terreno gerado orbitando ao
fundo: **Jogar** lista seus mundos, **Novo mundo** cria com nome, seed
digitável (número ou texto; vazia = aleatória) e modo survival/criativo,
**Configurações** ajusta gráficos/raio/volume/música/sensibilidade/FOV/
inverter Y/dificuldade/tela cheia e **Sair** fecha. Cada mundo mora em
`mundos/<nome>/` (`mundo.dvxl` + `meta.cfg`); o save antigo solto
`mundo.dvxl` é **copiado** para `mundos/mundo-antigo/` na primeira
abertura, sem apagar o original. Sem nenhum mundo, "Jogar" fica
desabilitado e nada trava. Mundo novo em survival abre de mãos vazias:
soque um tronco, faça tábuas, gravetos, bancada e a primeira picareta.
Depois: pedra, carvão, fornalha e a primeira barra de ferro — cuidado
com zumbi à noite. Se quiser só voar e construir, crie em criativo ou
aperte **G** para alternar o modo.

A interface usa **fonte bitmap 5x11 própria** (desenhada por código,
sem asset de terceiros) com maiúsculas, minúsculas, dígitos,
pontuação e os acentos do português (á à â ã é ê í ó ô õ ú ç), com
sombra sutil para ler sobre o panorama. Os menus têm painel largo e
layout calculado a partir do texto real: título e ajuda em linhas
separadas, cada linha de configuração com rótulo à esquerda e valor
à direita, e texto que **encolhe para caber** em vez de sobrepor o
vizinho — vale para título, mundos, criar mundo, configurações,
pausa, morte e para os HUDs de terminal/CPU/comércio/encantamento/
alquimia/bigorna/máquina. Testes de layout em `tests/interface.rs`
conferem as caixas de texto em vários tamanhos de janela, e
`cargo run --release --bin preview_ui -- <pasta>` gera prévias das
telas em PPM sem precisar de GPU.

**Esc** pausa de verdade (mundo, mobs e clima param): continuar,
configurações ou salvar e voltar ao título. Morrer abre a tela de morte
(renascer no spawn/cama ou salvar e sair; itens e XP ficam onde você
caiu). Abrir/criar mundo e trocar de dimensão mostram tela de
carregamento simples. Save corrompido vira mensagem amigável e o
arquivo **não** é apagado nem sobrescrito. As configurações persistem em
`configuracoes.cfg` (o `audio.cfg` antigo é importado na primeira vez e
mantido em sincronia). **Dificuldade**: pacífico = nenhum hostil nasce
nem machuca (hostis vivos somem ao ligar); fácil = dano hostil ×0,5 e
teto de hostis 6; normal = ×1 e teto 12; difícil = ×1,5 e teto 18.
Queda, lava, fogo e fome não mudam com a dificuldade.


### Alquimia e efeitos (suporte de poções)

O **suporte de poções** crafta com **vara de blaze sobre 3
pedregulhos**. Botão direito nele abre a tela: ingrediente em cima,
**pó de blaze** como combustível ao lado (1 pó = **20 preparos**) e até
**3 garrafas** embaixo; cada passo leva **20 segundos** e prepara com a
tela fechada. Shift-clique manda ingrediente/combustível/garrafa para o
slot certo; garrafa é sempre **1 por slot**. Quebrar o suporte dropa o
conteúdo (a carga restante se perde).

**Garrafa de vidro**: 3 vidros em V = 3 garrafas. Botão direito com a
garrafa vazia mirando **água** enche sem consumir a fonte; mirando
**caldeirão com água**, enche e o caldeirão esvazia (sem níveis
parciais nesta fase). **Beber** é segurar o botão direito por **1,6 s**
(barra roxa no HUD; soltar/trocar de slot cancela sem consumir) e a
garrafa vazia volta para a mão. **Arremessável** joga com botão direito
e quebra em área de **4 blocos**, com força caindo pela distância —
atinge você e os mobs, inclusive curando/machucando mob.

O caminho clássico: **garrafa com água + verruga infernal = poção
estranha**; na estranha vai o ingrediente do efeito:

| Ingrediente | Poção | Duração base |
|---|---|---|
| Açúcar | Velocidade (+20%/nível) | 3:00 |
| Pó de blaze | Força (+3 de dano/nível) | 3:00 |
| Pé de coelho | Salto (pula mais alto, queda amortece) | 3:00 |
| Creme de magma | Resistência ao fogo | 3:00 |
| Cenoura dourada | Visão noturna | 3:00 |
| Baiacu | Respiração aquática | 3:00 |
| Lágrima de ghast | Regeneração | 0:45 |
| Melancia reluzente | Cura instantânea (4; II = 8) | instantânea |
| Olho de aranha | Veneno (não mata jogador: para em 1) | 0:45 |
| Olho fermentado (na água/estranha) | Fraqueza (−4 de dano) | 1:30 |

**Modificadores**: **pó de redstone** alonga (3:00 → 8:00; 0:45 →
1:30; 1:30 → 4:00), **pó de pedra luminosa** sobe o nível II com
duração menor, **pólvora** torna arremessável (dura 75%). **Corrupção**
com olho fermentado: velocidade vira **lentidão** (II vira IV de 0:20),
cura/veneno viram **dano instantâneo** (6; II = 12). Efeitos ativos
aparecem no canto superior direito com nome, nível e tempo restante
(piscando nos últimos 10 s) e **persistem no save** com o tempo que
faltava. Maçã dourada também dá regeneração II por 5 s.

**Onde achar os ingredientes**: **verruga infernal** nasce madura na
areia de almas da dimensão infernal e cultiva plantando na areia de
almas (madura rende 2–4); **cenoura** e **melancia** estão na roça da
vila (fazendeiro vende cenoura/fatia; clérigo vende garrafa e baiacu),
cenoura planta na terra arada como item e melancia vem da **semente**
(fatia vira semente; caule maduro gera o bloco ao lado; 9 fatias =
bloco); **aranha** nova nasce no escuro e dropa olho (e fio);
**coelho** passivo pula pela planície de dia e dropa carne (assa na
fornalha) e raramente **pé de coelho** (10%); **ghast** voador novo da
dimensão infernal atira bola de fogo e dropa a lágrima; **baiacu** vem
de baú de navio naufragado ou do clérigo nível 5 (sem pesca ainda).
Substituições contidas e documentadas: olho fermentado usa **fungo
infernal** no lugar do cogumelo marrom e creme de magma usa **bloco de
magma + pó de blaze** no lugar da bola de slime (ainda não há cogumelo
nem slime). Aranha ainda não escala parede.

O save subiu para a **v14**: guarda efeitos ativos do jogador (com
tempo restante e resto do pulso de regeneração/veneno) e o conteúdo de
cada suporte por dimensão. Saves v1–v13 carregam sem efeitos e sem
suportes.


### Chefe wither, farol e élitros

**Esqueleto wither**: mob alto e escuro com espada de pedra que nasce
na **plataforma da fortaleza infernal** (perto dos geradores de blaze;
teto próprio de 3, além do teto de hostis da dificuldade). Bate 5 e
aplica **murcha** por 10 s — diferente do veneno, a murcha **pode
matar** (1 de dano a cada 2 s no nível I). Dropa **osso** (0–2),
**carvão** (0–1) e, raro (**2,5%**), o **crânio wither**. Dá 5 de XP.

**Invocar o chefe**: monte um **T de areia de almas** (fileira de 3
com 1 embaixo do meio = 4 blocos) e coloque **3 crânios** em cima da
fileira — o último crânio colocado dispara a invocação, nos dois
eixos. Um chefe por dimensão: com um vivo, o T fica intacto e o jogo
avisa. O chefe nasce **carregando por 3,5 s invencível** (pulsando) e
explode ao terminar. Ele tem **300 de vida**, barra de vida no topo,
voa atrás do alvo mais próximo entre **você, aldeão e golem** (sem
pathfinding), bate no contato (8 + murcha + empurrão) e atira
**crânios explosivos** (8 de dano + murcha; quebram bloco em raio
contido). **Abaixo de meia vida ele ignora dano de projétil** — ainda
não há arco, mas a regra já vale para poção arremessável de dano e
fica pronta para o arco. Morre dropando a **estrela do vazio** e
**50 de XP**. Destruição por dificuldade: **pacífico** não quebra
bloco nem ataca (o chefe paira); fácil explosão inicial raio 2 e
crânio 1; normal 3/1; difícil 3/2. Dano do chefe/crânio também escala
com a dificuldade como o dos outros hostis.

**Farol**: receita clássica — **vidro em volta, estrela do vazio no
meio, 3 obsidianas embaixo**. Coloque sobre uma **pirâmide de blocos
minerais** (ferro, ouro, diamante ou esmeralda, misturados valem):
camada **3×3** embaixo = nível 1, **5×5** = 2, **7×7** = 3, **9×9**
= 4 (cada camada um bloco mais fundo). Precisa de **céu livre acima**
(bloco opaco em cima apaga). Ativo, emite luz 15 e um **feixe vertical**
até o teto do mundo, visível de longe dentro dos chunks carregados.
Blocos minerais novos: **9 ouros/diamantes/esmeraldas = bloco** (e
desfaz em 9), igual ao de ferro. **Escolher o efeito**: segure um item
de pagamento (**barra de ferro/ouro, diamante ou esmeralda**) e clique
no farol com botão direito — consome 1 e gira para a próxima escolha
liberada; sem pagamento, o clique mostra nível/alcance/efeito atual.
Control+botão direito coloca bloco encostado. Efeitos por nível:
**velocidade/pressa** no 1 (alcance 20), **resistência** no 2 (30),
**força** no 3 (40), **regeneração** no 4 (50). No nível 4, as escolhas
incluem **efeito II** e as variantes **efeito I + regeneração I**
secundária. O efeito é reaplicado a cada segundo em quem estiver no
alcance (cubo de alcance ao redor do farol): velocidade +20%/nível,
pressa quebra 20%/nível mais rápido, resistência corta 20%/nível do
dano, força e regeneração como nas poções. Quebrar o farol dropa o
item e apaga a escolha; a escolha **persiste no save**.

**Élitros**: ainda não há navio/cidade da dimensão final, então eles
ficam no **baú no centro de cada ilha externa** (pedestal de pedra do
vazio com baú em cima; 1 par por ilha, saque uma vez só, junto com 8
foguetes de papel, 4 frutas do coro e 2 diamantes). Vista com botão
direito na mão (slot do peito, troca com o peitoral; não dão armadura).
No ar, **aperte Espaço de novo para abrir as asas** e planar na direção
do olhar: mergulhar acelera, olhar para cima desacelera e afunda
devagar. **Foguete de papel** (papel + pólvora = 3) no botão direito
planando dá **empurrão de 1,2 s** na direção do olhar — é assim que se
ganha altura; fora do planar ele avisa e não consome. Durabilidade
**432**, gasta **1 por segundo planando**; com durabilidade 1 eles
param de planar (não somem). Pouso planando é seguro; só mergulho
rápido demais machuca pelo impacto. Sem modelo de asas em primeira
pessoa nesta fase (o aviso no terminal confirma abertura/empurrão).

O save subiu para a **v15**: guarda o chefe wither vivo (vida, posição,
velocidade, tempo de carga) e cada farol (posição, efeito escolhido,
regeneração secundária) por dimensão, ativa e inativas. Saves v1–v14
carregam sem chefe e sem efeito de farol escolhido (o bloco do farol
continua lá, só pagar de novo). Élitros/foguete persistem como itens
normais; planando não persiste (carregar começa de asas fechadas).

## Como rodar no Windows

**Jeito fácil (Windows):** dê dois cliques em `jogar.bat` nesta pasta.
Ele confere se o `cargo` existe, compila e abre o jogo; se der erro, a
janela fica aberta com a mensagem para copiar. `compilar.bat` só
compila (o executável sai em `target\release\jogo-voxel-david.exe`).
O passo a passo do primeiro teste está em `TESTE-WINDOWS.md`.

1. Instale o Rust: baixe o `rustup-init.exe` em <https://rustup.rs> e rode
   (opções padrão). Ele instala o `cargo`.
2. Abra o PowerShell na pasta `jogo` e rode:

   ```powershell
   cargo run --release --features render,audio
   ```

   Na primeira vez ele baixa e compila as dependências de janela/GPU
   (winit + wgpu + cpal de áudio); pode demorar alguns minutos. Nas próximas, abre direto.
3. Na tela inicial, clique em **Novo mundo** (ou **Jogar** se já tiver um), crie/abra o mundo e clique na janela para capturar o mouse. `Esc` pausa.

> Sem a feature `render`, `cargo run` só testa o núcleo no terminal e
> `cargo test` roda os testes automatizados (não precisa de GPU).

**Se o jogo fechar sozinho:** ele grava `jogo.log` na mesma pasta do
executável desde o primeiro instante (etapas de inicialização,
GPU/backend escolhido — tenta DX12, depois Vulkan, depois OpenGL/GL —,
erros e panic com backtrace). Erro de inicialização mostra mensagem no
terminal e espera Enter em vez de sumir. **Envie o `jogo.log`** para
diagnosticarmos. Correção de 2026-12-12: a janela branca que fechava
em ~2 s era o sampler do atlas com anisotropia 4 + filtro Nearest
(inválido no wgpu: anisotropia > 1 exige todos os filtros Linear);
agora o atlas usa Nearest com anisotropia 1 em todos os presets
(textura pixelada nítida), com teste automático da configuração.
Áudio nunca derruba o jogo: falha de dispositivo/stream vira log e
segue sem som.

### Texturas do seu Minecraft (pacote externo local, opcional)

O jogo **não traz nenhuma textura de terceiros embutida** — as
padrão são as procedurais próprias. Mas ele sabe ler, em tempo de
execução, um pacote que **você** colocar ao lado do executável, e
usar aquelas texturas nos blocos, nos ícones do inventário/hotbar
e no HUD (corações, fome, ar, barra de XP). O jeito mais direto é
o **`textures.zip`** (a pasta de texturas zipada, com
`textures/block/…`, `textures/item/…` etc. na raiz):

1. Coloque o `textures.zip` na mesma pasta do executável novo
   (`jogo-voxel-david-v-texturas.exe`), sem renomear nem extrair.
2. Abra o jogo. No `jogo.log` aparece uma linha
   `texturas externas: ...textures.zip carregado: 207/207 tiles,
   201/202 icones de item, HUD [...]` confirmando.

Também funciona, nesta ordem de prioridade: cópia do `.jar` da sua
versão renomeada para `texturas-minecraft.jar`,
`texturas-minecraft.zip` (resource pack), pasta
`texturas-minecraft/`, pasta `assets/`, `textures.zip` e pasta
`textures/`. Dentro do zip/pasta, os layouts
`assets/minecraft/textures/…`, `minecraft/textures/…` e
`textures/…` são aceitos, na raiz ou com uma pasta extra por cima.
A variável de ambiente `TEXTURAS_MINECRAFT` pode apontar outro
caminho, ou `nenhum`/`off` para desligar sem apagar o arquivo.

O que muda: blocos principais (grama, terra, pedra, areia,
troncos, tábuas, folhas, vidro, minérios, cacto, plantas, água/
lava no primeiro quadro da animação…), ícones de ferramentas/
comidas/materiais/poções e os sprites do HUD. O que não tem
equivalente (máquinas tech/cinética/armazenamento, baú, ícone da
cama, pele dos mobs) continua com o desenho procedural — misturar
é o esperado. Textura cinza que o vanilla tinge (topo da grama,
folhas, água) recebe o tingimento equivalente aqui. Sem o
arquivo, o jogo abre exatamente como antes. **Não redistribua o
`textures.zip`/`.jar` junto com o jogo**: ele é da sua instalação,
para uso seu.

### Sons do seu Minecraft (pacote externo local, opcional)

O mesmo vale para o som: o jogo **não traz nenhum som de
terceiros embutido** — o padrão é a síntese procedural própria —
mas sabe ler, em tempo de execução, os `.ogg` da **sua**
instalação, se você os colocar ao lado do executável. Os sons do
Minecraft não ficam no `.jar` nem no `textures.zip`: eles moram
na pasta `assets` da instalação (arquivos com nome de hash em
`assets/objects/…`, e quem diz qual hash é qual som é
`assets/indexes/*.json`). O jeito mais direto:

1. Copie a pasta **`assets`** inteira da sua instalação
   (normalmente `%appdata%\.minecraft\assets`) para a mesma pasta
   do executável, sem renomear. Pode ser a mesma pasta `assets`
   das texturas: os dois carregadores leem partes diferentes e
   coexistem.
2. Abra o jogo. No `jogo.log` aparece uma linha
   `sons externos: ...assets (indice 26.json) carregado: N
   arquivos .ogg indexados, X/49 eventos cobertos, chuva externa;
   resto procedural` confirmando (o número do índice varia com a
   sua versão).

Alternativa: extrair a árvore de sons e colocar ao lado do
executável como `sons-minecraft.zip`, pasta `sons-minecraft/`,
`sounds.zip` ou pasta `sounds/` (dentro: `sounds/dig/stone1.ogg`,
`sounds/step/grass1.ogg`, `sounds/random/click.ogg`…; os layouts
`assets/minecraft/sounds/…` e `minecraft/sounds/…` também são
aceitos, e um `sounds.json` no pacote é respeitado). A variável
de ambiente `SONS_MINECRAFT` pode apontar outro caminho, ou
`nenhum`/`off` para desligar sem apagar nada.

O que muda: quebrar/colocar/bater/pisar por material
(terra/grama, areia, madeira, folhas, pedra, vidro, metal, neve,
tecido), comer, dano, XP, subir de nível, clique nas telas,
porta, baú, trovão, chuva em loop, portal, explosão, mob
passivo/hostil genéricos e rugido do chefe passam a usar os
arquivos do seu pacote, com variante numerada sorteada e
variação leve de altura/volume, como no vanilla. O que não tem
equivalente honesto (passarinho de dia, grilo de noite, zumbido
de máquina e a música) continua procedural — misturar é o
esperado. Arquivo quebrado ou faltando volta ao procedural
daquele som, com aviso no `jogo.log`; sem pacote nenhum, o jogo
abre exatamente como antes. **Não redistribua a pasta `assets`
nem os `.ogg` junto com o jogo**: são da sua instalação, para
uso seu.

## Controles

| Tecla | Ação |
|---|---|
| W A S D | andar |
| Mouse | olhar |
| Espaço | pular / subir voando / nadar para cima / no ar com élitros no peito, abrir as asas e planar |
| Shift | correr (gasta fome; com fome baixa não corre). Nas telas, shift-clique move a pilha inteira (baú, máquina, terminal, CPU, suporte de poções) e Shift+Q larga a pilha |
| Ctrl | agachar (no chão anda devagar; voando/nadando desce) / Control+botão direito coloca bloco encostado em bloco interativo ou aldeão, define o filtro da face do conduíte/interface e tira célula vazia do drive; sem Ctrl, o botão direito abre comércio/tela normalmente |
| F11 | tela cheia liga/desliga (borderless no monitor atual; persiste em `configuracoes.cfg` e também dá para alternar na linha **TELA CHEIA** das Configurações — ao reabrir, o jogo já abre no estado salvo) |
| Botão esquerdo (segurar) | quebrar bloco (tempo depende de dureza e ferramenta) / bater em mob na mira |
| Botão direito | colocar bloco / abrir bancada, fornalha, baú, mesa de encantamento, bigorna ou máquina tech / configurar face do conduíte (gira automático→extrair→inserir→desligado; Control+botão direito = filtro da face com o item da mão) / girar manivela, alimentar/retirar máquina cinética, pôr item na correia e ver RPM/stress da peça cinética / trocar fusível queimado com fio de cobre na mão / ver dados do cabo / comerciar com aldeão mirado (Control+botão direito coloca bloco) / dormir na cama / abrir-fechar porta / alavanca e botão / arar com enxada / plantar sementes e cana / balde pega e coloca água/lava / isqueiro acende portal na moldura de obsidiana / olho do vazio encaixa na moldura vazia ou voa para a fortaleza / pérola do vazio jogada teleporta ao bater / fruta do coro comida teleporta / vestir armadura/élitros da mão / pagar e girar o efeito do farol (com barra/diamante/esmeralda na mão; sem pagamento mostra o estado) / foguete de papel planando dá empurrão / comer mirando o ar |
| 1–9 | escolher slot da hotbar |
| E | abrir/fechar inventário + crafting 2x2 |
| Q | largar 1 item da mão (Shift+Q larga a pilha) |
| R | comer o item da mão |
| G | alternar survival/criativo |
| F | alternar voo (só no criativo) |
| + / − | aumentar/diminuir o raio de chunks (2–10, por cima do preset) |
| P | alternar preset gráfico Leve → Bonito → Ultra (padrão Bonito) |
| M | mudo liga/desliga (persiste em `audio.cfg`) |
| [ / ] | volume mestre −/+ 10% (persiste em `audio.cfg`) |
| N | música ambiente procedural liga/desliga (nasce desligada; persiste) |
| V | alternar página da paleta do criativo: construção → tech → digital → cinética fontes (roda d'água, manivela, motor elétrico, eixo, engrenagem, engrenagem grande, caixa de transmissão, bateria, gerador) → cinética máquinas (moedor, prensa, misturador, serraria, correia, funil, baú, eixo, manivela) → vila (composteira, rebolo, atril, suporte de poções, caminho de terra, baú, cama, porta, tocha) → dimensão final (tijolos de pedra, pedra do vazio, moldura do portal, cristal, tijolos infernais, gerador de blaze, caule do coro, ovo, obsidiana) → biomas (bloco de neve, cacto, tronco de pinheiro, tronco de selva, tronco de acácia, arenito, TNT, placa de pressão, caldeirão) → chefe wither/farol (areia de almas, crânio wither, farol, blocos de ferro/ouro/diamante/esmeralda, baú, obsidiana) |
| F3 | tela de debug (FPS, chunks/seções/quads, posição, bioma real com temperatura/umidade, clima, preset, vila e estrutura de bioma mais próximas e localizador da progressão: fortaleza no principal, fortaleza infernal na infernal, vida/cristais do dragão na final) |
| T | pausar/retomar o ciclo dia/noite |
| F5 | salvar o mundo atual em `mundos/<nome>/mundo.dvxl` (as três dimensões + jogador + fornalhas/baús/mesas/bigornas/máquinas/conduítes/rede digital/cinética/aldeões/chefe e cristais) |
| F9 | recarregar o mundo atual do disco (erro vira tela amigável, arquivo intacto) |
| Esc | fechar inventário / pausar (continuar, configurações, salvar e sair) |
| Setas + Enter | navegar nos menus da tela inicial, mundos, pausa e morte |
| Tab | trocar de campo ao criar mundo (nome, seed, modo) |

Receitas novas: baú = anel de 8 tábuas; cama = 3 lã sobre 3 tábuas;
porta = 6 tábuas (2×3, saem 3); laje = 3 tábuas/pedras (saem 6); escada
= 6 tábuas/pedregulhos em degrau (saem 4); tocha de redstone = pó sobre
graveto; alavanca = graveto sobre pedregulho; botão = 1 pedra; lâmpada
= vidro no meio + 4 pós em cruz, ou a clássica pedra luminosa + 4 pós
em cruz;
pistão = tábuas/pedregulho/ferro/pó na receita clássica. Encantamento:
papel = 3 canas em linha (saem 3); açúcar = 1 cana; livro = 3 papéis +
couro; estante = tábuas/livros/tábuas; mesa = livro + 2 diamantes +
4 obsidianas; bloco de ferro = 9 barras (desfaz em 9); bigorna = 3
blocos de ferro em cima, barra no meio, 3 barras embaixo; balde = 3
barras em V; ferramentas de diamante e armadura de ferro nas receitas
clássicas. Portal/infernal: isqueiro = barra de ferro + sílex (sem
forma, 64 usos); pedra luminosa = 4 pós luminosos em 2×2; bloco de
quartzo = 4 quartzos em 2×2; barra de ouro = 9 pepitas (e desfaz).
Final: tijolos de pedra = 4 pedras em 2×2 (saem 4); tijolos infernais
= 4 rochas infernais em 2×2 (saem 4); pó de blaze = 1 vara (saem 2,
sem forma); olho do vazio = pérola + pó (sem forma). Tech: placa manual = 2 barras iguais
(ferro/cobre/ouro, com perda); fio de cobre = 1 placa de cobre (saem
2); circuito básico = placa de ferro no meio + fios em cruz + redstone
nos cantos; cabo de baixa = 3 fios em linha (saem 3), cabo de média =
cabo de baixa + placa de ferro, cabo de alta = cabo de média + placa
de ouro; conduíte básico = placas de ferro nos cantos + vidro nas
bordas + redstone no meio (saem 4), avançado = básico + circuito,
elite = avançado + placa de ouro; gerador = placas de ferro nos cantos
+ fios nas bordas + fornalha no meio; bateria = placas de ferro nos
cantos + redstone em cruz vertical + fios nas laterais; compressor =
placas de ferro nos cantos + pedregulho nas bordas + pistão no meio;
triturador = placas de ferro + sílex em cima, fios + circuito no meio,
pedregulho + placa de ferro embaixo; fornalha elétrica = como o
gerador, mas com circuito embaixo no lugar do fio; máquina de média
voltagem = máquina comum + circuito + placa de ouro (sem forma).
Digital: controlador = placas de ferro nos cantos + circuitos nas
bordas de cima/baixo + fios nas laterais + redstone no meio; drive =
placas/vidro nas bordas + circuitos nas laterais + baú no meio;
terminal = vidro em cima + circuitos/placa no meio + placas/fio
embaixo; interface = placas/fios nas bordas + circuitos nas laterais
+ conduíte básico no meio; CPU = circuitos/vidro em cima, placas de
ouro/circuito no meio, circuitos/placa de ferro embaixo; célula 1k =
redstone/vidro nas bordas + fios/circuito no meio, 4k = 1k + circuito
+ placa de ouro, 16k = 4k + circuito + diamante (sem forma). Na
tela da máquina: entrada só aceita item com receita dela, combustível
só no gerador, saída não aceita inserção, shift-clique move entre
inventário e máquina. Na mesa: item à esquerda, lápis ao lado, clique numa das
três opções (mostra exigência e custo). Na bigorna: item à esquerda,
material/igual à direita, digite para renomear, clique na saída. A paleta do criativo tem nove páginas (tecla **V** alterna):
construção, tech, digital, as duas cinéticas (fontes/transmissão e
máquinas/correia/funil; célula digital é item, crafta no survival),
vila (estações de trabalho e caminho de terra), dimensão final
(blocos da progressão; olho/pérola/fruta são itens), biomas
(neve/cacto/madeiras de bioma/arenito/TNT/placa/caldeirão) e chefe
wither/farol (areia de almas/crânio/farol/blocos minerais; estrela/
élitros/foguete são itens). Slot vazio da
hotbar no criativo coloca o bloco da página atual sem consumir; no
criativo, mão vazia clicando na moldura acende o portal, já que não
há menu de itens ainda. Cabo e conduíte desenham braços visuais até
os vizinhos conectados (só desenho; a conexão lógica é por
adjacência).

Na tela de inventário: clique esquerdo pega/larga a pilha, clique direito
pega metade ou larga de 1 em 1, clique na saída do crafting produz para o
cursor (botão direito produz direto para o inventário). Na tela do baú,
shift-clique move a pilha inteira entre baú e inventário. Na fornalha:
entrada em cima (só aceita item fundível), combustível embaixo (só aceita
combustível), saída à direita — retirar o resultado libera o XP guardado
em orbes.

## Arquitetura

```
src/
  block.rs       registro de blocos orientado a dados (ID u16 + tabela)
  chunk.rs       coluna 16×16×128, armazenamento denso em memória
  world.rs       mapa de chunks, acesso por coordenada de mundo
  audio.rs       áudio procedural: síntese pura (ruído filtrado,
                 senoides, envelopes), mixer com teto de 24 vozes,
                 pan/atenuação, chuva e música em loop gerados por
                 código, config persistida; saída cpal/WASAPI só
                 com a feature `audio` no Windows (sem dispositivo
                 ou sem feature, silêncio sem travar o jogo)
  shell.rs       casca pura: título provisório, mundos múltiplos em
                 pastas (sanitização de nome, seed digitada, migração
                 do save antigo por cópia), configurações persistidas,
                 dificuldade e layouts/geometria dos menus
  render/shell_ui.rs telas da casca ligadas ao App (título com panorama,
                 mundos, criar, configurações, pausa, morte, carregamento)
  biome.rs       biomas por temperatura/umidade/continentalidade (clima
                 contínuo, cor de vegetação/água/névoa, precipitação)
  weather.rs     clima dinâmico puro (limpo/chuva/tempestade, RNG da seed,
                 intensidade suave, raio visual, chuva enche caldeirão)
  structures.rs  templo do deserto + navio naufragado determinísticos
                 (plano por região, saque uma vez, explosão contida)
  generation.rs  terreno determinístico por seed (value noise + fBm,
                 continentalidade p/ oceano profundo, vegetação por bioma)
                 + subsolo: cavernas (ruído 3D em grade grossa), minérios em
                 veios por profundidade, ardósia, bolsões, lava
                 + dimensão infernal: teto/chão de rocha infernal, mares de
                 lava, quartzo, pedra luminosa, areia de almas, árvores carmesim
                 + fortaleza subterrânea/fortaleza infernal carimbadas e
                 dimensão final: ilha central/externas, pilares/cristais, coro
  dimension.rs   dimensões (principal/infernal/final, seed derivada, estado
                 separado por dimensão) e portal de obsidiana: moldura
                 4×5–10×10, acender/apagar, escala 8:1 com limite seguro,
                 achar ou construir o portal do outro lado, temporizador
  light.rs       luz por bloco 0–15: céu + emissivos (tocha/lava), BFS por
                 chunk, atualização localizada em duas fases (sem luz fantasma)
  texture.rs     texturas procedurais próprias 64×64 (atlas em camadas +
                 mipmaps gerados em código, nenhum asset de terceiros)
  texpack.rs     pacote de texturas externo local (opcional): lê em tempo
                 de execução o texturas-minecraft.jar/.zip ou pasta
                 assets/ que o David colocar ao lado do .exe e mapeia
                 block/item/entity/gui p/ tiles, ícones e HUD, com
                 fallback procedural; ZIP/inflate/PNG próprios, sem
                 dependência nova e sem asset de terceiros embutido
  jobs.rs        pools de threads de geração e de meshing (fila + canal,
                 cancelamento de resultado obsoleto por sequência)
  meshing.rs     greedy meshing + AO por vértice, passe translúcido separado,
                 chunks afetados por uma edição (remesh localizado),
                 snapshot com borda e mesh por seção de 16³
  occlusion.rs   conectividade por seção + BFS de visibilidade (cave
                 culling conservador, desligável no preset)
  perf.rs        presets Leve/Bonito/Ultra, medidor de FPS, dados do F3
  shaders.rs     shaders WGSL em texto puro (validados por teste com naga,
                 sem precisar de GPU)
  physics.rs     jogador AABB 0,6×1,8, gravidade, pulo, colisão eixo a eixo
  raycast.rs     DDA voxel para quebrar/colocar
  save.rs        save binário próprio versionado (v13), RLE + CRC32, escrita
                 atômica; as três dimensões (chunks editados + extras de
                 cada uma, incl. tech, rede digital, cinética, vila e
                 progressão final, baús de estrutura) + clima global + jogador
                 (inventário, vida/fome, XP, armadura, posição, modo,
                 dimensão atual); v1–v12 carregam
  endgame.rs     progressão final pura: fortalezas determinísticas,
                 portal de 12 olhos, localizador, pilares/cristais,
                 projéteis, chefe dragão (voo/cura/contato/tiro),
                 portal de saída/ovo e teleporte da fruta do coro
  village.rs     vila determinística (plano por região, casas/caminhos/
                 plantação/poço/postes), profissões, trocas com preço
                 dinâmico/descanso e materialização sem duplicar
  kinetic.rs     fundação cinética própria: rede localizada com orçamento
                 (eixo/engrenagem com razão e inversão/caixa de esquina),
                 stress com sobrecarga e trava seguras, fontes (roda
                 d'água por fluxo/manivela/motor elétrico drenando a
                 tech encostada), máquinas orientadas a dados, correia
                 reta + funil sem perda/duplicação, visual dinâmico
                 procedural (peças girando sem remesh de chunk)
  tech.rs        fundação da tech unificada: energia única com voltagem/
                 amperagem (32/128/512 V, perda e capacidade por tier,
                 fusível seguro sem explosão, rede localizada com
                 orçamento por tick), máquinas base orientadas a dados
                 (gerador/bateria/triturador/fornalha elétrica/compressor)
                 e conduíte único item/fluido/energia com modo/filtro
                 por face
  digital.rs     armazenamento digital unificado: rede pelo conduíte
                 (dados no mesmo bloco), controlador drenando energia
                 por dispositivo (limite simples de 32, sem canais),
                 células 1k/4k/16k por tipos/quantidade, terminal com
                 busca e rolagem, interface importar/exportar com
                 filtro e orçamento, autocrafting recursivo contido
                 (plano em etapas, ciclo/profundidade limitados)
  enchant.rs     mesa de encantamento (estantes, opções determinísticas,
                 custo nível+lápis), encantamentos orientados a dados e
                 bigorna (reparo, combinação, renomear, desgaste)
  fluid.rs       água/lava contidos: fonte, níveis correndo/caindo, fila
                 com orçamento por tick, interação obsidiana/pedra/
                 pedregulho e balde
  streaming.rs   chunks ao redor do jogador: fila por distância, plano
                 assíncrono para as threads, descarga com histerese,
                 edição nunca é apagada
  sky.rs         ciclo dia/noite: cor do céu/névoa e luz por hora do dia
  item.rs        itens orientados a dados (bloco/material/ferramenta/comida),
                 pilhas com limite, inventário 36 slots, lógica de clique pura
  crafting.rs    receitas com/sem forma, busca por grade 2x2/3x3 (espelha),
                 grade que consome e produz
  survival.rs    modo, vida/fome/saturação, quebra com tempo e tier de
                 ferramenta, drops por bloco, dano de queda, morte/respawn
  drops.rs       itens no chão: gravidade, pouso, coleta ao encostar
                 (parcial se o inventário estiver cheio), expiração em 5 min;
                 orbes de XP que voam até o jogador
  furnace.rs     fornalha: receitas de fundição, combustível com tempo de
                 queima, progresso, XP guardado até retirar o resultado
  experience.rs  XP na curva clássica (nível, pontos, fração da barra)
  storage.rs     baú de 27 slots: clique, shift-clique e conteúdo ao quebrar
  building.rs    cama (colocar/dormir/spawn), porta 2 de altura, laje
                 (embaixo/em cima/dupla), escada, apoio de chão
  redstone.rs    redstone contido: fio 0–15 com queda, fontes (tocha/
                 alavanca/botão), lâmpada e pistão, fila localizada com
                 orçamento por tick
  mobs.rs        mobs orientados a dados (porco/ovelha/zumbi/porco-zumbi/
                 aldeão/golem/enderman/blaze): IA leve por
                 temporizador, spawn/despawn por distância e luz, combate
  farming.rs     agricultura: arar, plantar, trigo por random tick com
                 luz, muda virando árvore, drops de colheita
  hud.rs         mira, hotbar com quantidades, corações/fome, barra de
                 quebra, barra do chefe, tela de inventário/crafting
                 (geometria pura)
  render/mod.rs  janela + GPU (winit + wgpu), buffers por chunk, só com
                 --features render
tests/core.rs    testes do núcleo (chunk, geração, meshing, raycast, colisão, save)
tests/construcao.rs  testes de baú/cama/porta/laje/escada/redstone/pistão/save v4
tests/base2.rs   testes de streaming, remesh localizado, AO, céu e HUD
tests/base3.rs   testes de subsolo, luz, texturas, frustum, threads, streaming assíncrono
tests/survival.rs testes de inventário, quebra/ferramenta, crafting, vida/fome,
                 queda, drops, HUD/inventário e save + migração v1
tests/progressao.rs testes de fornalha/combustível, XP/orbes, IA/spawn/combate
                 de mobs, agricultura, HUD da fornalha e save v3 + migração v2
tests/perf_visual.rs meshing em thread idêntico ao síncrono, occlusion
                 conservador, presets/FPS, F3/fonte, matriz da luz e
                 validação dos shaders WGSL
tests/encantamento.rs mesa/estantes/opções, efeitos, bigorna, receitas,
                 fluidos/obsidiana/balde, natação/queima, cana, HUD das
                 telas novas e save v5 + migração v4
tests/dimensao.rs portal válido/inválido/eixo Z/apagar, escala 8:1,
                 viagem, geração infernal determinística, água evaporando,
                 sílex/receitas, porco-zumbi e save v6 + migração v5
tests/tech.rs    energia/tiers/perda/capacidade, fusível, máquinas e
                 receitas, conduíte item/fluido/energia sem perda nem
                 duplicação, orçamento de nós, progressão sem deadlock,
                 tela da máquina e save atual + migração v6
tests/digital.rs rede digital: depositar/retirar/busca/rolagem,
                 capacidade por tipos/quantidade, import/export com
                 filtro, autocrafting recursivo (faltante total, sobra,
                 ciclo/profundidade, cancelamento), colisão de IDs e
                 migração v8, falta de energia, limite de dispositivos,
                 conflito, telas e save v9 — sempre conferindo conservação
tests/aldeoes.rs vila determinística/sem costura, ativação sem duplicar,
                 comércio com preço/descanso, rotina/golem, tela de trocas
                 e save v11 + migração v10
tests/final.rs   olho/pó/receitas, fortaleza determinística e carimbo,
                 portal de 12 olhos, escala/ambiente, fortaleza infernal/
                 blaze, enderman olhar/teleporte/spawn, ilha/cristais/coro,
                 chefe/cristal/projéteis em lógica pura, saída/fruta,
                 save v12 nas três dimensões + migração v11, HUD/F3
tests/audio.rs   síntese (duração/amplitude sem clipping/envelope,
                 variação por seed), chuva/música em loop sem clique,
                 mixer (teto de vozes, pan, soft-clip, loop que
                 suaviza e some), espacialização e config — tudo
                 sem dispositivo de áudio
tests/biomas.rs  bioma determinístico/transição sem costura/tint,
                 vegetação por bioma, clima e efeitos (fogo/caldeirão/
                 hostil), templo/navio/saque uma vez/explosão e
                 save v13 + migração v12 montada na mão
tests/alquimia.rs receitas/modificadores do suporte, efeitos/duração,
                 arremessável em área, agricultura/mobs novos, fontes de
                 ingredientes, HUD e save v14 nas dimensões
tests/wither_farol_voo.rs IDs/receitas, murcha/pressa/resistência,
                 esqueleto wither e drop raro, invocação em T nos dois
                 eixos, chefe em lógica pura, pirâmide/alcance/céu do
                 farol, planar/foguete/durabilidade, baú de ilha externa
                 e save v15 + migração v14 montada à mão
tests/cinetica.rs propagação/razao de engrenagem/caixa, stress e
                 sobrecarga sem quebrar, trava de fontes, roda d'água
                 por fluxo, manivela, motor drenando bateria, máquinas,
                 correia+funil+baú conservando itens, fim bloqueado,
                 receitas, visual girando e save v10 + migração v9
```

Decisões de leveza: núcleo sem nenhuma dependência externa; renderização
isolada atrás de feature; sem rede/servidor/API de mods; um sistema só para
cada coisa duplicada nos mods originais (ver `../CLASSIFICACAO.md`).

O visual atual é vibrante estilo Bedrock/Dungeons dentro do orçamento:
textura procedural 16×16 por bloco + sombreamento por direção + ambient
occlusion por vértice + luz por bloco (embutidos na mesh; o shader combina
a luz do céu com a hora do dia e com a **sombra do sol** — shadow map com
PCF 3x3 no Bonito/Ultra, desligada no Leve e à noite; a sombra só morde a
luz do céu, tocha continua acesa), céu com ciclo dia/noite, névoa na cor
do céu e saturação por preset. **A sombra ainda não foi validada
visualmente** (a janela nunca abriu nesta VM; só a lógica e o WGSL foram
testados) — acne/peter-panning e o visual geral só o teste no Windows diz.

## Benchmark headless

```powershell
cargo run --release --bin bench              # seed padrão, raio 4, 3 repetições
cargo run --release --bin bench -- 12345 6 5 # seed, raio, repetições
```

Mede geração + snapshot/meshing/conectividade de uma área fixa sem
janela/GPU, para comparar rodadas de otimização com o mesmo trabalho.

Limitações conhecidas (tech/cinética): sem tanque de fluido ainda
(buffer do conduíte + colocar/extrair fonte); sem dano de cabo nem
explosão (fusível é a proteção desta etapa); energia guardada em
máquina/bateria quebrada e fluido no buffer de conduíte quebrado se
perdem (itens de dentro dropam); máquinas de alta voltagem ainda não
têm receita (só baixa/média craftáveis); sem transformador. Cinética
é fundação: correia só reta (sem curva/subida), funil só vertical,
motor elétrico só drena gerador/bateria encostado (sem cabo), roda
d'água não tira o sentido da direção do fluxo, máquina/fonte aceita
ligação de qualquer lado, sem contraption/estrutura móvel, trem,
braço mecânico, deployer, montagem sequencial, motor a vapor,
pressão/magia/espaço — diferenciais completos vêm depois da
filtragem da modlist. Limitações gerais: couro vem do porco (sem vaca ainda) e só há
armadura de ferro; vestir é botão direito na mão, sem slots de armadura
na tela; renomear só A–Z/0–9/espaço; fluido não destrói planta/tocha/fio
ao invadir nem empurra item/mob; dimensão infernal contida (moldura até 10×10, cama só recusa em vez de
explodir, limite de mundo ±1.000.000 no principal/final e ±125.000 na
infernal pela precisão do f32); dimensão final contida (chefe sem
pathfinding/animação complexa e sem renascer, cristal manual não cura,
olho jogado não quebra, pérola/fruta sem dano de queda clássico além
dos 2 da pérola, estruturas só em chunk novo). A janela ainda não foi testada no Windows do David
(compila nesta VM sem tela/GPU, mas isso não garante que abre lá — tudo
só foi verificado por teste de lógica); mobs são porco, ovelha, coelho, zumbi, aranha, porco-zumbi, esqueleto wither, aldeão, golem, enderman,
blaze e ghast (mais os chefes dragão e wither), sem
pathfinding (pulam degrau de 1 bloco e podem travar em parede/canto); o áudio
procedural nunca foi ouvido (VM sem caixa de som) e a música nasce desligada
e sem reprodução ainda; vila é contida (4 casas fixas por vila, sem
reprodução/reputação/raid, aldeão não colhe nem repõe plantação, golem
não é construível ainda e profissão nova só assumindo estação livre); zumbi só spawna na superfície (caverna
ainda não); agricultura sem hidratação/pisoteio da terra arada e sementes
caindo de bloco de grama (sem grama alta ainda); fornalha sem luz própria
acesa no mundo; tocha só apoia em cima de bloco (sem parede) e ainda é um
cubo; sem animação de comer nem de quebra além da barra de progresso;
translúcidos são ordenados por seção, não por face; geração e meshing
rodam em threads com orçamento de upload por frame, mas copiar o snapshot
ainda é custo da thread principal; o occlusion culling é conservador
(seção selada não desenha, mas seção alcançável por túnel desenha mesmo
atrás de parede fina); a sombra do sol não foi validada visualmente; a
tocha ainda é um cubo com
textura de tocha, sem a forma 3D fina; altura do mundo segue 128. Chefe wither contido: sem pathfinding, sem arco ainda (resistência a projétil abaixo de meia vida já vale para poção arremessável), destruição menor que a clássica e um chefe por dimensão; farol sem tela própria (pagamento gira a escolha) e feixe sólido fino (pipeline de entidades é opaco) só dentro dos chunks carregados; élitros sem navio do fim (baú de ilha externa), sem modelo de asas em primeira pessoa e sem reparo ainda.

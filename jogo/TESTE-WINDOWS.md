# Primeiro teste no Windows — checklist do David

TechCraft — jogo voxel offline, feito para o seu PC (Ryzen 5 5600H, GTX 1650 4 GB,
Windows 11). Este é o primeiro teste com a janela abrindo de verdade:
até aqui tudo foi verificado por teste automatizado e compilação numa
máquina sem tela. Se algo der errado, não é culpa sua — me manda o
erro (no fim desta página diz exatamente o quê).

## 1. Abrir o jogo

**Se você pegou o pacote com `.exe`** (`jogo-windows-2026-12-12.zip`):
descompacte e dê dois cliques em **`jogar-exe.bat`** — não precisa
instalar Rust nem compilar. Aviso honesto: esse executável foi
compilado numa máquina Linux e **nunca foi executado**; se ele não
abrir, use o pacote de código-fonte abaixo e me mande o erro.

**Pacote de código-fonte** (`jogo-fonte-2026-12-12.zip`):

1. Descompacte o zip numa pasta sua (ex.: `Documentos\jogo-voxel`).
2. Abra a pasta `jogo` e dê dois cliques em **`jogar.bat`**.
   - Se ele disser que o `cargo` não foi encontrado: instale o Rust
     pelo site que o próprio script mostra (rustup.rs, opções padrão),
     feche a janela e rode o `jogar.bat` de novo. O script **não**
     baixa nada sozinho.
   - Na primeira vez ele baixa as dependências de janela/GPU e compila:
     pode demorar alguns minutos, com muito texto passando. É normal.
3. Quando a janela abrir, você cai na **tela inicial** (VOXEL DO
   DAVID, título provisório), com o terreno girando ao fundo. Clique
   em **Novo mundo**, dê um nome, deixe a seed vazia (aleatória) ou
   digite uma, escolha survival e crie. Aí clique na janela para
   capturar o mouse; `Esc` pausa. Mundo novo em survival abre de
   mãos vazias. O passo 13 detalha a casca inteira.

> `compilar.bat` faz a mesma coisa sem abrir o jogo (só compila). Use
> se quiser separar "compilou?" de "abriu?".

## 2. FPS nos três presets (o número que eu mais quero)

1. Aperte **F3** (tela de debug: FPS, tempo de frame, chunks; a última
   linha localiza a fortaleza da progressão final).
2. Ande e voe um pouco (tecla **G** vai para o criativo, **F** voa) e
   anote o FPS no preset **Bonito** (o padrão).
3. Aperte **P** para alternar **Leve → Bonito → Ultra** e anote o FPS
   de cada um, parado no mesmo lugar e andando/voando.
4. Olhe a sombra do sol no Bonito/Ultra: aparece? Tem pontinhos
   tremendo (acne) ou sombra deslocada? Me conta como ficou.

## 3. Jogar o básico

- **WASD** anda, mouse olha, **Espaço** pula, **Shift** corre,
  **Ctrl** agacha (anda devagar; voando desce).
- Segure o **botão esquerdo** num tronco até quebrar; pegue o item do
  chão encostando nele. **Botão direito** coloca bloco.
- **E** abre o inventário (crafting 2x2): tronco → tábuas → gravetos →
  bancada. Botão direito na bancada abre o 3x3.
- **1–9** escolhe o slot da hotbar; **Q** larga item; **R** come.
- Quebre pedra com picareta, pegue carvão, faça a fornalha e funda
  uma barra de ferro, se quiser fechar o ciclo inicial.

## 4. Salvar e carregar

1. **F5** salva. O save do mundo atual é
   **`mundos\<nome-do-mundo>\mundo.dvxl`**, na pasta de onde você
   abriu o jogo (se tinha um `mundo.dvxl` antigo solto, ele foi
   copiado para `mundos\mundo-antigo\` e o original ficou intacto).
2. Quebre/coloque alguns blocos, ande para longe, aperte **F9**:
   tem que voltar exatamente ao estado do F5 (posição, inventário e
   blocos). Se não voltar, me conta o que mudou.

## 5. Primeira linha tech (1 minério → 2 barras)

Jeito rápido, sem craftar tudo: aperte **G** (criativo) e **V** para a
página tech da paleta. Slot vazio da hotbar coloca o bloco da paleta
sem consumir — os slots são: gerador, bateria, triturador, fornalha
elétrica, compressor, cabo, conduíte, cabo médio, conduíte avançado.
Máquina da paleta entra em baixa voltagem.

1. Coloque em linha: **gerador → cabo → triturador** e, ao lado,
   **fornalha elétrica** ligada por cabo também. Repare nos braços do
   cabo ligando nos vizinhos.
2. Botão direito no gerador: ponha carvão no combustível. (No
   criativo você ainda precisa do carvão no inventário — pegue
   minerando ou volte ao survival depois de montar a linha; se travar
   nisso, me fala que eu facilito.)
3. Botão direito no triturador: ponha 1 ferro bruto na entrada.
   Em ~5 s saem **2 pós de ferro**.
4. Pós na fornalha elétrica viram **2 barras** — o dobro do minério.
   É esse o teste: 1 minério → 2 barras.
5. Extra, se quiser: troque o cabo por **conduíte** entre baú e
   máquina e veja item andar sozinho; botão direito no conduíte gira
   o modo da face (automático → extrair → inserir → desligado).

O passo a passo craftando tudo no survival está no `README.md`,
seção "Primeira linha tech".

## 6. Rede digital (opcional, depois da linha tech)

No criativo, aperte **V** até a página **digital** da paleta
(controlador, drive, terminal, interface, CPU, conduíte, gerador,
bateria, cabo). Monte em linha: **gerador → conduíte → controlador →
conduíte → drive → terminal**, ponha carvão no gerador e craft uma
**célula 1k** no survival/bancada (célula é item; receita no README)
— botão direito no drive com ela na mão encaixa. Botão direito no
terminal: digite para buscar (buscar "ferro" tem que achar a barra
de ferro), shift-clique num item do inventário deposita, clique na
linha retira. Deposite mais de 10 tipos diferentes e confira a
**rolagem da lista**: roda do mouse e setas/PageDown rolam, a barra
no canto e o "X-Y DE Z" acompanham, e clicar numa linha rolada
retira aquele item mesmo. O topo da tela mostra se a rede está
ligada e quantos dispositivos ela usa (limite 32). Se aparecer
SEM ENERGIA, confira carvão no gerador e conduíte ligando tudo
(cabo de energia puro não carrega os dados).

Extra da rede, se quiser: ponha uma **CPU de crafting** ligada,
grave o padrão de tábuas (1 tronco) e o de bancada (4 tábuas),
deposite só troncos e peça a bancada pelo terminal (shift-clique na
linha) — ela tem que fazer as tábuas sozinha antes (autocrafting
recursivo). Salve com F5 no meio e carregue com F9: o trabalho tem
que continuar sem perder nem duplicar item.

## 7. Linha cinética (opcional, depois da tech)

No criativo, aperte **V** até a página **cinética fontes** (roda
d'água, manivela, motor elétrico, eixo, engrenagem, engrenagem
grande, caixa de transmissão, bateria, gerador) e depois a
**cinética máquinas** (moedor, prensa, misturador, serraria, correia,
funil, baú, eixo, manivela). Monte em linha: **manivela → eixo →
moedor** (eixo pega a direção da face que você clica; clique na
lateral da manivela para o eixo sair na horizontal). Botão direito
no moedor com ferro bruto na mão põe na entrada; botão direito na
manivela gira por 5 s — o eixo e o moedor têm que girar junto, e em
~10 s de giro sai **1 pó de ferro** (mão vazia no moedor retira).
Botão direito em qualquer peça mostra RPM/stress no console (janela
preta); Control+botão direito coloca bloco encostado.

Extras rápidos, se quiser: ligue **prensa + moedor** na mesma
manivela — a rede sobrecarrega e para sem quebrar nada; tire um e
ela volta. Ponha **roda d'água** com água correndo encostada no
lugar da manivela. Monte **baú → funil → correia → baú** (correia
anda para onde você olha ao colocar; encoste um eixo girando nela)
e veja o item andando e caindo no baú do fim. Salve com **F5** com
item na correia e carregue com **F9**: nada pode sumir nem duplicar.

## 8. Vila e comércio (opcional, exploração)

Aperte **F3**: a linha `VILA X Z DIST` mostra o centro e a distância
da vila mais próxima (na seed padrão, centro **53, 75**, a ~81
blocos do spawn — voe no criativo com **G** + **F** para chegar
rápido). Chegando: praça com poço e postes acesos, caminhos, plantação
de trigo e 4 casas com porta/cama/baú. Os 4 aldeões (fazendeiro,
ferreiro, bibliotecário, clérigo) passeiam de dia e vão dormir à
noite; o golem de ferro fica perto da praça.

**Botão direito num aldeão** abre a tela de trocas: clique numa linha
para trocar (linha verde = você tem os itens). Teste rápido: pegue
trigo da plantação, venda 20 trigo por 1 esmeralda ao fazendeiro e
compre pão com a esmeralda. Repita a mesma troca várias vezes e veja
o preço subir; a oferta esgota e só descansa com o aldeão de dia perto
da estação dele. Salve com **F5**, carregue com **F9** e confira que
aldeões/golem continuam lá, sem duplicar, e que baú esvaziado não
reenche. Se puder, espere a noite e veja zumbi mirando aldeão e o
golem defendendo. Anote: achou a vila pelo F3? Aldeão enroscou em
algum canto? A tela de trocas ficou legível/clicável?

## 9. Portal (opcional, se sobrar ânimo)

No criativo, página de construção da paleta (tecla **V** de novo),
slot 9 é obsidiana: monte uma moldura 4×5 (cantos podem faltar) e
clique com a mão vazia na moldura para acender. Fique dentro do
portal até viajar, dê uma volta na dimensão infernal (quartzo e
pedra luminosa são o loot) e volte pelo portal. Anote o FPS lá
dentro com o F3 também.

## 10. Dimensão final e dragão (opcional, o teste novo desta rodada)

Jeito rápido de validar sem farmar tudo: no criativo (**G**), aperte
**V** até a página **dimensão final** da paleta (tijolos de pedra,
pedra do vazio, moldura do portal, cristal, tijolos infernais,
gerador de blaze, caule do coro, ovo, obsidiana) e confira se os
blocos colocam e têm textura própria. Depois o caminho de verdade:

1. **F3 no principal**: a linha `FORTALEZA ...` tem que mostrar direção,
   distância e X/Z/Y da fortaleza mais perto (anel a ~720+ blocos,
   piso Y=26). Voe até lá no criativo; quando disser `AQUI - CAVE PARA
   BAIXO`, cave até a sala de tijolos de pedra com lava e a moldura
   5×5 (1–4 olhos já encaixados). Anote se achou sem se perder.
2. **Olho/pérola/pó**: de noite, ache um **enderman** (alto, olhos
   roxos): olhar nos olhos tem que irritar, ele teleporta ao apanhar e
   dropa a pérola. Na dimensão infernal, o **F3** mostra
   `FORTALEZA INFERNAL ...`: ache a plataforma de tijolos infernais,
   mate um **blaze** (voa e atira bola de fogo) e pegue a vara.
   Craft: vara → 2 pós; pérola + pó → **olho do vazio**. Botão direito
   com o olho no ar: ele voa para a fortaleza e cai de volta.
3. **Ativar e viajar**: botão direito com olho em cada moldura vazia
   até 12/12 — o interior 3×3 acende. Entre e fique dentro: você sai
   na plataforma de chegada da **ilha final** (céu escuro com estrelas,
   névoa roxa, sem dia/noite). Confira o FPS no F3 lá também (linha do
   dragão: vida e cristais).
4. **Chefe**: a barra `DRAGAO DO VAZIO` aparece no topo. Quebre um
   **cristal** no topo de um pilar (cuidado: explode) e veja a contagem
   de cristais do F3 cair; com cristal vivo, feixes de pontinhos ligam
   o cristal ao dragão e ele cura. Bata no dragão quando ele mergulhar
   (clique esquerdo mirando no corpo) e veja a barra descer. Se cair no
   vazio no survival, tem que tomar dano e renascer no principal; no
   criativo, volta para a plataforma.
5. **Salvar no meio**: **F5** na ilha (depois de quebrar 1–2 cristais),
   **F9** e confira que cristais quebrados continuam quebrados e o
   dragão continua com a mesma vida aproximada. Se matar o dragão:
   chuva de XP, portal de saída + ovo no centro da ilha; entrar no
   portal volta para o spawn. Fruta do coro (flor das ilhas externas)
   comida teleporta para perto; pérola jogada teleporta ao bater.

Anote: achou fortaleza/fortaleza infernal pelo F3/olho? O dragão
enroscou em pilar ou sumiu? Cristal curou/explodiu? FPS na ilha?
Qualquer erro, texto da janela preta como no fim desta página.

## 11. Biomas, clima e estruturas (o teste novo desta rodada)

1. **F3 no spawn**: a linha do bioma tem que mostrar o bioma real com
   `T`/`U` (temperatura/umidade) — no spawn da seed padrão é
   `FLORESTA`. Ande/voe longe (criativo **G** ajuda) e confira a cor da
   grama/folhas mudando **aos poucos** até virar deserto (areia, cacto
   que espeta, arbusto seco), taiga nevada (pinheiro, neve no chão,
   gelo na água), selva (árvore alta), savana (acácia), praia e oceano
   fundo. Anote se alguma fronteira tem degrau de cor ou costura de
   chunk, e o FPS em cada preset (**P**) — principalmente na floresta/
   selva, que têm mais árvore.
2. **Clima**: jogue alguns minutos no mundo principal — a primeira
   chuva vem em poucos minutos. Confira: céu escurecendo aos poucos,
   gotas caindo só onde o céu está aberto (embaixo de telhado/árvore
   densa não), névoa mais perto e **FPS durante a chuva** nos presets.
   Se virar tempestade: clarão + coluna do raio e **trovão** (som procedural novo —
   é esperado). Em bioma frio tem que **nevar**; no deserto, **não cai
   nada** mesmo chovendo no resto do mundo. Dormir limpa o tempo.
3. **Efeitos**: coloque um **caldeirão** (paleta **V** até a página
   biomas, ou 7 ferros em U) a céu aberto e espere a chuva encher;
   balde vazio mirando ele tira a água, balde de água mirando o vazio
   enche. Se estiver pegando fogo (lava) e sair na chuva, o fogo tem
   que apagar. Zumbi de dia sob chuva **não** queima; na tempestade,
   hostil pode aparecer de dia.
4. **Estruturas**: o **F3** mostra `TEMPLO DO DESERTO` ou
   `NAVIO NAUFRAGADO` mais perto com X/Z e distância. Voe até um deles:
   templo = pirâmide de arenito com câmara e 2 baús (saque modesto);
   **cuidado com a placa de pressão no centro** — pisar detona a TNT
   embaixo (explosão contida, baú sobrevive). Navio = casco de
   pinheiro submerso com mastro e 2 baús. Esvazie um baú, salve
   (**F5**), carregue (**F9**) e confira que **não reencheu**. Salve
   também **no meio da chuva** e confira que volta chovendo.
5. **Save antigo** (se tiver um da rodada anterior): carregue e
   confira que abre — chunk que você editou fica igual, mas a
   paisagem não editada ao redor pode ter mudado com os biomas novos
   (é esperado nesta rodada; me conta se algo importante sumiu).

Anote: biomas reconhecíveis? Chuva/neve/raio apareceram? FPS na chuva
e na selva por preset? Achou templo/navio pelo F3? A armadilha
detonou sem apagar o templo? Qualquer erro, texto da janela preta
como no fim desta página.

## 12. Áudio procedural (o teste novo desta rodada)

O jogo agora tem som **gerado por código** (nenhum arquivo de som):
quebrar/colocar/pisar muda por material (terra, madeira, pedra, vidro,
metal...), comer, dano, XP, clique nas telas, porta/baú, fornalha e
máquina trabalhando, chuva contínua, trovão, passarinho de dia, grilo
de noite, mob por perto, portal e chefe. **Ninguém ouviu isso ainda**
(a VM de desenvolvimento não tem caixa de som), então o seu ouvido é
o teste de verdade:

1. Ao abrir, a janela preta deve dizer `Audio: saida aberta ...`.
   Se disser que não abriu dispositivo, o jogo segue sem som — me
   manda essa linha.
2. Quebre e coloque blocos de materiais diferentes, ande sobre grama,
   pedra e madeira, abra um baú e uma porta, coma algo, colete XP.
   Anote o que soou estranho, alto demais ou irritante.
3. **M** liga/desliga o mudo; **[** e **]** baixam/sobem o volume;
   feche e abra o jogo e confira que o volume/mudo **ficou salvo**
   (arquivo `audio.cfg` ao lado de onde você abriu).
4. **N** liga a música ambiente procedural (ela nasce **desligada**
   de propósito). Ouça um minuto: se ficar ruim ou irritante, aperta
   N de novo e me conta — ela só fica se você aprovar.
5. Se chover: o som da chuva acompanha a intensidade e abafa sob
   teto; na tempestade, o trovão vem com o raio.

## 13. Casca do jogo: título, mundos, pausa e configurações (teste novo)

1. **Tela inicial**: abre sem travar mesmo sem nenhum mundo? O
   panorama do terreno gira ao fundo? **Jogar** fica apagado sem
   mundo e acende depois de criar um? Navegue com **setas + Enter**
   e com o mouse.
2. **Criar mundo**: crie um com nome seu e seed digitada (número e
   depois outro com texto), um em survival e um em criativo. Confira
   na lista: nome, modo, seed, data e tamanho. Apague um mundo de
   teste (**Del** ou botão Apagar) e confirme que pede confirmação
   e que os outros mundos continuam lá. Se tinha save antigo solto,
   confira o **Mundo antigo** na lista e que o `mundo.dvxl` original
   continua na pasta.
3. **Pausa**: jogando, aperte **Esc** — o mundo tem que parar de
   verdade (mob/clima congelados). Continue, abra Configurações a
   partir da pausa e volte; depois **Salvar e sair** e reabra o
   mesmo mundo pela lista: posição/inventário/blocos iguais?
4. **Configurações**: mude preset, raio, volume, música,
   sensibilidade, FOV, inverter Y e dificuldade (setas ou clique
   nas metades da linha). Feche e abra o jogo: tudo ficou salvo
   (`configuracoes.cfg`)? No **pacífico**, hostil não nasce nem
   machuca; no difícil, zumbi bate mais forte.
5. **Morte**: morra de propósito (queda/zumbi): aparece a tela de
   morte? **Renascer** volta ao spawn/cama e seus itens ficaram onde
   você caiu?
6. **Carregamento**: abrir/criar mundo e passar por portal mostram a
   telinha de carregamento sem travar?
7. Anote: algum botão não respondeu, texto cortado, menu difícil de
   navegar, nome/seed estranho na lista? Foto da tela ajuda muito.


## 14. Alquimia e efeitos (teste novo desta rodada)

1. **Suporte**: crafta com vara de blaze sobre 3 pedregulhos, coloca
   no chão e abre com botão direito. A tela mostra ingrediente em
   cima, pó de blaze à esquerda, 3 garrafas embaixo, cargas e dica do
   próximo passo. Shift-clique no inventário manda cada item ao slot
   certo. Anote se algum slot aceitou item errado ou duplicou garrafa.
2. **Primeira poção**: garrafas de vidro (3 vidros em V), enche 3 na
   água (botão direito mirando a água), põe no suporte com pó de blaze
   e **verruga infernal** em cima (nasce na areia de almas do infernal;
   planta de volta na areia de almas). Em 20 s viram poção estranha.
   Depois **açúcar** em cima: vira velocidade. Fecha a tela no meio de
   um preparo e confere que continua preparando.
3. **Beber**: segura o botão direito com a poção na mão — barra roxa
   enche em ~1,6 s, efeito aparece no canto superior direito com
   tempo, você anda mais rápido e a garrafa vazia volta. Solta no meio
   do gole: tem que cancelar sem consumir.
4. **Modificadores**: pó de redstone alonga, pó de pedra luminosa faz
   nível II, pólvora faz arremessável. Joga a arremessável no chão
   perto de um zumbi/porco e confere o efeito nele; joga cura num
   porco machucado. Olho fermentado em velocidade vira lentidão.
5. **Efeitos fortes**: resistência ao fogo (creme de magma) e entra na
   lava sem machucar; visão noturna (cenoura dourada) clareia a noite
   e pisca no fim; respiração aquática (baiacu de navio/clérigo) e
   mergulha sem gastar ar; veneno em você para em 1 de vida.
6. **Mobs novos**: aranha no escuro (dropa olho/fio), coelho pulando
   de dia (carne assa; pé é raro), ghast voando no infernal atirando
   bola de fogo (dropa lágrima). Anote se algum modelo ficou estranho
   ou atravessando parede.
7. **Save**: com efeito ativo e suporte no meio do preparo, salva
   (**F5**), carrega (**F9**) e confere tempo do efeito e conteúdo do
   suporte. Viaja pelo portal e volta: suporte de cada dimensão fica
   no lugar dele. Save antigo (v13 ou menos) tem que abrir normal.

Anote: tempo de preparo, se o gole cancelou certo, ícones/tempos no
canto, ghast/aranha/coelho se comportando, qualquer item duplicado ou
sumido no suporte.


## 15. Chefe wither, farol e élitros (teste novo desta rodada)

1. **Esqueleto wither**: na fortaleza infernal (F3 mostra a direção),
   procura o mob alto e escuro com espada de pedra na plataforma.
   Deixa ele te bater: tem que aplicar **murcha** (ícone escuro no
   canto, vida caindo 1 a cada 2 s — e ela pode matar, diferente do
   veneno). Mata alguns: osso e carvão são comuns, **crânio é raro
   (2,5%)** — para testar rápido, a paleta do criativo (tecla **V** até a
   página **chefe wither/farol**) tem areia de almas e crânio para
   colocar com slot vazio.
2. **Invocar**: longe da base (ele explode), monta o **T de areia de
   almas** — fileira de 3, 1 embaixo do meio — e coloca **3 crânios**
   em cima da fileira. O último crânio invoca: chefe carregando
   invencível por ~3,5 s pulsando, **barra CHEFE WITHER** no topo,
   explosão ao terminar de carregar. Confere que no **pacífico** ele
   não quebra bloco nem ataca, e que invocar outro com um vivo só
   avisa e mantém o T.
3. **Luta**: ele voa atrás de você (e de aldeão/golem se tiver um
   perto), atira **crânio explosivo** (dano + murcha + quebra bloco
   em raio pequeno) e bate no contato. Abaixo de **meia vida**, joga
   poção arremessável de dano nele: tem que **ignorar** (resistência
   a projétil; ainda não há arco). Mata: dropa **estrela do vazio** e
   XP. Anota FPS durante a luta e se ele atravessa parede/chão ou
   fica preso.
4. **Farol**: crafta com vidro em volta, estrela no meio, 3 obsidianas
   embaixo. Monta pirâmide de blocos de ferro (9 barras = bloco):
   **3×3** embaixo já acende nível 1 com **feixe vertical**; completa
   **5×5/7×7/9×9** e confere o feixe de longe e o alcance maior.
   Clica sem pagamento (mostra estado), depois com **barra de ferro
   na mão** clicando para girar: velocidade → pressa → resistência →
   força → regeneração (conforme o nível; no 4 aparecem efeito II e
   +regeneração). Sai do alcance: o efeito tem que acabar; volta:
   reaplica. Tampa o céu acima com um bloco: farol apaga.
5. **Élitros**: na dimensão final, voa/ponte até uma **ilha externa**
   (longe do centro, com coro) e procura o **baú no pedestal no
   centro da ilha**: élitros + 8 foguetes + fruta do coro + diamantes,
   uma vez só. Vista os élitros (botão direito na mão), pula de um
   lugar alto e **aperta Espaço no ar** para abrir as asas: plana na
   direção do olhar, mergulhar acelera, olhar para cima afunda.
   **Foguete de papel no botão direito** planando tem que dar empurrão
   e ganhar altura (crafta papel + pólvora = 3). Pousa: sem dano se
   vier planando devagar. Confere a durabilidade gastando ~1/s.
6. **Save**: com chefe vivo, farol com efeito escolhido e élitros
   vestidos, salva (**F5**), carrega (**F9**) e confere chefe/farol/
   efeito/élitros no lugar. Viaja de dimensão e volta: chefe e farol
   de cada dimensão ficam separados. Save antigo (v14 ou menos) tem
   que abrir normal.

Anote: FPS na luta e planando, feixe visível de que distância, algum
modelo estranho (chefe de três cabeças, esqueleto, crânio voando),
planar travando em parede, farol aplicando fora do alcance ou não
aplicando dentro.

## 16. Interface nova: fonte e menus (teste novo desta rodada)

Depois da sua foto das Configurações (título sobre a ajuda, rótulo
sobre o valor), a fonte e o layout dos menus foram refeitos:

1. Abra **Configurações** e compare com a foto anterior: título
   **CONFIGURAÇÕES** com acento, ajuda em linha separada embaixo,
   cada linha com rótulo à esquerda e valor à direita sem encostar
   (principalmente **MÚSICA < DESLIGADA >**, **VOLUME DA MÚSICA**,
   **SENSIBILIDADE**, **CAMPO DE VISÃO** e **DIFICULDADE**).
2. Passe pelas outras telas: título, **Seus Mundos**, **Novo Mundo**,
   pausa (**Esc**) e, se der, a tela de morte. Algum texto cortado,
   sobreposto ou miúdo demais?
3. Redimensione a janela (menor e maior, se der) e confira se os
   menus continuam cabendo sem sobrepor.
4. Dentro do jogo, abra inventário/baú/fornalha e, se tiver, terminal
   digital e comércio com aldeão: os textos longos têm que caber no
   painel, encolhendo em vez de vazar.
5. Manda uma **foto nova das Configurações** para eu comparar com a
   anterior — é o que confirma a correção no seu PC.

## 17. Reforma visual e animações (teste novo desta rodada)

Depois do seu feedback ("textura feia e simples, sem animação",
"quero bem detalhado", itens/HUD/vida/fome ruins), o visual foi
refeito: texturas 64×64 com variantes, céu com sol/nuvens, sombra
forte, mão/item na tela, partículas, mobs animados e HUD novo.
O preset **Bonito** foi recalibrado depois (raio 6, sombra 1280/64 — ver passo 20); na época subiu (raio 7, sombra 1536) usando a folga dos
seus 147–180 FPS. Confira e fotografe:

1. **Mesma vista da floresta da foto anterior**: grama sem neon,
   folhas com furos/variação, casca no tronco, **sombra visível sob
   as árvores**, céu com gradiente/sol/nuvens. Foto para comparar.
2. **F3 no Bonito** nessa vista: FPS e tempo de frame (meta: acima
   de ~120). Se der, repete no **Leve** e no **Ultra** (tecla P).
3. **Mão/item**: anda olhando a mão balançar, quebra um bloco até o
   fim (rachadura crescendo + partículas), coloca bloco, troca de
   slot na hotbar. O golpe vai na direção certa?
4. **Inventário e hotbar** com itens variados (ferramenta, comida,
   bloco de grama, poção, armadura): ícones legíveis? Corações,
   coxinhas, barra de XP e mira aprovados? Foto.
5. **Mobs**: porco/ovelha andando (pernas em diagonal), zumbi de
   braços esticados, aldeão/golem se achar. Item dropado girando.
6. **Água e vento**: beira de lago (água se mexendo, brilho do sol),
   folhas/grama balançando leve. Se der, pôr do sol e noite
   (lua/estrelas).
7. Algo feio, tremendo, atravessando parede ou sombra com listras?
   Foto do problema vale mais que descrição.

## 18. Mundo de volta + texturas 16-bit + itens 3D (teste novo desta rodada)

Depois do seu vídeo ("não ta renderizando nada", faixa de lava no
topo ao olhar para baixo), achei a causa: a mão/item novo estava
sobrescrevendo a câmera do mundo inteiro. Corrigido com buffer
próprio. Junto entraram texturas em estilo 16-bit (paleta mais rica,
gradientes com dithering, menos ruído chapado) e itens com volume
3D no inventário/hotbar. Confira:

1. **O mundo aparece**: entra no mundo, olha para baixo, para cima e
   gira. O terreno tem que estar lá o tempo todo, **sem a faixa de
   lava/minérios no topo**. Se a faixa voltar, vídeo de novo.
2. **Mão/item na tela** no canto inferior direito, balançando ao
   andar e golpeando ao quebrar — com o mundo atrás normal.
3. **Textura 16-bit**: grama, terra, pedra, tronco e folhas de
   perto. Está mais rica/suave, menos "8 bits"? Foto da mesma vista
   da floresta.
4. **Itens 3D**: inventário e hotbar com bloco de grama, picareta,
   comida e poção — bloco isométrico com sombra, ferramenta com
   espessura. Foto.
5. **F3 no Bonito**: FPS continua acima de ~120?

## 19. Texturas do seu Minecraft com o `textures.zip` (teste novo desta rodada)

Agora o jogo aceita direto o **`textures.zip`** que você enviou
(`textures/block/…`, `textures/item/…` na raiz do zip), sem
nenhuma textura de terceiros vir embutida nele e sem precisar
renomear para `.jar`. Para testar:

1. Baixa o executável novo **`jogo-voxel-david-v-texturas.exe`**
   (**12.963.792 bytes**; o anterior tinha 12.775.184 bytes — se
   for esse tamanho, você pegou o arquivo velho).
2. Coloca o **`textures.zip`** que você já tem na **mesma pasta**
   desse executável, sem extrair.
3. Abre o jogo e confere:
   - **Mundo**: grama (topo verde tingido, lateral com a
     franjinha), terra, pedra, tronco, folhas verdes com furinhos,
     areia, vidro transparente, minérios, água azul e lava com a
     cara do teu Minecraft.
   - **Hotbar/inventário**: picareta, espada, maçã, pão, poção e
     blocos com o ícone/textura do pacote (bloco vira a textura
     plana, não mais o cubinho isométrico).
   - **HUD**: corações, coxinhas de fome, bolhas de ar (embaixo
     d'água) e barra de XP com os sprites do pacote.
   - **Máquinas tech/cinética, baú e ícone da cama continuam com
     o desenho nosso** — isso é esperado, não é bug.
4. No `jogo.log` tem que aparecer a linha
   `texturas externas: ...textures.zip carregado: 207/207 tiles,
   201/202 icones de item, HUD [...]`. Se algo ficar cinza ou
   faltando, me manda essa linha + foto.
5. **Foto/F3 no preset Bonito** da mesma vista de sempre, para
   comparar visual e FPS com o pacote ligado.
6. Para voltar ao visual nosso: apaga/renomeia o `textures.zip`
   e abre de novo — tem que voltar tudo ao procedural, sem erro.

## 20. Correção das fotos: cacto, plantas, vila e FPS (teste novo desta rodada)

Nas suas fotos de 14:05 o cacto estava oco, arbusto/grama alta
quadriculados, faixa de vidro na tela, telhado da vila flutuando,
aldeão com grade verde/amarela e FPS em 100 no Bonito. Tudo corrigido:

1. **Deserto**: cacto fechado e sólido (empilhado sem prateleira
   interna), arbusto seco ramificado e legível de perto e de longe.
2. **Grama alta/flores/cana**: tufo com volume, sem riscos nem
   quadriculado; vidro com moldura e centro quase invisível, sem
   faixa atravessando a tela.
3. **Vila**: telhado em quadril alinhado e apoiado, aldeão com roupa
   e chapéu da profissão (sem grade), caminho sem fosso, poço e
   lamparinas com acabamento, tocha na mão como tocha (não cubo).
4. **Árvores** com copa arredondada e volumosa (mundo novo mostra
   melhor; chunk já explorado mantém a árvore antiga).
5. **FPS**: Bonito recalibrado (raio 6, sombra 1280/64, céu só onde
   aparece, sombra mais barata). Aperta **F3 no mesmo lugar das
   fotos** e me manda o FPS — a meta é voltar para cima de 120.
6. Com o `textures.zip` ao lado do executável, confere também se
   cacto/planta/vidro com textura do seu Minecraft ficam certos.


## 21. TechCraft: menu novo, HUD corrigido, animais com textura e FPS (teste desta rodada)

O jogo agora se chama **TechCraft**. Usa o executável novo
**`techcraft-v-fps.exe`** (ignora/apaga os `jogo-voxel-david*.exe`
antigos). Seus mundos, configurações e o `jogo.log` continuam nos
mesmos lugares — renomear não apaga save nenhum. Deixa o
`textures.zip` (sem extrair) ao lado do executável novo.

1. **Menu principal**: abre o jogo e manda **foto do menu** — título
   TECHCRAFT grande sobre o panorama do mundo, botões JOGAR / NOVO
   MUNDO / CONFIGURAÇÕES / SAIR e rodapé "TechCraft v-fps". Confere
   se os botões respondem ao mouse e às setas + Enter.
2. **HUD**: entra no mundo e olha a parte de baixo da tela — corações
   pequenos à esquerda, coxinhas à direita, número do nível no meio,
   sem nada sobreposto nem gigante.
3. **Animal de perto**: chega perto de um porco, ovelha ou coelho e
   manda foto — agora eles usam a textura de entidade do seu pacote
   (aranha, ghast, zumbi e os outros também).
4. **F3 no Ultra**: volta no **mesmo lugar da foto das 15:05**
   (sobre a floresta, preset **Ultra**, raio 8), espera uns 10
   segundos parado e manda foto do **F3** — ele agora mostra também
   as linhas `SOMBRA ...` e `CPU UPD/STR/HUD/DRW`, que dizem onde o
   tempo do frame está indo.
5. **F3 no Bonito**: troca para o preset **Bonito** no mesmo lugar,
   espera uns 10 segundos e manda outra foto do F3, para comparar
   com os 147 de antes.
6. No `jogo.log`, a linha de texturas agora deve dizer
   `227/227 tiles, 201/202 icones de item`. Se algum animal ficar
   cinza/errado ou o menu/HUD quebrar, manda foto + essa linha.

## 22. TechCraft v-modelos: animais com proporções corrigidas (teste desta rodada)

Feedback da rodada anterior: FPS voltou para **180 cravado** e o
menu ficou bom, mas os animais estavam deformados (ovelha engolida
pela lã, coelho de orelhas gigantes). Usa o executável novo
**`techcraft-v-modelos.exe`** (rodapé do menu: "TechCraft
v-modelos"; ignora/apaga o `techcraft-v-fps.exe` e os mais antigos).
Deixa o `textures.zip` (sem extrair) ao lado do executável novo;
mundos e configurações continuam nos mesmos lugares.

1. **Ovelha de frente e de lado**: chega perto de uma ovelha e manda
   duas fotos — a cabeça de pele tem que aparecer projetada para a
   frente, com a lã como camada sobre o corpo (não um cubo gigante
   engolindo a cabeça) e pernas finas.
2. **Coelho de frente e de lado**: foto de um coelho — ele tem que
   ser pequeno (meio bloco de corpo), com orelhas finas e
   proporcionais, focinho e rabinho legíveis.
3. **Qualquer outro mob que encontrar** (porco, zumbi, aldeão,
   aranha...): foto de perto se algo parecer deformado.
4. **F3 rápido** no mesmo lugar de sempre, só para confirmar que
   continua nos **180 FPS**.
5. No `jogo.log`, a linha de texturas agora deve dizer
   `228/228 tiles, 201/202 icones de item` (entrou o tile de pele
   da ovelha).

## 23. TechCraft v-modelos2: modelos estilo vanilla de verdade (teste desta rodada)

Feedback da v-modelos: os bonecos ainda estavam bugados (porco com
cabeça fundida no corpo e olhos baixos, ovelha de lã enorme e
pernas-pilar, zumbi de braços abertos para os lados). Resposta à
pergunta "não tem como pegar os modelos prontos do Java?": modelo
de entidade do Java **não é arquivo** no `.jar` (bloco/item são
JSON; entidade é código de caixas com dimensões, pivôs e offsets
de textura). Então implementamos o mesmo sistema com código nosso:
cada parte é uma caixa nas medidas clássicas amostrando o
retângulo exato dela na folha `entity/...` do teu `textures.zip`
(antes cada face esticava um recorte inteiro — era isso que
deformava os rostos). Usa o executável novo
**`techcraft-v-modelos2.exe`** (rodapé: "TechCraft v-modelos2";
ignora/apaga os anteriores), com o `textures.zip` ao lado como
sempre. Sem o zip, os mesmos modelos usam folha procedural nossa.

1. **Fotos de frente e de lado**: ovelha, porco, coelho e zumbi.
   Tem que estar: porco com cabeça separada, focinho saliente e
   olhos no lugar; ovelha com lã como camada, cabeça de pele
   projetada e pernas finas; coelho pequeno com rosto legível;
   zumbi de **braços esticados para a frente**.
2. **Outros mobs** que encontrar (aldeão de profissão, golem,
   enderman, aranha, blaze, ghast, esqueleto wither): foto se
   algo parecer deformado. Dragão e wither-chefe ainda são os
   modelos anteriores (próxima etapa).
3. **F3 rápido**: confirmar os **180 FPS** de sempre.
4. No `jogo.log`, a linha de texturas agora termina com
   `17/17 folhas de entidade`.

## 24. Teclas novas e tela cheia (teste desta rodada)

1. **Shift corre, Ctrl agacha**: andando, segura **Shift** — tem que
   correr (gasta fome). Segura **Ctrl** no chão — tem que andar bem
   devagar; voando no criativo (**G** + **F**), **Ctrl** desce.
   Shift-clique no inventário/baú e **Shift+Q** continuam como antes.
2. **Ctrl+botão direito força bloco**: mirando num baú/bancada/aldeão
   com bloco na mão, botão direito abre a tela/comércio; com **Ctrl**
   apertado, coloca o bloco encostado. No conduíte, **Ctrl+botão
   direito** define o filtro da face.
3. **F11 tela cheia**: aperta **F11** no menu e jogando — entra em
   tela cheia sem borda e sai de volta para a janela, com o mouse
   continuando capturado jogando e o HUD/menu sem deformar. Se
   travar, piscar muito ou o mouse soltar, me conta (isso só o seu
   Windows confirma; aqui foi só teste automatizado + compilação).
4. **Opção persiste**: liga **TELA CHEIA** nas Configurações, fecha
   e reabre o jogo — tem que já abrir em tela cheia. Desliga com
   **F11**, fecha e reabre — tem que abrir em janela.

## 25. Sons externos do seu Minecraft (teste desta rodada)

Agora o jogo também lê os **sons da sua instalação**, do mesmo
jeito que as texturas: nada vem embutido, é arquivo seu ao lado
do executável, e o que faltar continua com o som procedural
nosso. Os sons não estão no `.jar` nem no `textures.zip` — eles
ficam na pasta `assets` da instalação, com nome de hash. Para
testar:

1. Copia a pasta **`assets`** inteira da tua instalação
   (normalmente `%appdata%\.minecraft\assets`) para a **mesma
   pasta do executável novo**, sem renomear. Se já tiver uma
   pasta `assets` lá por causa das texturas, é a mesma: pode
   deixar uma só, os dois usos coexistem.
   - Alternativa, se preferir não copiar a pasta toda: extrai a
     árvore de sons e coloca como `sons-minecraft.zip`, pasta
     `sons-minecraft/`, `sounds.zip` ou pasta `sounds/` (dentro
     tem que ter `sounds/dig/stone1.ogg` etc.).
2. Abre o jogo e confere no **`jogo.log`** a linha
   `sons externos: ...assets (indice XX.json) carregado: N
   arquivos .ogg indexados, X/49 eventos cobertos, chuva
   externa; resto procedural`. Se disser "nenhum ... ao lado do
   executavel", a pasta não ficou no lugar certo — me manda a
   linha.
3. **Ouve**: quebra e coloca pedra, madeira, terra/grama, vidro;
   anda sobre grama, pedra e madeira; abre porta e baú; come
   algo; coleta XP; clica nos menus. Tem que soar como o teu
   Minecraft, com variação entre um toque e outro.
4. Se chover, a chuva também vem do pacote; trovão na
   tempestade idem. Passarinho/grilo, zumbido de máquina e a
   música (**N**) continuam os nossos — esperado, não é bug.
5. **M** (mudo) e **[**/**]** (volume) têm que continuar
   mandando nos sons externos também.
6. Para voltar ao som nosso: apaga/renomeia a pasta `assets`
   (ou os arquivos de sons) e abre de novo — tem que voltar tudo
   ao procedural, sem erro. Não redistribui a pasta `assets`
   junto com o jogo: é da tua instalação, para uso teu.

## 26. Atualizador automático + arquivos do teu Minecraft (teste desta rodada)

1. **Atualizador**: esta é a primeira versão com atualizador
   embutido. Ao abrir, ele consulta em fundo a release mais
   recente do teu GitHub (`DavidSantos-44/techcraft`). Como ainda
   não há release publicada, nada aparece — esperado. Quando
   publicarmos a primeira release e sair uma versão mais nova,
   aparece o botão **ATUALIZAR PARA ...** na tela inicial:
   clicando, baixa com progresso, confere o hash, troca só o
   executável (mundos/config/`textures.zip`/sons intactos, backup
   `techcraft-backup.exe` ao lado) e reabre sozinho. Para
   desligar: arquivo `atualizador.txt` ao lado do exe com `off`.
   Publicar a primeira release é o passo manual que falta (o
   binário sobe pela web/`gh` logado; ver `ATUALIZADOR.md`).
2. **Nomes oficiais (lang)**: se colocares ao lado do exe o jar
   renomeado `texturas-minecraft.jar` (ou os zips `assets.zip` +
   zip de `data/` que já mandaste, e a pasta `assets` da
   instalação para o pt_br), o jogo assa na abertura os nomes
   oficiais e as receitas vanilla convertidas (conferir no
   `jogo.log` a linha `dados vanilla: ...`). Nomes de item em
   telas/mensagens passam a ser os oficiais com acento; sem
   arquivo, ficam os nossos. Receitas convertidas ainda não
   substituem as nossas no crafting (próxima etapa); a auditoria
   completa está em `AUDITORIA-ARQUIVOS-VANILLA.md`.

## 27. TechCraft v-telas-chefes: telas no estilo novo + dragão/wither em caixas

Usa o executável novo **`techcraft-v-telas-chefes.exe`** (rodapé das
telas: "TechCraft v-telas-chefes"; apaga/ignora os anteriores).
Coloca ele na mesma pasta dos teus arquivos (`textures.zip`, pasta
`assets`, `mundos/`), como sempre.

1. **Telas**: abre e passa por **JOGAR** (lista de mundos),
   **NOVO MUNDO** (criar), **CONFIGURAÇÕES**, pausa (Esc), morte e
   carregamento — todas no mesmo estilo do menu principal (botões
   com bevel/dourado no selecionado, rodapé com a versão). Confere
   que nome e detalhe de cada mundo não se sobrepõem, que os
   botões desabilitados dá para ler e que teclado/mouse continuam
   iguais (setas, Enter, Tab, Del, clique). Abre também o
   inventário (E) e o comércio com um aldeão: painel no mesmo
   estilo azul-noite/dourado.
2. **Chefes**: com o `textures.zip` ao lado, o dragão do vazio
   (dimensão final) e o chefe wither (monta o T de areia de almas
   + 3 crânios) agora são modelos de caixas estilo vanilla com a
   textura das folhas do teu pacote: dragão com pescoço/cauda
   segmentados, mandíbula abrindo e asas membranosas batendo;
   wither com 3 cabeças (laterais olhando para os lados),
   costelas e coluna balançando, armadura dourada abaixo de meia
   vida. Sem o zip, os dois caem para o desenho procedural nosso
   no mesmo layout. Manda foto dos dois de frente/lado se der.
3. **FPS**: F3 rápido no mesmo lugar de sempre — tem que continuar
   nos 180 cravados (nenhum passe novo; chefe é um mob grande).

## 28. TechCraft v-dados: loot/tags/receitas dos teus arquivos vanilla

Usa o executável novo **`techcraft-v-dados.exe`** (rodapé das telas:
"TechCraft v-dados"; ignora o `techcraft-v-telas-chefes.exe` e os
anteriores). Para esta etapa valer, coloca ao lado do exe o jar
renomeado **`texturas-minecraft.jar`** (ou `dados-minecraft.jar` /
`assets.zip` / pasta `assets` / pasta com `data/`, como no passo
26) — é dele que saem loot tables, tags e receitas, lidos uma vez
na abertura. Sem arquivo, tudo continua com as tabelas nossas.

1. **Log de cobertura**: abre o jogo, fecha, e confere no
   `jogo.log` as linhas `dados vanilla:` — com o teu arquivo
   completo deve aparecer algo como loot blocos 159/163, mobs
   9/12, baús 0/5 (fallback nosso), tags 365/365, +28 receitas
   vanilla mescladas e o tempo de bake em ms. Me manda essas
   linhas se os números forem muito diferentes.
2. **Quebrar bloco**: minério de diamante com picareta de ferro
   (1 diamante; com Fortuna pode vir mais; com Toque Suave vem o
   minério), grama sem toque (terra), vidro sem toque (nada),
   cascalho várias vezes (sílex ~10%). Explodir TNT perto de
   blocos agora pode dropar parte deles (decay da tabela).
3. **Matar mob**: porco (1-3 carne crua), blaze morto por ti
   (vara 0-1, não é mais garantida com o arquivo), ovelha (lã +
   carne continuam garantidas — exceção nossa sem tosquia).
4. **Craftar/fundir**: uma receita vanilla nova que entrou na
   mescla, uma receita tech/cinética nossa (intacta) e fundir um
   item novo da lista vanilla (ex.: minério em bloco). Tábuas
   continuam 4 por tronco (nossa vence o conflito).
5. **FPS**: F3 rápido no mesmo lugar de sempre — 180 cravados
   (bake é só na abertura; drop/craft são eventos).

## 29. TechCraft v-modelos-bloco: forma real dos blocos não-cubo

Usa o executável novo **`techcraft-v-modelos-bloco.exe`**
(**18.747.636 bytes**; rodapé das telas: "TechCraft
v-modelos-bloco"; ignora o `techcraft-v-dados.exe`, de 18.626.396
bytes, e os anteriores). Com o teu arquivo ao lado do exe
(**`texturas-minecraft.jar`** renomeado, ou `assets.zip` /
`dados-minecraft.jar` / pasta `assets`, como nos passos 26–28), os
blocos que não são cubo ganham a **forma oficial do modelo**
(models + blockstates lidos uma vez na abertura): escada, laje,
porta, tocha, planta/cultura, fio de redstone com braços, pistão,
bancada, fornalha, estante, mesa de encantamento, bigorna,
composteira, rebolo, atril, suporte de poções, funil, caldeirão,
farol e mais. Sem arquivo, tudo volta à geometria nossa de antes.
Baú e cama continuam na forma nossa (no original são entidade, não
têm modelo de bloco).

1. **Log de cobertura**: abre o jogo, fecha, e confere no
   `jogo.log` a linha `dados vanilla: modelos de bloco 111/111
   convertidos (1007 quads bakeados, 216 arquivos lidos)`. Se vier
   número muito diferente (ou linha de fallback), me manda essas
   linhas.
2. **Colocar e fotografar**: num mundo criativo (ou com os itens),
   coloca lado a lado: escada de madeira e de pedra nas 4 direções,
   laje embaixo e em cima, porta fechada e aberta, tocha e tocha de
   redstone, fio de redstone em cruz e em linha, pistão recolhido/
   estendido com cabeça, bancada, fornalha (frente para o norte),
   estante, mesa de encantamento, bigorna (e danificada),
   composteira, rebolo, atril, suporte de poções, funil, caldeirão
   vazio e com água, farol, terra arada com trigo, cacto, camada de
   neve e caminho de terra. Foto de frente e de cima (3/4) — é a
   foto que confirma forma/UV no teu PC.
3. **Encostar em parede**: escada/laje/bancada encostadas em bloco
   sólido não podem mostrar buraco nem face piscando; fio encostado
   em alavanca/lâmpada ganha braço até eles.
4. **Sem arquivo**: tira o jar/assets da pasta, abre de novo — os
   mesmos blocos voltam à forma nossa, sem erro.
5. **FPS**: F3 no mesmo lugar de sempre, preset Ultra e Bonito —
   tem que continuar nos **180 cravados** (bake é só na abertura;
   o cubo comum continua no caminho rápido).

## 30. TechCraft v-correcoes: rostos, sons, selva, criativo e voo

Usa o executável novo **`techcraft-v-correcoes.exe`**
(**18.813.579 bytes**; rodapé das telas: "TechCraft v-correcoes";
ignora o `techcraft-v-modelos-bloco.exe`, de 18.747.636 bytes, e
os anteriores). É a build de correção dos problemas que você
reportou: frente dos animais sumindo, sons faltando/errados,
árvore de selva fora da selva, inventário criativo sem os itens,
mouse solto ao fechar tela e voo que não ligava no espaço 2x.
Mantém os teus arquivos ao lado do exe como nos passos 26–29
(`textures.zip`/`texturas-minecraft.jar`, pasta `assets` com os
sons), senão os itens 1 e 2 caem no procedural e não provam nada.

1. **Rostos dos animais**: encontra (ou espera aparecer) porco,
   ovelha e coelho e fotografa cada um **de frente e de lado**.
   A frente do corpo/cabeça não pode sumir nem ficar transparente
   (era o winding invertido da face inferior); ovelha com orelhas
   dos lados da cabeça, coelho com rosto e nariz. Se achar aranha
   à noite, os olhos vermelhos têm que aparecer.
2. **Sons**: confere um por um — clique nos botões do menu (UI),
   quebrar **vidro** (som de vidro quebrando, não genérico),
   vozes de **ovelha, coelho e aldeão** (cada um a sua), e
   quebrar/colocar bloco e passos andando. Se algum continuar com
   som procedural/errado, abre o `jogo.log` e me manda as linhas
   que começam com **`sons externos:`** — elas dizem o que ficou
   procedural e por quê.
3. **Selva só na selva**: anda para uma **área nova** (chunk já
   gerado não muda — árvore antiga fora do lugar continua lá) e
   confere que árvore de selva (tronco/copa de selva) só aparece
   dentro da selva de verdade; fora dela, savana/floresta quente
   com as árvores delas. Foto se achar uma de selva isolada fora
   da selva em área nova.
4. **Criativo + mouse**: num mundo criativo, abre o inventário
   (E) — tem que abrir a tela **CRIATIVO** paginada (9×5, 7
   páginas, setas para trocar), com **todos** os itens, incluindo
   os tech (busca "conduite" no campo de busca, ou aperta `/`).
   Pega um stack clicando e outro com **shift-clique** direto pro
   inventário. Fecha a tela (E ou Esc) e **gira a câmera sem
   clicar antes** — o mouse tem que já estar capturado no jogo,
   sem precisar clicar na janela.
5. **Voo**: ainda no criativo, aperta **espaço 2x rápido** para
   voar; voando, **espaço sobe**, **Control desce** e **Shift
   acelera**. **Espaço 2x** de novo pousa (desliga o voo).
6. **FPS**: F3 no mesmo lugar de sempre, preset Ultra e Bonito —
   tem que continuar nos **180 cravados**.

## 31. TechCraft v-visual: mobs, cama/baú e ícones (teste desta rodada)

Build `techcraft-v-visual.exe` (18.859.694 bytes, rodapé do menu
"TechCraft v-visual"), updater versão 7. **Esta é a release que
testa o atualizador**: publique os dois arquivos de `release-v7/`
(`techcraft.exe` + `techcraft-manifest.json`) como release v7 no
GitHub, abra o jogo na v6 e veja se aparece o botão ATUALIZAR;
clique e confira se ele baixa, troca só o exe e reabre já na
v-visual. Se não aparecer, mande foto da tela inicial + linhas do
atualizador no `jogo.log`.

Confira no jogo (foto de cada um ajuda):

1. **Golem e aldeão**: golem com rosto (olhos/nariz), trepadeiras
   verdes, braços grudados no corpo até o chão, sem cara lavada;
   aldeão com nariz, olhos, chapéu da profissão e braços cruzados,
   sem parecer estranho de costas/lado.
2. **Cama e baú**: cama com travesseiro branco e cobertor vermelho
   (lateral de madeira, sem terra); baú com tampa, faixa escura e
   fecho cinza no centro da frente. Na mão também: cama/baú
   segurados viram miniatura do modelo.
3. **Criativo (E) páginas 1–2**: blocos como cubo 3D (grama com
   topo verde), baú e cama com ícone próprio, máquinas/placas/
   conduítes com desenho legível ao lado dos lingotes/gemas.
4. **Nome no hover**: "Placa de cobre" com maiúscula; itens
   vanilla com nome oficial pt-BR acentuado (com a pasta `assets`
   ao lado do exe).
5. **F3**: FPS cravado no teu preset de sempre.

## 32. TechCraft v-geografia (v8): mundo com geografia de verdade

1. **Atualização**: abre o jogo e espera na tela inicial — o botão
   dourado **ATUALIZAR PARA V-GEOGRAFIA** tem que aparecer no topo
   dos botões sem entrar em mundo nenhum. Clica, espera baixar e
   reabrir sozinho. Rodapé: `TechCraft v-geografia`.
2. **Mundo antigo**: abre teu mundo de sempre. Ele tem que estar
   inteiro (casa, baús, máquinas) — por baixo dele agora existe
   subsolo novo. Na pasta do mundo aparece um `.bak` (cópia do
   save antigo, segurança). Cava para baixo da tua base: tem que
   descer muito (bedrock só no Y -64 do F3), com ardósia abaixo
   do Y 0.
3. **Mundo novo**: cria um mundo novo e anda. Procura: rio nascendo
   em morro/montanha e descendo até o mar (segue ele!), afluente
   juntando, meandro na planície, cachoeira onde o terreno quebra,
   lago, foz com delta/estuário, praia e mar fundo, montanha com
   neve no pico, caverna com entrada na encosta.
4. **F3**: Y exibido estilo vanilla (mar = 63, bedrock = -64),
   bioma RIO/LAGO/MONTANHAS quando estiver neles, FPS no Bonito.
   Foto do F3 + foto de um rio inteiro (da nascente ou da foz) é o
   que eu mais preciso.

## 33. TechCraft v-icones (v9): ícones próprios + item na mão

Build `techcraft-v-icones.exe` (rodapé do menu "TechCraft
v-icones", updater versão 9). **Não publicada ainda**: aguarda tua
aprovação para virar release v9 — testa pelo exe direto, com teus
arquivos ao lado como sempre (`textures.zip`, pasta `assets`).

1. **Criativo (E)**: procura os itens próprios ao lado dos vanilla
   — engrenagem/eixo/correia/roda d'água/manivela, placas, fio de
   cobre (bobina), conduítes/cabos, circuito, células, pós e as
   máquinas (gerador, bateria, triturador, controlador, terminal,
   motor...). Máquina tem que parecer **miniatura 3D do bloco**
   (frente com o mecanismo, topo e lateral), não desenho chapado;
   cada uma com mecanismo diferente. Foto de uma página cheia.
2. **Item na mão**: segura picareta/espada (diagonal, com
   espessura seguindo o desenho — nada de caixa esticada), tocha,
   engrenagem e correia (o furo/anel tem que aparecer), um bloco
   (miniatura) e uma máquina. Gira a câmera e encosta numa parede:
   o item não pode atravessar a parede nem invadir a mira.
3. **Sem pacote** (renomeia o `textures.zip` por um minuto): os
   mesmos itens com desenho procedural — tocha com chama, nada de
   moeda/amuleto genérico na mão.
4. **F3**: FPS cravado no teu preset de sempre (180 no Bonito).

Se algo sair deformado/espelhado/gigante, foto + o nome do item.
Diagnóstico opcional: abrir com `TECHCRAFT_UV_DEBUG=1` troca o
sprite da mão por uma textura de teste colorida assimétrica —
foto dela mostra na hora se há espelhamento/esticamento.

## 34. TechCraft v-ecossistema (v10): ecossistema atrás de chave

Build `techcraft-v-ecossistema.exe` (rodapé do menu "TechCraft
v-ecossistema", updater versão 10). **Não publicada ainda**: aguarda
tua aprovação para virar release v10 — testa pelo exe direto, com
teus arquivos ao lado como sempre (`textures.zip`, pasta `assets`).

O ecossistema nasce **desligado**: abrindo pelo `jogar-exe.bat` de
sempre, o jogo se comporta como a v9 (F3 mostra `ECO OFF`). Para
ligar, abre pelo **`jogar-ecossistema.bat`** (ele define
`TECHCRAFT_ECOSSISTEMA=1` só para aquela abertura) ou, no PowerShell,
`$env:TECHCRAFT_ECOSSISTEMA=1; .\techcraft-v-ecossistema.exe`.

1. **F3 com a chave ligada**: tem que aparecer a linha
   `ECO ON DIA ... REG x,y OV.. PO.. CO.. GA.. VA.. LO.. RA.. MAT..
   BIO..%` — populações da região 512×512 onde você está (ovelha,
   porco, coelho, galinha, vaca, lobo, raposa), quantos estão
   materializados na tela (MAT) e a biomassa da região. Foto do F3.
2. **Manada**: anda pelo mundo (planície/floresta) até achar grupo de
   ovelhas/porcos/coelhos pastando juntos — agora eles vêm da
   população regional, não nascem do nada perto de você, então pode
   demorar mais para achar do que na v9. Galinha/vaca/lobo/raposa
   ainda **não aparecem** (sem modelo no jogo): contam no F3 e na
   ecologia, só não têm corpo nesta etapa.
3. **Caça com conta**: mata algumas ovelhas de uma manada, salva
   (F5), fecha e reabre com a chave ligada — a contagem OV da região
   no F3 tem que continuar menor (não repõe sozinho). Se matar
   todas, a espécie some da região até imigrar de uma vizinha.
4. **Mundo antigo**: abre teu mundo de sempre com a chave ligada.
   Ele tem que abrir inteiro; ao salvar, aparece um `.bak` ao lado
   do save (cópia do formato anterior, segurança) e o save passa a
   guardar o ecossistema. Abrindo depois **sem** a chave, o mundo
   continua abrindo normal e o estado do ecossistema não é apagado.
5. **Dia virando**: dorme numa cama ou espera o dia virar e olha o
   `jogo.log`: tem que ter linha `ecossistema dia N: +X nascimentos,
   Y mortes (Z predacao, W jogador), M migracoes`.
6. **FPS**: F3 no teu preset de sempre — 180 cravados, inclusive no
   momento em que o dia vira (o passo ecológico roda fora da thread
   principal).

Se algo sair estranho (animal dentro de parede/água, manada gigante
travando, contagem zerando do nada), foto do F3 + o `jogo.log`.

## 35. TechCraft v-ambience (v11): clima regional e imersão

Abre o `techcraft-v-ambience.exe` (rodapé "TechCraft v-ambience") e
confere, nesta ordem:

1. **F3 clima**: a linha `CLIMA ...` agora mostra temperatura, vento
   e neblina do campo ambiental. Andando bastante (ou voando no
   criativo), o tempo muda por região: pode estar chovendo num vale
   e limpo a algumas centenas de blocos — frente móvel, não sorteio
   global. Deserto continua seco; pico frio neva, vale chove, e perto
   de 0 °C mistura os dois.
2. **Chuva com abrigo**: na chuva, entra debaixo de um beiral/telhado:
   as gotas param na cobertura (não atravessam), o som vira chuva no
   teto (grave) em vez de chuva direta, e o vento abafa. Dentro de
   casa abafa mais; em caverna, silêncio. Sem corte seco ao entrar e
   sair — a mistura é contínua.
3. **Vento**: vegetação balança mais quando o vento do F3 está forte;
   nuvens derivam na direção do vento; chuva inclina.
4. **Neblina de vale**: de manhã cedo ou depois de chuva, vale baixo
   enche de neblina e o pico continua limpo olhando de cima.
5. **Noite**: lua com fase (muda ao longo dos dias), estrelas fixas
   sem cintilar, Via Láctea discreta, vaga-lumes em floresta úmida.
   Entardecer com horizonte quente e sombra fria, como antes.
6. **Partículas**: folhas caindo na floresta com vento, pólen de dia,
   poeira no seco, respingos na chuva — teto fixo, sem travar.
7. **FPS**: F3 no preset de sempre — 180 cravados, inclusive na
   chuva com neblina.

Se algo sair estranho (chuva atravessando telhado, neblina cobrindo
pico, som estourando), foto do F3 + o `jogo.log`.

## 36. TechCraft v-blocos (v12): cerca, muro, portão, alçapão, lanterna e trilho

Abre o `techcraft-v-blocos.exe` (rodapé "TechCraft v-blocos") e
confere, nesta ordem:

1. **Criativo**: busca "cerca", "muro", "portao", "alcapao",
   "lanterna" e "trilho" na grade criativa — os seis aparecem com
   ícone (do teu pacote, se estiver ao lado do exe).
2. **Cerca e muro**: coloca uma fileira de cercas e outra de muros,
   com canto: os braços ligam sozinhos entre si, no portão e na
   parede de bloco sólido. Tenta pular por cima da cerca/muro: não
   dá (colisão de 1,5, igual ao Minecraft) — nem os animais pulam.
3. **Portão**: coloca o portão no meio da cerca (ele nasce virado
   para onde você olha), botão direito abre e fecha; aberto você
   passa, fechado barra igual à cerca. Agachado (Control) +
   botão direito coloca bloco encostado sem abrir.
4. **Alçapão**: coloca no topo de um bloco (metade de baixo),
   embaixo de um bloco (metade de cima) e na lateral; botão
   direito abre (painel em pé) e fecha. Fechado dá para andar por
   cima como laje fina.
5. **Lanterna**: coloca em pé no chão e sobre uma cerca; clicando
   na parte de baixo de um bloco ela pendura. De noite ela ilumina
   mais que a tocha (luz 15). Quebrar o apoio derruba a lanterna
   como item.
6. **Trilho**: coloca uma fileira e faz um L: a curva dobra
   sozinha; trilho não tem colisão (anda por cima) e cai se
   quebrar o chão embaixo. (Sem carrinho ainda — trilho é
   construção por enquanto.)
7. **Receitas na bancada**: cerca (tábua/graveto/tábua ×2 = 3),
   portão (graveto/tábua/graveto ×2 = 1), alçapão (6 tábuas = 2),
   muro (6 pedregulhos = 6), lanterna (8 pepitas de ferro ao
   redor da tocha; barra de ferro desfaz em 9 pepitas) e trilho
   (ferro/graveto/ferro em colunas = 16).
8. **FPS**: F3 no preset de sempre — 180 cravados, inclusive
   olhando para uma fileira longa de cercas/muros/trilhos.

Se algo sair estranho (braço de cerca faltando, portão virado,
lanterna sem luz), foto do F3 + o `jogo.log`.

## 37. TechCraft v-vilas (v13): vilas e estruturas mais ricas

Abre o `techcraft-v-vilas.exe` (rodapé "TechCraft v-vilas") num
mundo novo ou área nova (vila já gerada não muda) e confere, nesta
ordem. O F3 mostra a vila mais perto (centro/distância) para achar:

1. **Praça e poço**: poço com anel de muro, água dentro, lanterna
   pendurada no telhadinho; bancos virados para o poço; postes de
   lanterna nos cantos da praça e a meio caminho de cada rua.
2. **Casas variadas**: ferreiro com casa larga, chaminé, fornalha e
   bigorna fora; bibliotecário com casa alta e estantes; fazendeiro
   com varanda e composteira; clérigo com caldeirão e jardim murado.
   Lanterna ao lado de cada porta. No deserto a vila é de arenito
   com telhado plano; na taiga nevada, pinheiro com neve no telhado;
   savana/selva mudam o tronco.
3. **Plantação cercada**: cerca em volta com um portão só (botão
   direito abre), canal de irrigação no meio com passarelas de
   alçapão, lanternas nos cantos, baú de colheita com saque.
4. **Curral**: cerca com portão, cocho de água, abrigo de lajes com
   lanterna pendurada. Animal dentro não pula a cerca.
5. **Mercado**: barraca com toldo de lã, balcão de alçapões, baú
   com saque e lanterna pendurada.
6. **Rotina**: de dia o fazendeiro visita a plantação; ao
   entardecer os aldeões se reúnem na praça; de noite voltam para
   a cama. Comércio igual ao de antes.
7. **FPS**: F3 no preset de sempre — 180 cravados na vila, inclusive
   de noite com todas as lanternas acesas.

Se algo sair estranho (vila em rio/montanha, cerca aberta, casa
flutuando), foto do F3 + o `jogo.log`.

## 38. TechCraft v-correcoes2 (v14): correções do seu teste da v12

Atualiza pelo botão dourado (rodapé "TechCraft v-correcoes2") e
confere, de preferência num mundo novo (chunk já gerado não muda):

1. **Terreno**: sem buraco retangular nem parede vertical na borda
   de rio/lago; vila em lugar plano, não em fenda.
2. **Rio**: água contida no canal, descendo em degraus, sem cubo
   flutuando; lago sem xadrez de luz.
3. **Minério**: parede de caverna sem concentração absurda.
4. **Mão**: espada íngreme no canto inferior direito, sem ocupar a
   tela; bloco na mão menor, sem encostar na borda.
5. **Golem**: rosto e corpo legíveis, sem deformação.
6. **Folhas**: só caem sob copa de árvore; voando alto, nenhuma.
7. **FPS**: foto do F3 no preset de sempre.

Se algo continuar errado, foto do lugar + F3 e o `jogo.log`.

## Se der erro, travamento ou crash

**Se o jogo fechar sozinho, me manda o arquivo `jogo.log`** — ele fica
na mesma pasta do `jogo-voxel-david.exe` (é criado a cada abertura, com
as etapas de inicialização, a GPU/backend escolhido e o erro exato se
fechar). Anexa ele aqui na conversa do mesmo jeito que mandou a foto do
terminal. Se a janela preta mostrar um erro e esperar você apertar
Enter, foto dela também ajuda, mas o `jogo.log` é o principal.

Me manda, nesta ordem:

1. **O arquivo `jogo.log`** da pasta do executável.
2. **O que você estava fazendo** quando aconteceu (abrindo, andando,
   apertando P/F3/F5, colocando máquina...).
3. **FPS e preset** do F3 na hora, se deu para ver.
4. Se travou sem fechar: quanto tempo ficou travado e se voltou
   sozinho ou precisou fechar na mão.

Não precisa diagnosticar nada — o `jogo.log` + o que estava fazendo
já destrava a correção aqui.

> Correção de 2026-12-12: a primeira abertura no seu PC fechava em ~2 s
> com janela branca porque o sampler do atlas pedia anisotropia 4 com
> filtro Nearest (combinação inválida no wgpu). Agora a anisotropia do
> atlas é 1 em todos os presets (textura pixelada nítida) e há teste
> automático travando isso. Se ainda fechar, o `jogo.log` mostra onde.

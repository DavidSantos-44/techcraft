# Gatos: política isolada de geração

Referências: [Minecraft Java 1.21.1, manifesto oficial](https://piston-meta.mojang.com/v1/packages/4716ef683133d703f02d4be1a8cea470c3b60808/1.21.1.json) e [Village & Pillage no Java](https://www.minecraft.net/pt-br/article/village---pillage-out-java-).
Os arquivos Mojang foram consultados temporariamente. Não entram no jogo, no repositório ou nos pacotes.

## O que a política verifica

- A primeira tentativa acontece no primeiro tick elegível; depois, a cada 1.200 ticks elegíveis. Desativar passivos ou `doMobSpawning` congela a contagem. Sem jogador, a tentativa é consumida, sem sorteio de posição.
- Cada eixo horizontal recebe magnitude de 8 a 31 e sinal próprio. Y continua igual ao do jogador. A área horizontal de margem 10 precisa estar carregada antes de consultar o apoio.
- Perto de vila (distância 2 em seções segundo a consulta de POI do Java), são necessários pelo menos 5 lares **ocupados** dentro de 48 blocos e menos de 5 gatos na caixa do bloco expandida em 48 na horizontal e 8 na vertical.
- Fora da vila, uma peça de cabana válida admite apenas um gato na caixa com margens horizontal 16 e vertical 8. Se a cota da vila falhar, não consulta a cabana como segunda opção.

`cargo test --locked --lib cat_spawn_` verifica as bordas, a ordem das consultas e a ausência de geração nessa camada. O adaptador de lares cruza a atribuição persistida do aldeão vivo com as duas metades orientadas da cama em chunks ativos, conta cada cabeça uma vez e ignora camas vazias ou quebradas. A bancada passa de quatro para cinco lares com blocos e aldeões reais, e também reabre o save existente. A consulta das seções de vila, as restrições de terreno e a entidade gato ainda não estão ligadas ao jogo. As vilas normais de quatro casas não foram alteradas.

## Próximas integrações a validar

- A comida de domesticação contém bacalhau cru e salmão cru. O peixe é consumido por tentativa conforme o modo de jogo; sucesso em 1 de 3 sorteios dá dono e ordem de sentar. Em TechCraft falta salmão, e variante/dono/ordem precisam ser preservados ao reabrir.
- O creeper tem objetivo de evitar gatos com alcance de 6 e multiplicadores 1,0/1,2. Esse objetivo é menos prioritário do que o de inchar; não transformar a presença do gato num cancelamento incondicional de explosão.
- O phantom procura gatos vivos durante o mergulho, em torno da sua própria caixa expandida por 16. A procura é limitada pelo relógio de 20 ticks. Gatos detectados chiam; o mergulho encerra, o alvo é limpo e o phantom volta a circular. No TechCraft atual a percepção de gatos ainda não vem do mundo; a simulação de recuo isolada não comprova paridade.

## Entidade de bancada

O gato adulto usa caixa de 0,60 × 0,70 bloco (largura × altura) e 10 pontos
de vida, conforme Java 1.21.1. A bancada usa chunks e blocos reais, testa
mira obstruída e não carrega chunks. O clique com bacalhau cru faz uma
tentativa de domesticação, consome um peixe em Sobrevivência mesmo em caso
de falha e preserva a pilha no Criativo. A sessão de teste alterna a ordem
de sentar somente para o dono com a mão vazia. Salmão, mão secundária,
cura, reprodução, tintura, rotina e salvamento do gato não estão ligados.

A consulta do phantom usa a caixa do próprio voo expandida por 16 em cada
eixo; gatos vivos nessa região são sinalizados uma vez por busca. A
comparação de tick é estrita: busca em 1, próxima em 22 no teste. O sinal
não foi ligado à IA normal nem é uma nova animação. A bancada isola
efeitos no inventário e na percepção e não muda a geração dos mundos.

## Cancelamento de mergulho (bancada, sem App)

`CatSwoopTrial` usa o mesmo passo de voo de 50 ms do phantom e
consulta gatos vivos somente se um mergulho com presa válida
ainda estiver em andamento. A busca usa a caixa do phantom
mais 16 blocos em cada eixo e respeita seu intervalo estrito.
Se achar um gato, ele chia e o mergulho termina antes do impacto.
O phantom volta a circular e perde o alvo, inclusive nos demais
passos de um mesmo lote. A bancada não usa a antiga fase de fuga
contínua e não liga gatos ou este comportamento nos mundos comuns.

Controles: um golpe alcançaria o alvo sem gato; morto ou distante
mantém o mesmo estado de voo; órbita e mergulho inválido ao sol
não disparam busca. O relógio é da bancada e não muda o formato
do save.

## Folha local e modelo de bancada

O gato de teste tem uma geometria própria de 11 peças. A malha indexada
usa 264 vértices e 132 triângulos tanto em pé quanto sentado. A ordem do
dono muda a pose, mas não altera os 0,60 × 0,70 blocos da caixa de mira.
Gato morto ou fora da área carregada não emite geometria.

A bancada lê somente a folha Tabby na instalação indicada pelo chamador,
no caminho canônico do Minecraft Java. Aceita a grade 64 × 32 e a mesma
grade dobrada (128 × 64), reduzida uma vez na leitura. Ausência, CRC inválido,
formato incompatível ou regiões invisíveis são recusados, sem baixar,
empacotar ou desenhar uma textura substituta. Os testes geram PNG e JAR
sintéticos do zero. Esse ensaio avalia leitura e geometria, não paridade
visual nem custo de quadro. Ainda não entra no App, não registra entidades
em mundos comuns e não grava saves.

A ponte do atlas prepara as duas poses uma única vez e anexa uma camada
de 16 KiB somente se couber após as camadas existentes e a reserva do
chamador. Não encurta o atlas dos itens nem a reserva final. A folha 64 × 32
ocupa a metade superior, recebe preenchimento espelhado e tem o V reduzido
à metade. A sonda compara os sete mips produzidos pela mesma rotina do
jogo. A emissão de triângulos reutiliza as poses prontas; nada é
recalculado por frame fora de posição/rotação dos vértices. A ponte ainda
não é chamada pelo renderizador em mundos comuns nem no pacote atual.

## Prova gráfica sem abrir o jogo

O exemplo `dot_qa_gato_gpu` cria um alvo de 128 × 96 no wgpu e usa a
mesma malha, atlas e mips da bancada. A folha sintética tem duas paletas
e a camada vizinha é verde: a leitura dos pixels rejeita vazamento da
camada vizinha. Compara as silhuetas em pé e sentada; depois de mandar
levantar, exige o quadro inicial idêntico. O peixe só é consumido uma
vez após tirar a parede da linha da mira. O exemplo imprime contagens,
não exporta imagens, não escreve saves e não faz parte do executável do
jogo. A validação de pixels é feita em Linux e o alvo é compilado no
Windows. A sonda não reproduz o shader inteiro do jogo ou a tela do
jogador.

Na pasta `jogo`:
```sh
python3 qa/gatos/cria-folha-sintetica.py /tmp/qa-cat-fixture.jar
WGPU_BACKEND=gl LIBGL_ALWAYS_SOFTWARE=1 EGL_PLATFORM=surfaceless \
  cargo run --locked --features render --example dot_qa_gato_gpu -- /tmp/qa-cat-fixture.jar
```

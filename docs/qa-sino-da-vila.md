# Sino de vila — bancada isolada de chão

Referências:
- [Mojang – Taking Inventory: Bell](https://www.minecraft.net/en-us/article/taking-inventory--bell):
  alarme de vila, aldeões procuram abrigo quando toca, não craftável,
  deve ser minerado com picareta. A bancada não adiciona receita,
  ofertas de comércio, geração natural ou raid sem verificar.
- [Java 1.21.1 Yarn, constantes](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/constant-values.html):
  audição máxima 32 blocos, animação 50 ticks, memória mínima do
  toque 300 ticks. Ressonância de raid de 40 ticks não ligada.
- [BellBlock](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/block/BellBlock.html) e
  [SoundEvents](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/sound/SoundEvents.html):
  propriedades FACING/ATTACHMENT/POWERED e evento de som BLOCK_BELL_USE.

## Escopo testável
Quatro orientações no chão (blocos 817–820 e item 782, IDs coordenados).
Exige apoio de face cheia, não substitui água nem aceita as outras
fixações nesta bancada. Clique horizontal toca; a subida do sinal de
redstone toca uma vez, manter sinal não repete. Com chunk frio mantém
estado desconhecido; ao carregar primeiro sinal é referência, não um
toque falso. Remover apoio solta um item único em sobrevivência.
A animação e estado de alarme são transitórios: save conserva bloco
e orientação, sem nova versão/rodapé ou repetição de evento ao reabrir.

A memória de alarme usa 300 ticks na adaptação atual. Aldeão ouvido
busca o leito reivindicado com caminho real, sem teleporte. Não é o
algoritmo integral de casa aleatória/HIDE/raid do Java; não foram
inventados seus parâmetros de busca. A duração exata de esconder-se,
o hit exato, o VoxelShape, tempo de quebra e curva angular Java ainda não verificados.
O estado POWERED não tem ID separado neste recorte, portanto a reação
do observador a essa propriedade do sino fica fora desta bancada.
Não implementa ressonância/brilho de raiders. A prioridade de ameaça
anterior permanece; bloqueia aquisição, comércio de reposição e
cortejo durante alerta.

## Arte e som locais
Suporte lê blockstate/modelo bell/floor do pacote do jogador uma vez.
Camada bell_top e folha entity/bell/bell_body anexadas no final do
atlas do ramo, nenhuma anterior deslocada. Corpo de duas caixas é
adaptação de geometria, não transcrição do código de entidade oficial.
Sem folha local, indisponível e sem desenho falso; não alega aprovação
visual. Suporte conservador próprio apenas quando falta JSON local.
Ícone busca item/bell no pacote do jogador.
Som apenas block.bell.use do sounds.json local; se não houver no índice
assets, tenta esse evento específico do JAR local explicitamente pinado
no launcher. Sem arquivo presente, silêncio, não sintetiza sino.
Não baixa ou distribui JAR, arte, sons ou modelo de terceiros.

## Prova
Testes de audição/50/300, rota real, orientações, pickaxe, borda fria,
redstone e save, App interação/drop único, áudio e arte sintéticos
sem asset terceiro. Índice de sinos residentes usa resumo de seção:
não varre voxels por tick/frame; corpo inativo reutiliza geometria.
Cena: sino, alavanca, 2 aldeões/2 camas, 2 sinos na mão e picareta.
A validação visual e FPS no Acer ficam pendentes.

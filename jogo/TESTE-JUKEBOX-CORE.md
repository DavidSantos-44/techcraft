# Jukebox Java 1.21.1: primeira fatia de núcleo

Base 6f9161d8, branch isolada. IDs reservados: bloco 649, item
743, discos 744–762 (19 músicas de referência); 763–764 continuam
reservados. Sem registrar placeholders nem mudar os blocos 631–648
ou os itens 727–742. Sem produção ou áudio procedural.

Referências primárias:
- [Java 1.21](https://feedback.minecraft.net/hc/en-us/articles/27547857163917-Minecraft-Java-Edition-1-21-Tricky-Trials),
  registro de jukebox_song e componente jukebox_playable orientados a dados;
- [23w07a](https://feedback.minecraft.net/hc/en-us/articles/13137448106125-Minecraft-Java-Edition-Snapshot-23w07a),
  saída redstone enquanto toca e interação com funil/ejetor;
- [Jukebox](https://www.minecraft.net/tr-tr/article/block-week-jukebox),
  receita de tábuas ao redor do diamante;
- [API Yarn 1.21.1](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/block/entity/JukeboxBlockEntity.html)
  e [JukeboxSong](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.1/net/minecraft/block/jukebox/JukeboxSong.html),
  inventário de uma pilha, relógio, método de comparação e saída comparador.

O leitor já existente de assets/dados locais extrai exclusivamente
os JSON data/minecraft/jukebox_song dos 19 nomes conhecidos junto das
outras peças, em pasta ou jar; duração, saída e evento vêm do JSON
local, não de tabela inventada. Ausência de dados impede iniciar
reprodução. Nada de Mojang é embutido, distribuído ou baixado pelo
gate. Teste ignorado opcional aceita somente um jar local já existente
em TECHCRAFT_TEST_JUKEBOX_JAR e imprime os campos, sem copiar arquivo.

Núcleo: receita 3×3 com tag de tábuas fornecida pelo chamador;
transações de uma pilha, modo Survival consome, candidato Creative
mantém, destino ocupado e pilha malformada não duplicam; retirada
manual interrompe som; funil retira somente quando termina e tem slot.
Comparador lê valor da música inserida; redstone 15 enquanto toca,
0 no fim. Tick 20 Hz apenas em âncoras da dimensão ativa, sem varrer
terreno; eventos Start/Stop independentes de áudio. Borda exata do
método Java shouldStopPlaying, comportamento Creative e comparador
após fim ainda precisam de confirmação com a instalação de referência:
o núcleo usa ceil(seconds×20), não afirma equivalência dos ticks finais.
Sem acesso à instalação, as fixtures usam números e eventos próprios.

Rodapé externo candidato JBX1 v67 (ainda sem wrapper App):
ligado aos bytes DVXL por SHA256, dimensão/posição, disco completo
(item unitário, nome UTF-8, encantamentos, sem campo de ferramenta
ou shulker), relógio e status, checksum, ordem canônica. O chamador
valida que âncora contém jukebox real. Recusa duplicatas, truncado,
checksum inválido, outro save, coordenada inválida e disco órfão.
Sem discos retorna None, então não muda versão ou bytes anteriores.
Sem assets, sem ativar geração/registro. Futuro App integra colocar/
retirar/receita/hopper real/redstone e o transporte estéreo separado.

Critério da fatia: duas fontes de dados sintéticas reais (pasta+ZIP),
19 registros, valores distintos, ausência sem fallback; receita;
2 dimensões, pausa por inatividade, retirada após relógio sintético;
destino cheio ou inválido sem perda, reabertura de archive com nome
e relógio, 5 negativos, DVXL legado inalterado. Este gate não é
aprovação visual nem execução de Minecraft Java original.

Complemento: wrapper exterior JBF1 v67 preserva exatamente o DVXL
interior (inclusive versão e CRC), anexando archive JBX1 e tamanho/
versão interior antes do CRC externo. Sem conteúdo novo retorna os
mesmos bytes. Se há jukebox vazia ou disco em inventário, marca v67
mesmo sem archive de discos ocupados. Reader separa/restaura DVXL,
depois o chamador decodifica e valida âncoras no mundo. Teste chama
world_from_bytes real no DVXL restaurado. Ainda não conectado ao App
ou ao writer principal, para não disputar outros rodapés em andamento.

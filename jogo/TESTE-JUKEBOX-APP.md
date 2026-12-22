# Jukebox experimental: jogo e save real

Continuação da registry opt-in, feature experimental-jukebox default
off. Registros e relógios pertencem ao World por dimensão, o catálogo
é carregado uma vez do datapack local pelo App. Nenhuma música de
terceiros embutida, nenhum som procedural de música. Eventos Start/
Stop coalescidos por âncora, buffer limitado, overflow solicita
reconciliação ao futuro transporte. A chegada/saída de dimensão
não zera relógio salvo; eventos de escopo informam transporte.

A colocação usa o item de bloco real. Clique na jukebox vazia com
disco usa uma pilha, e clicar na ocupada ejeta um drop, não insere
segundo disco. Quebrar/alterar suporte ejeta conteúdo de âncora
residente, sem perder conteúdo frio. Clock 20Hz, filtro de chunk
ativo. Comparator lê catálogo do World, redstone 15 durante toque.
Nenhum trabalho de I/O por frame. Não afirmar borda exata de
shouldStopPlaying, Creative consume e pós-toque até Java local.

Wrapper v67 integrado ao writer game_to_bytes_with_discoveries,
mesmo caminho do App, preserva bytes e versão anterior se nenhum
conteúdo novo. Detecta jukebox de chunk editado, item/disco em
player/offhand/ender storage, contenção vanilla, frames, chão,
máquinas/cinética/digital, registros por dimensão. Reader restaura
inner DVXL+CRC e rejeita v67 vazio/orphan/corrupt/duplicado; leitor
antigo sem feature não abre v67. Não ativar em perfis especiais
até provar os archives de shulker e outros wrappers.

Gate World: bloco real, transação de destino unidade, destino cheio
no núcleo, fonte não-jukebox rejeita, comparador físico muda 6→0,
sinal de fonte 15 enquanto toca. Isso é a **transação de container**,
não o ejetor de redstone: base não tem Dropper registrado e o HOPPER
legacy de cinética não tem orientação/power/cadência vanilla
provenientes. Não inventar novo comportamento de automação ou
distribuir um ejetor fictício. As APIs World insert/extract ficam
prontas para o sistema real de funil/ejetor posteriormente.

Gate App: criação observável de mundo descartável pelo menu,
plataforma própria de teste, raycast/colocação e clique real em
Survival, 1 disco com nome consumido, comparador físico 7 e
redstone15, 17 ticks de reprodução, salvar e reabrir DVXL67, catálogo
sintético reinserido (CI não tem Java), completar 50 ticks da fixture,
comparador 7 enquanto disco armazenado, clique ejeta exatamente o
disco nomeado, comparador 0, 2a reabertura prova drop único. Não
testa GPU, áudio do Acer, catálogo real nem FPS. Feature não
habilitada em main, pacote, mundo pessoal.

## Reconciliação de sessão e retomada

Evento Resumed distinto de Started e inclui elapsed_ticks, não
impõe seek nem reinício. O backend escolhe política explícita; o
tracker oficial MC-10436 e a duplicata MC-274113 (1.21) registram
limitações de áudio ao entrar fora do raio ou reabrir mundo. Não
reproduzimos áudio fantasma de MC-112245. Reconciliação de redstone
notifica registros ativos mesmo se parados ou sem catálogo; nova
sessão solicita stop_all antes de consumir eventos. Coalescência
não deixa Stop ser descartado por clique rápido, e Started real tem
prioridade sobre mero Resumed na mesma fila. Gate de eventos:
duas dimensões nas mesmas coords, cap256, reset de escopo, estado
final de Start/Stop. Sem transporte real nesta branch.

## Convergência opcional do áudio
Feature separada experimental-jukebox-audio (implica experimental-jukebox
e render; não liga música ambiente). O evento Started é único gatilho
de abrir faixa local via sounds.json ou chave sounds/records/<id>.ogg
já indexada. Quando não existe, silêncio, não síntese. Stopped cancela.
Resumed não abre/reinicia uma faixa no perfil estrito até comparação
real com 1.21.1; o relógio do bloco permanece salvo. Pausa singleplayer
congela apenas consumo de PCM dos discos e o relógio do World; voltar
ao Playing mantém a mesma stream, sem reiniciar. O mixer não pausa voz
de música ambiente junto. Troca de save/dimensão/menu cancela a voz e
não reaproveita posição de outro mundo. O consumidor retém no máximo
quatro chaves; descarregar chunk cancela voz que ficou fora do escopo.
A queda da stream desconecta o receiver da fila sync_channel, portanto o
produtor bloqueado em send retorna erro e não fica aguardando consumidor.
A espacialização utiliza a implementação existente da engine, com
volume de efeitos e mute; distância/ganho/pan/duração exata do Java
ainda não homologados em instalação local. Não mexe nas texturas ou FPS.
Fixture de estéreo própria do projeto somente para teste, não empacotada
como asset de jogo. Sem ativos Mojang no repositório.

## Remoção atômica antes do tick
Os caminhos set_block e set_block_quiet transferem conteúdo de uma
jukebox removida para a fila transitória do mesmo World. Recolocar
outra jukebox no mesmo endereço antes do próximo tick não ressuscita
o registro. App drena a fila antes da interação, tick, troca de
dimensão e salvar (inclui dimensões inativas); o escritor rejeita
chamadas diretas se ainda há disco por entregar, em vez de descartar.
A quebra no Creative usa o mesmo conteúdo de block entity, sem dropar
o bloco propriamente dito; causa externa não altera o loot de
explosão, apenas entrega conteúdo. A comparação exata com a instalação
Java ainda não foi realizada. Teste World recusa fila não entregue e
valida uma entrega; teste App quebra Creative real, dois caminhos de
remoção World com reposição, outra dimensão, dois retornos por botão
Salvar e voltar ao menu, backup inalterado e quatro discos únicos.

## Plano de cena integrado ao Geral17 (ainda sem pacote/publicação)
`cargo run --locked --features experimental-jukebox --example dot_qa_jukebox -- <pasta-nova>`
recusa pasta existente. Seed 67101, mundo Survival QA toca-discos,
um toca-discos vazio, comparador/lâmpada, mesa, dois discos cat/13,
16 tábuas, diamante e machado. Nenhuma leitura de instalação necessária
para preparar, nenhum asset incluído. Executável experimental precisa
de experimental-jukebox-audio (mais audio no Windows) e Java local para
catálogo e som. Teste visual futuro: coloque cat com botão direito,
confira som original e lâmpada; pause, continue (mesma faixa); recolha
disco e confirme comparador; coloque 13, salve/reabra, o disco persiste
sem reiniciar áudio estrito; faça outro toca-discos na mesa e quebre
para confirmar disco único. Sem inventar som quando fonte local falta.
O envelope v67 envolve v63 e preserva bytes dos 13 rodapés anteriores,
sem mudança quando não há conteúdo novo. Atlas acrescentado somente
depois dos quadros, IDs de abelhas/observador e quadros preservados.

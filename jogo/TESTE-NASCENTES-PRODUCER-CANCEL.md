# Cancelamento cooperativo de prova regional (QA)

Uma sessão obsoleta não deve consumir os 20 segundos restantes da prova
ou publicar qualquer resultado. O produtor conservador anterior apenas
suprimia a entrega e aguardava a prova terminar. Esta bancada observa
a flag atômica antes de cada geração de chunk, entre etapas de plano,
antes/depois de preparar ambos os mundos, entre ticks e antes da
verificação final de cada chunk. O limite global de um worker continua;
não cria uma segunda prova simultânea para compensar cancelamento.

Cancelled não é Veto de terreno: não grava attempted, não altera
Ready, não inventa chunk, não publica snapshot. Uma sessão nova ainda
precisa do perfil correto; o retry é prova integral. A chamada de
cancelamento não faz join nem I/O. Há operações indivisíveis (uma
geração, plano regional, fase de relight, save/reabertura e descriptor);
não se promete latência máxima absoluta.

Testes:
1. Seed0 interrompida no checkpoint 230 (depois da geração da janela e
   durante prova real), 25 chunks Ready ainda com os mesmos Arc, 25
   Pending, tentativa não registrada. Retry real admite 50 e prova
   10 chegadas. Oeste permanece Veto NoContainedSpring.
2. Worker de Producer passa estado realmente iniciado; cancelar,
   esperar o cap global ser liberado, nenhuma entrega, nova identidade
   mesma seed pode iniciar. Medir custo de chamada e saída observada,
   não prometer esse tempo para qualquer fase.
3. App original Pending→Ready do produtor e check padrão, sem
   mudança no solver ou ativação em menu, save normal ou preview geral.

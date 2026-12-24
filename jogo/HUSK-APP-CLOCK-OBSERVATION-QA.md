# Observação do relógio App — QA, não histórico Java certificado

Base df91296a, sem nova versão/ID/save. Reuso JavaWorldClock existente.
A root T autenticada da bancada fresh precisa adicionalmente de
qa-husk-clock-root.txt com assinatura exata. Criação nova, mundo e seed
da bancada; zero farm_clock e farm_acc; Phantom timing ausente. Probe
inicia em zero **observado**, não hora real do mundo. Não afeta Hunger,
Phantom, geração, estado comum ou relógio visual. Não é salvo.
Ao reabrir, continua na bancada fresh mas a observação é desconhecida.

Fonte real existente de passos 20Hz: farm_acc/farm_clock na atualização
App, com dt limitado a .1 e passo .05, que já executa criação de aldeões,
abelhas, suportes de armadura e nascimentos; evento emitido APÓS a
iteração completar. Usa sequência do próprio farm_clock. Não é um
relógio universal: outras subsimulações usam dt e temporizadores
diversos (fornalhas .125s), e a posição do jogador/IA é simulada por
frame. Portanto **não fornece histórico de ocupação** nem certifica
simulação Java. Nenhum chunk é marcado ocupado.

RedrawRequested usa o mesmo portão Playing, extraído sem mudar
semântica. Pausa não chama update; painel de avanços retorna antes dos
passos. Dia visual pausado mantém contador de simulação, não de dia da
observação. O evento de sono só vem do caminho real de cama quando
SleepResult::Slept; recusas não geram evento. O App atualmente pula
para WAKE_TIME visual e não tem os 100 ticks de sono profundo Java.
O probe usa a operação JavaWorldClock de avanço para manhã após o
evento aceito pelo App, não certifica o critério Java de elegibilidade.
Overflow/replay/lacuna invalidam; troca de dimensão/modo invalida;
reabertura não inventa história. A sessão normal e o fallback normal
permanecem intactos.

Referências factuais já auditadas: NeoForge 1.21.1 ServerLevel.java.patch
hunks 342/438 (sono, daylight), ServerChunkCache.java.patch hunk356
(ocupação condicionada a lista de tick, predicado natural e proximidade,
antes das categorias de spawn). A composição exata da lista Java de
tick é ainda bloqueio; residente/render não substituem. Próxima etapa
exige fonte única real de passos globais e lista de simulação, ordem do
sono, depois autenticação+persistência acompanhando DVXL.

Gate Windows reproduz criação, update frame real, pausa, daylight off,
cama dia/noite, replay, reabertura com histórico desconhecido e bytes
originais intactos. Sem som, sem JAR, sem pacote, sem alteração main.

# Creeper: seleção do alvo jogador, núcleo isolado
Fonte factual Java 1.21.1 servidor SHA-1 59353fb40c36d304f2035d51e7d6e6baa98dc05c,
mapeamentos 03f8985492bda0afc0898465341eb0acef35f570; ZIP externo/interno
sem áudio, temporários removidos. Creeper registra TARGET jogador prioridade
1 (NearestAttackableTarget, mustSee=true, mustReach=false) e HurtByTarget
prioridade 2. A primeira usa intervalo de sorteio 10 reduzido a 5,
consulta jogador só quando sorteio zero. Condições iniciais capturam o
atributo de alcance na construção, multiplicado pela visibilidade com
mínimo 2; continuação consulta valor atual do atributo e não o redutor
de visibilidade. Campo unseenMemoryTicks=60 reduzido a 30; perde alvo
após 31 passagens de seleção consecutivas sem visada, não alternadas.
A visada inicial exige resultado positivo. Visibilidade do jogador:
agachar 0,8; invisível ×0,7×max(0,1,cobertura de armadura), e cabeça
correspondente ×0,5. Estas últimas são entradas factuais, não equipadas
por aproximação no jogo atual. Sem sorteio ou consulta de jogador na
passagem alternada. Alvo desconhecido não vira ausente nem altera
estado estabelecido. Sem ativar controlador comum, pathfinding,
HurtByTarget, combate ou alteração de guarda de salvamento.

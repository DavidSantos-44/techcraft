# Geral17: união nativa de 26 rodapés (QA)

Base: decoração/animais `dffa705` (24 rodapés) e máquinas/jukebox
`421e2ae` (15 rodapés). Não inclui AVN1, pacote, release ou alteração
no updater. Os IDs reservados 649 e 660–683 recebem seus estados sem
mover os legados: itens 743–762 e 766–767. Atlas anterior de 728
camadas preservado; mais 21 jukebox +4 máquinas = 753 camadas, com
feature desligada 732. A reserva anterior de 256 dá 1009 possíveis.
Arte e música Java da instalação local, sem ativos Mojang no repositório.

Formato por precedência, não por ordenação numérica: DPT1 (70) pode
conter JBF1 (67) ou estado nativo conhecido. JBF1 contém apenas versões
nativas, inclusive WLF1 (76). O digest JBX1 continua ligado aos bytes
DVXL nativos exatos. Versões externas não entram em guardas nativas,
reordenação/nesting e omissão de um envelope são recusados. Não migra
saves antigos; retiro do conteúdo restaura o fluxo de bytes anterior.

O inventário de máquina participa dos claims HVB2 das colônias: codec
preserva identidade, não funde pilhas que carregam uma colmeia, não aceita
identidade duplicada. Um mestre que quebra máquina entrega órfãos ao chão
antes de salvar; escritor com órfão pendente recusa a gravação. Jukebox
não aceita payload de colmeia em disco. O mesmo App prova UI máquina,
colônia única, lobo/decoração e reabertura v70→67→76.

Gate: união das 50 suites e 80 marcadores das frentes anteriores;
verificação local 26 rodapés, 2 reopens exatos, 4 corrupções recusadas,
2 remoções retornam bytes originais, colônia duplicada recusada. Sons
externos/PCM testados separadamente sem pedir dispositivo físico do
runner Windows; App e render compilados com áudio ativado. Preparadores
descartáveis e não sobrescrita, regressões água/arte/animais/meshing.

# OCC1 — histórico de ocupação do mundo principal (candidato opt-in)

Reusa o relógio NWC1 de mundos novos, por ticks de jogo concluídos e não
tempo real. Cada chunk do conjunto ativo real do streamer, residente,
na janela 17×17, recebe o incremento somente se o jogador estiver a
distância horizontal estrita menor que 128 blocos do centro. Cache e
pedidos de geração não contam. Não gera terreno nem depende do FPS.
Durante a ausência do jogador no Overworld o cursor global avança sem
criar ocupação na dimensão inativa. Pausa não conta, sono não adiciona
ticks de ocupação. O arquivo OCC1 conserva cursor e lista canônica, ligada
ao NWC1 interno; histórico conhecido vazio é diferente de desconhecido.
Sem histórico em mundo antigo, não inventar zeros. Lacuna, dados ausentes
ou limite de arquivo provocam história desconhecida persistente; o
salvamento continua, sem inventar dificuldade regional. Cap de um
milhão de entradas, validado antes da leitura; ordem/tempo/CRC estritos.

O conjunto ativo do TechCraft é o que o motor oferece agora, não um
gerenciador Java de tickets de simulação. O censo parcial do carrier Mob
não cobre todas as entidades separadas, e o spawn natural de slime ainda
exige seleção ponderada de bioma local, integração completa do censo e
serviço de ticks/tickets. Nenhuma ativação normal em main-consolidada.
Fixture real cria mundo comum descartável, usa App.update, pausa, Nether
e volta, reabre duas vezes. Não toca em saves pessoais ou assets.

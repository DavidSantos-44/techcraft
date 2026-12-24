# Pérola no executável QA autenticado

Feature `qa-pearl-runtime` ativa exclusivamente a sala descartável `qa-pearl-clock` em modo T realmente autenticado pelo executável. Raiz do processo, dois marcadores, caminho/seed/dimensão são obrigatórios; normal, N, S, M-A e M-B não ativam. Esta branch não é pacote da Geral26, não mexe sem autorização nos arquivos Muse/Astra, não reserva ID/versão DVXL e não muda o build padrão.

A ponte usa os mesmos handlers App de clique e tick, inventário e dano real; representação de voo PRL1 preservada. Interpolação visual por relógio 20Hz, lista anterior reaproveitada sem alocações por quadro após aquecimento, sprite de item já assado no atlas local (fallback próprio existente), 12 vértices por pérola com billboard. Não há novo asset/áudio/música. Prova headless de geometria não é aprovação visual.

No recorte deste mundo, troca de dimensão é recusada antes de alterar portal/mundo/posição; a morte encerra voos do owner na bancada; criar outro mundo limpa sessão. Não afirma equivalência de morte/veículos, passagem por portal, gateway/quadros, carregamento distante, RNG/âncora Java nem integração normal. Validação somente do App e do executável real, no limite Linux 1MiB e reserva PE padrão Windows, sem aumentar stack.

Gerador QA cria uma *sala nova* (não sobrescreve), sem consultar arquivos do usuário. Harness usa JAR sintético apenas como sentinela da validação de lançamento, não contém assets, não é fonte de fidelidade. Copia a mesma fixture para modos negativos e verifica hash inalterado; modo T marcador incorreto é recusado; no T correto, executa clique, cooldown, sprite interpolado, save/reopen PRL1, impacto, dano5, modo normal DVXL após settle. Sem janela/GPU/FPS, nem publicação de pacote.

Na readaptação sobre Muse ac535057, o Windows já traz reserva PE de 8 MiB explícita em `jogo/build.rs`; a bancada exige exatamente esse valor, sem acrescentar reserva. A origem anterior mantém expectativa padrão de 1 MiB; o processo Linux continua limitado a 1 MiB.

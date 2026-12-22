# Navegação sem intervenção nas regiões admitidas

Bancada somente de testes baseada no provider d6c6250. Sem
triagem candidata, sem relight novo, sem geração de mundo comum.

Amostra fixa: pares seed0 (2,0), seed7 (2,0) e seed -1 (4,-1).
Cada par exige o worker original e seus seis gates (corrente,
histórico, identidade, luz, fronteiras, save e halo frio 169).
Nenhum veto é recuperado; nenhuma região é escolhida novamente
se seed7 der o conhecido Light. Isso também não testa o spawn
normal de nenhuma seed.

Em cada terminal Ready, 50 chunks residentes, busca seca
multi-origem nos pontos exatos de superfície com piso sólido,
degraus até 1, folga de cabeça e sem quebrar, criar blocos, voar,
mergulhar ou atravessar chunk ausente. Alvos: ponto seco que
efetivamente vê água descendente a até 5 blocos. Limite 150 mil
posições por região. Toda rota achada passa pelo Player.update
do jogo, dt 0,05, 48 ticks no máximo por degrau; qualquer colisão
ou submersão não prevista vira ReplayRejected. Nenhuma posição
da sessão/App é alterada. Comparar bytes DVXL antes/depois.

Gate verde significa três diagnósticos completos, não aprovação
de acesso universal. NoPath ou Bound são resultados negativos
dentro desta busca, não impossibilidade do jogador. Walked é
caminhada em cópia headless desde uma entrada natural de superfície,
não teste visual ou FPS do Acer. Só propor roteiro de nova região
se Walked, sem substituir o piloto seed0 da Geral15.

# Perfil diagnóstico da geração: escritas reais

G24 exata, sem alteração em main/Geral/Muse/Astra. Instrumentação apenas feature `qa-worldgen-write-profile`. Registra as escritas e marcadores de água da etapa real de subsolo/superfície e limpeza de margem, na ordem de chamada original. Reproduz em chunk novo, prova bloco, sumário, corrente, aquífero idênticos no prefixo. Compara chunk gerado completo e luz final; conta AIR->outro e custo de replay sem contador extra por voxel. Sem mudança de regra ou ativo distribuído.

Critério para candidatar otimização (antes de medir): replay desse grupo representa >=15% da geração total nas três cenas, e predominância significativa da mesma operação. Custo inclui dispatch/leituras do log e as poucas marcas; é uma estimativa da região, não um ganho real nem FPS Acer. Caso não sustente, veto diagnóstico. Nenhuma publicação de pacote, nenhuma alteração de saves.

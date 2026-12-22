# Acesso natural ao ponto de coleta das bocas, piloto seed0

Base do poço comprovado f02e293b. Nenhum túnel adicional, plataforma,
fonte, movimento de câmera da sessão ou mudança de geração. Cada caso
começa do mesmo mapa natural admitido, no pé seco do poço já provado.
Considera as duas fontes exatas, procura plataformas naturais secas
que o raycast de balde realmente seleciona a até 5 blocos. Busca aérea
em Criativo apenas por dois blocos reais de ar, vizinhos cardinais/verticais,
cap 50 mil. Reproduz a rota pelo Player.update a 20Hz, não teleporta
entre pontos. Pousa e exige mira em fonte e ausência de água/lava.

Se uma boca for alcançável, recolhe usando a transação de recipiente
do jogo em Survival, inventário de um balde vazio vira um balde cheio.
Salvar à passagem de 20 ticks, reabrir codec DVXL e continuar até 1200;
exigir fonte recolhida ainda AIR, a outra ainda WATER, fonte dependente
drenou e todas as células fora do footprint intactas. É prova de água
persistente e transação de inventário em RAM, não prova persistência do
inventário nem teste App/visual. Não misturar a remoção das duas fontes
para fabricar acesso. Se ambas forem NoPath ou ReplayRejected manter
roteiro de visualização, sem plataforma artificial nem mudança de física.

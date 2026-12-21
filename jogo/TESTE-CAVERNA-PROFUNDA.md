# QA: caverna profunda em terreno gerado

O preparador `dot_qa_caverna_profunda PASTA_NOVA [SEED]` cria um mundo
descartável em terreno normal. Não escava, não move água e não edita a
geração. Só grava o jogador na caverna, com tochas no primeiro slot.

Na seed 7 o ponto inicial é X−46, Y−38, Z18. Coloque uma tocha, ande em
frente no corredor seco de ardósia e confira o nível no F3. O corredor
testado tem 10 células transitáveis, sem pulo ou voo. O carregamento
reconstitui a área a partir da seed, sem gravar nenhum chunk de partida.

A cena mostra que há um trecho caminhável em profundidade real. Não prova
uma entrada da superfície, a frequência das cavernas nem a correção do
fluxo em aquíferos. Não é uma prévia separada.

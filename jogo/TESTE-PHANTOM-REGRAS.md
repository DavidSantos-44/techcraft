# Phantom: regras de tentativa verificadas no Java 1.21.1

Referência local temporária: [manifesto oficial Mojang da versão](https://piston-meta.mojang.com/v1/packages/4716ef683133d703f02d4be1a8cea470c3b60808/1.21.1.json), classe de tentativa do servidor e mapeamento de coordenadas. Nenhum arquivo original foi incluído.

- A primeira tentativa ocorre no primeiro tick autorizado. O intervalo seguinte soma ao contador −1 um sorteio de 60 a 119 segundos; nas próximas tentativas o contador começa em 0. O relógio aqui recebe somente ticks autorizados.
- O sorteio inteiro de insônia usa o tempo desde repouso em ticks, limitado a 1…2.147.483.647. Resultado 72.000 ou mais é necessário: aos 72.000 ticks a chance ainda é zero, e aos 72.001 só um resultado passa.
- A posição candidata parte do bloco dos pés: altura de 20 a 34, leste de −10 a 10 e sul de −10 a 10, sorteados nessa ordem.

- O sorteio de dificuldade efetiva é estrito; o grupo comporta 1–2, 1–3 ou 1–4 phantoms conforme a dificuldade e só é sorteado depois que a posição passa.

A prova do App conecta relógio, sorteio, verificação do ar e combate em um encontro instalado apenas pelo teste. Mundos comuns continuam sem spawn natural; faltam integrar o relógio e a dificuldade regional ao mundo real, resolver persistência e validar a textura local. A arena antiga não foi alterada.

## Bancada do relógio (separada da arena original)

O mundo descartável `qa-phantom-relogio` exige caminho canônico, assinatura e seed próprias, além da textura local. O primeiro tick elegível usa o planejamento do spawn; este cenário tem sorteios controlados (um phantom), não é spawn normal. O teste abre um save isolado, verifica ausência de avanço na pausa, entra no combate, salva e confirma que o prêmio é único e o encontro não reaparece. Falta empacotar o preparador/lançador para teste em tela.

## Dificuldade regional

O cálculo isolado em Rust foi comparado bit a bit com 1.800 resultados do cliente Java 1.21.1. A amostra cruza quatro dificuldades, dez idades do mundo, nove tempos de ocupação e cinco brilhos de lua. Inclui os pontos antes, durante e depois dos limiares, além de saturação.

A consulta original usa o tempo mundial incluindo saltos do ciclo diurno e o tempo de ocupação do chunk. Sem chunk disponível, a consulta mantém o tempo do mundo, mas recebe zero para ocupação e lua. A lua usa oito dias de 24.000 ticks. O jogo ainda não fornece idade e ocupação persistentes a este cálculo; nenhum spawn natural foi habilitado.

## Planejamento por céu e tempo do mundo

No Java 1.21.1 a tentativa já reagendada só passa pelo filtro com céu
quando o escurecimento atinge 5 (não é o simples indicador dia/noite).
No mundo principal, Criativo participa do sorteio natural; Espectador
não participa. A bancada Survival permanece restrita ao modo dela.
O tempo de dia pode saltar ao dormir sem acrescentar ticks simulados
nem tempo de ocupação de chunks. O relógio isolado não muda o jogo,
o tempo visual, a persistência nem habilita spawn.

A ocupação do chunk usa apenas o intervalo de ticks simulados.
No Java 1.21.1 o chunk precisa estar na lista de spawn, permitir
spawn natural e ter pelo menos um jogador não espectador a uma
distância horizontal estritamente menor que 128 blocos do centro.
Dois jogadores no mesmo alcance não duplicam o incremento. O filtro
isolado ainda não grava tempo por chunk nem liga o spawn.

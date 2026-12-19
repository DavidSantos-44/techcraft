# Phantom: regras de tentativa verificadas no Java 1.21.1

Referência local temporária: [manifesto oficial Mojang da versão](https://piston-meta.mojang.com/v1/packages/4716ef683133d703f02d4be1a8cea470c3b60808/1.21.1.json), classe de tentativa do servidor e mapeamento de coordenadas. Nenhum arquivo original foi incluído.

- A primeira tentativa ocorre no primeiro tick autorizado. O intervalo seguinte soma ao contador −1 um sorteio de 60 a 119 segundos; nas próximas tentativas o contador começa em 0. O relógio aqui recebe somente ticks autorizados.
- O sorteio inteiro de insônia usa o tempo desde repouso em ticks, limitado a 1…2.147.483.647. Resultado 72.000 ou mais é necessário: aos 72.000 ticks a chance ainda é zero, e aos 72.001 só um resultado passa.
- A posição candidata parte do bloco dos pés: altura de 20 a 34, leste de −10 a 10 e sul de −10 a 10, sorteados nessa ordem.

Os testes executam apenas as regras discretas em Rust. Ainda faltam a dificuldade regional, o grupo, a ligação com o relógio real do jogo e o aparecimento em mundos comuns. A arena antiga não foi alterada.

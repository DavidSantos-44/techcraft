# Tesouro do navio do End

O marcador Chest do navio só registra um baú físico no bloco diretamente abaixo, sem criar baú ou trocar a moldura dos élitros. O sorteio acontece na abertura de uma tampa válida, usando a tabela local `chests/end_city_treasure` quando inteira. Abrir qualquer lado de uma vista dupla reconhece os registros das metades separadamente. Sem tabela completa, nada é inserido, o marcador pode ser tentado de novo e não se vende um fallback como paridade. Uma entrada inválida cancela toda a entrega; itens que já estavam no baú não são substituídos.

SHP1 no save v31 guarda até 512 coordenadas End/estados. Resolver, esvaziar, quebrar/repor e reabrir não repete saque. A posição sem chunk não consome o registro. Sem tesouro registrado, gravamos a mesma versão de antes. Preserva moldura FRM1 e inventário de baú do jogo. A seed do sorteio deriva do endereço, mas a distribuição nos slots não é a permutação Java.

A fixture sintética cobre a entrega, baú vazio e cheio, tampa bloqueada, quebra/reposição e leitura defensiva. O diagnóstico do JAR confirma as posições dos dois baús; a tabela real ainda tem entradas/funções sem suporte, e não é embutida. A bancada de navio não altera geração nem saves normais e conserva os baús provisórios legados.

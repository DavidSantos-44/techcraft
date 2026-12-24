# QA: comparador de baú duplo

Abra **QA Comparador de bau duplo** no pacote isolado. É um mundo descartável em Sobrevivência, formato v25. Não copie seu save principal para a prévia nem abra este mundo em versões anteriores.

1. Você nasce olhando para o baú duplo. As duas lâmpadas atrás dele começam apagadas. Abra o baú com o botão direito: deve ter **54 slots**.
2. Coloque a pilha de pedra do primeiro espaço da barra em um slot do baú. Feche com Esc e olhe atrás dele: **as duas lâmpadas acendem**, mesmo que só uma metade tenha recebido a pilha. Retire a pilha: ambas apagam.
3. Coloque a pilha no **primeiro slot** da grade e feche. O primeiro slot pertence à metade **X=7**. Com o machado do segundo espaço da barra, quebre a outra metade, **X=8**. Olhando de onde nasceu, é o lado esquerdo da tela. A lâmpada do lado quebrado apaga, a outra fica acesa. O baú restante abre com **27 slots** e a pilha continua lá.

A bancada fica em X=7–8, Z=7. Comparadores em Z=8, lâmpadas em Z=9. Se quebrar a metade ocupada por engano, a pilha cai no chão e o lado sobrevivente fica vazio; isso não testa o passo 3.

Prova automatizada do exemplo: reabriu o save v25, confirmou a mira inicial e os estados 0/0 → 1/1 → 0/0 → 1/0 com as lâmpadas correspondentes. O arquivo distribuído conserva o estado inicial, sem alterações do ensaio.

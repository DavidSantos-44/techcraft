# QA: clique agachado na construção

Abra **QA Clique agachado na construcao** na prévia isolada, em Sobrevivência.

1. Você nasce olhando para o baú com as duas mãos vazias (slot 1). Segure **Control** e clique com o botão direito: o baú abre. Feche e repita na fornalha e na porta à direita. A fornalha abre e a porta alterna uma vez por clique.
2. Selecione a pedra do **slot 2**. Repita Control + clique direito na lateral de um bloco interativo, deixando livre a posição adjacente. Coloca uma pedra e não abre o baú/fornalha, nem alterna a porta.
3. Sem Control, clicar de novo com pedra sobre um bloco interativo volta a usar o bloco. **Shift** não substitui Control; continua correndo ou transferindo pilhas nas telas.
4. Opcional: passe uma pilha para a mão secundária, deixe o slot principal vazio e use Control + clique. O bloco interativo não abre. Em Criativo, a peça implícita da paleta mantém a colocação de sempre.

Referência: servidor Java 1.21.1, em que a ação secundária bloqueia o uso do bloco só quando pelo menos uma mão tem item. A paleta explícita do TechCraft permanece como opção de construir; as teclas não mudam.

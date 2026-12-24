# QA Comparador de fornalha

Abra só **QA Comparador de fornalha**. Você mira no forno vazio ao norte. A lâmpada da frente começa apagada; o forno atrás (X8/Z10) está cheio e deve acender sua própria linha. Na barra você tem minério de ferro bruto e carvão.

1. Abra o forno vazio (X8/Z7) e coloque a pilha de minério na entrada (sem carvão ainda). Ao sair, a lâmpada deve estar acesa; com F3/sonda, o pó frontal recebe 5.
2. Retire a pilha: a lâmpada apaga. Abra o forno cheio atrás; retire os lingotes da saída: deixa 2 de 3 slots cheios, portanto o sinal reduz de 15 para 10 antes de outra fundição.
3. Clique direito no comparador para trocar o modo (tocha frontal) e reabra o mundo: os fornos voltam a produzir sinal coerente com o estoque.

O forno é intencionalmente o único recipiente deste recorte. Não há leitura de baús, funis, painel, bolo ou itens em quadros, nem leitura de forno através de um cubo interposto. Mutações de estoque feitas por automação tech/digital/cinética não emitem este evento; não use a prévia para avaliar integração de mod. Lados aceitam pó e diodos apontados; a ordem de pulsos curtos e a orientação mais complexa do pó não foram comparadas ao Java instalado. Atraso nominal de dois game ticks e aviso por mudança concreta de slots (não consultar inventários por frame).

**Use só a cena descartável com esta versão.** Agora os novos saves com comparador usam marcador v25, e versões até v24 recusam abrir/gravar esses arquivos. Não encaminhe saves desprotegidos de versões preliminares entre executáveis; o leitor novo protege ao primeiro save.

Referências: [Mojang, Comparador](https://www.minecraft.net/en-us/article/taking-inventory--redstone-comparator), [Microsoft Learn, empate e subtração](https://learn.microsoft.com/en-us/minecraft/creator/documents/redstoneguide#common-redstone-components), [Mojang, receita da amostra oficial](https://github.com/Mojang/bedrock-samples/blob/main/behavior_pack/recipes/comparator.json).

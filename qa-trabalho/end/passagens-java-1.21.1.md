# Passagens externas do End

Referência: [End city, Minecraft](https://www.minecraft.net/en-us/article/end-city), mais auditoria estática do binário do servidor Java 1.21.1 (SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c). O gateway interno abre após a vitória, aceita pérola e leva às ilhas externas com uma passagem de retorno. Anel r96 e recarga de 40 ticks. Não é a saída central.

Implementação Rust independente: um par estável por seed, primeiro gateway na vitória ou na reabertura de um mundo com vitória, retorno materializado na primeira travessia. Sem modificar relevo, seed, save schema, ou baús. O destino é validado no terreno atual (piso e dois blocos de ar); se obstruído, busca nas colunas próximas ou recusa. Pérola é consumida no Sobrevivência; o gateway não aplica dano de pérola normal.

A escala é a das oito ilhas atuais do TechCraft: a busca externa vanilla começa em r1024 e o original cria várias passagens com novas vitórias. Busca vanilla por chunks distantes, múltiplas passagens, renascimento, uso sem pérola e efeito de feixe não fazem parte desta etapa. Sem ativos externos no repo.

Teste no executável: vencer, construir até a abertura, lançar uma pérola, confirmar piso seguro; reabrir o mundo e lançar outra pérola na passagem externa. O portal central deve continuar disponível depois do retorno. O teste automatizado usa vitória controlada e arremesso real no App, não afirma uma luta completa em aparelho físico.

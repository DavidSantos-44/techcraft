# Pântano: candidato de geração geográfica

`qa-swamp-native` depende de `qa-lily-pad`; permanece fora de `main-consolidada`.

A descrição oficial [Around the Block: Swamp](https://www.minecraft.net/en-us/article/around-block--swamp) fundamenta as características do bioma (carvalhos, orquídeas azuis, vitórias-régias e água rasa). A distribuição usa os campos climáticos existentes do TechCraft e não é uma reprodução do gerador multi-noise da edição Java 1.21.1. Não há mudança no cálculo de altitude, curso do rio, aquífero ou nível da água. Praias úmidas de baixa altitude podem ser classificadas como pântano. Canal fluvial/lago ainda tem precedência no rótulo, e o mar profundo não muda.

A vegetação é determinística por coordenada: carvalho existente, orquídeas azuis e grama. Orquídeas azuis deixam de ser escolhidas pelo sorteio genérico fora do pântano. Vitórias-régias são decoradas somente se uma coluna rasa possuir água fonte real, espaço livre acima e uma margem de pântano a até três blocos cardinais, fora da área protegida de estruturas. Não é acrescentada água para satisfazer a decoração. As margens dos chunks consultam o mesmo bioma determinístico. Nomes de F3 e cor de névoa própria; nenhuma textura original é embutida.

Os testes verificam os filtros de clima, recusa de correnteza, preservação da água na decoração, geração natural em múltiplas seeds, blocos de apoio, igualdade de geração em ordem reversa e orquídeas fora do bioma. A validação Windows/Linux e a aprovação na tela de David são etapas separadas. Ainda não inclui vinhas, geração exclusiva de cabana, slime natural, manguezal nem equivalência exata de parâmetros do Java. O comportamento com a funcionalidade desligada deve continuar igual ao anterior.

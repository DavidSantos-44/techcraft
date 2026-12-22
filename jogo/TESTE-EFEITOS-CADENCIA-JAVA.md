# Cadência dos efeitos periódicos
Candidato separado. Os períodos em ticks de veneno, regeneração e murcha
usam a regra já conferida na referência Java 1.21.1 (25, 50, 40 ticks,
deslocados pelo amplificador). Conta a duração restante e os pulsos
vencidos, em vez de fases de segundos que acumulam erro. A comida usa o
mesmo caminho das poções e dos ataques que aplicam murcha. Para os efeitos
periódicos novos, a duração arredondada é em ticks; o modo anterior
continua presente para os saves antigos. O footer EPH1 já existente
distingue a fase nova, sem alterar o layout interno.

Critério: 120 comparações contra oráculo de contagem regressiva (três
espécies, cinco níveis e oito durações), duração máxima testada 9600 ticks
com três subdivisões de frame; 12 combinações de poção com reabertura em
fase fracionária e sequência idêntica; veneno não mata animal nem cura
vida inferior a 1, murcha pode matar; suíte de alimentos, poções,
renderização e saves antigos sem regressão.

Não é a paridade completa das poções: a tabela de durações, regras de
splash e combinação de amplificadores ocultos continuam como eram. Não
adiciona persistência de efeitos aos mobs, nem altera a física do mundo.
Nenhum recurso externo entra nos pacotes; a medição não é FPS do Acer.

A imunidade de mortos-vivos usa a tag local entity_type/ignores_poison_and_regen
(já documentada pela Mojang em Minecraft Java Edition 1.20.5; fallback para
os quatro mortos-vivos do registro atual). Teste anterior que exigia que
veneno matasse zumbi foi substituído pela expectativa de imunidade e
pelo ensaio real em vaca. Fonte: https://www.minecraft.net/en-us/article/minecraft-java-edition-1-20-5

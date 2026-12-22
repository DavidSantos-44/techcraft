# QA de sono visual de aldeões — Java 1.21.1

## Critério
- O corpo inteiro fica horizontal e de face para cima, cabeça para a cabeceira, nas quatro direções.
- A pose usa leito real de duas metades, com a mesma direção, já atingido pela IA. Leito removido/frio, distância incompatível ou aldeão acordado não aciona a pose.
- Malha original sem esmagar pernas ou cabeça; UVs, textura externa e materiais preservados. A rotação das normais acompanha a dos vértices e não inverte o winding.
- Escala geométrica visual de bebê é 0,5 da adulta. A hitbox e a posição de simulação anteriores ficam intactas nesta frente, assim como navegação, save, regras de profissão e reprodução.
- Não introduz versão de save, catálogo, textura, modelo redistribuído, modo novo nem nova ativação de QA.

## Referência verificável
Java 1.21.1 (manifesto oficial Mojang, cliente SHA-1
`30c73b1c5da787909b2f73340419fdf13b9def88`, mapeamentos SHA-1
`2244b6f072256667bcd9a73df124d6c58de77992`), conferido temporariamente;
arquivos/referências binárias removidos, não entram no repositório.
- [LivingEntity](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/entity/LivingEntity.html):
  centro de cabeceira com Y + 11/16; escala de bebê 0,5.
- [LivingEntityRenderer](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/client/render/entity/LivingEntityRenderer.html):
  inclinação de 90°, direção do leito e deslocamento oposto à direção pelo
  olho em pé menos 0,1. `EntityType` do aldeão: 0,6 × 1,95 e olho 1,62.
- A adaptação da base local (pés na origem, +Y para cabeça, −Z para frente)
  gira os eixos usando uma base ortonormal cardinal; não reconstrói os
  modelos. O centro acima é âncora **do render**, não do mob físico.

## Limite desta frente
A colisão de supino 0,2 × 0,2, entrada/saída física do leito, despertar
seguro quando atacado ou usado o leito e agenda completa ainda não são
portadas aqui. A colisão anterior (inclusive 0,55 na infância) permanece
propositalmente; a escala visual separada não altera regras de percurso
nem hitbox. Não equivale a aprovação visual no Acer.

## Prova automatizada
Testes de geometria e do App usam as quatro direções, ambos os tamanhos,
verificam posição, altura, bases, UVs, tiles, normais e todos os vértices
produzidos pelo desenhador real, reexecutam com outra fase/yaw e conferem
a mesma caixa física antes/depois. Testes também retiram uma metade da
cama e rejeitam estado de sono distante. Gate Windows isolado.

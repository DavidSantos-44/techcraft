# Reprodução de cavalo — núcleo de regras, não ativado
Servidor oficial 1.21.1 SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c,
mappings 03f8985492bda0afc0898465341eb0acef35f570. Arquivo e JAR interno
sem áudio; inspeção factual de métodos selecionados e descarte do material
temporário. A alimentação de AbstractHorse aplica primeiro o amor
dos itens dourados (adulto domesticado e não em amor), depois cura,
crescimento de potro em segundos×20 e temperamento. As 7 comidas foram
verificadas. O overload de ageUp usado pelo cavalo não adiciona forcedAge.
Cavalo pai deve estar saudável, domesticado e adulto em amor, não
montado nem montando. Amor 600 ticks, pais entram em cooldown 6000
após reprodução, potro inicia -24000, XP 1..7 no gamerule de loot.

Herança de variante: 4/9 de cada pai e 1/9 sorteia entre sete; marcas
2/5 de cada pai e 1/5 sorteia entre cinco. O teste percorre 1575
combinações primitivas e verifica chamada em ordem, limites, identidade
dos pais e ausência de XP quando não houver filho confirmado. Não
deduz idade ou cor de identificador do potro comum; em particular
o demonstrador visual aprovado de Alazão continua isolado.

O núcleo ainda recebe atributos e consumo do chamador. Faltam atributos
individuais (saúde, velocidade, salto e herança), navegação/goal dos
pais, collision/scale de potro, registro e save nativos, inventário/uso,
eventos de XP e visual real, além de burro/mula. Não afirmar reprodução
jogável até passar prova App e tela. Nenhuma mudança no perfil normal.


## Atributos individuais
Auditoria oficial adicional de generateMaxHealth/generateJumpStrength/
generateSpeed e createOffspringAttribute: saúde inicial 15 + draw8 +
draw9; salto base 0.4f promovido e três double×0.2; movimento base
0.45f promovido e três double×0.3, soma×0.25. Limites de herança são
armazenados como float e promovidos. Seleção de descendente usa
pais limitados, média, amplitude abs(a-b)+2×0.15×range, ruído da média
de três doubles menos 0.5 e reflexão única em limite. Ordem saúde,
salto, movimento. Testemunho Java independente de 38.400 combinações
gera SHA-256 ad44fd4f079daf1d42ed4167ae5aceb99327b743ede9ba9d3bd84dec909a0f81.
Ainda não liga as características ao corpo registrado nem altera
velocidade/jump do cavalo atual. Sem arquivo Java original retido.

## HLF1, carrier de vida nativa e alimentação no App
Registros esparsos indexados por HorseId existente, idade, amor,
fenótipo e atributos explícitos, fase de 20 Hz por dimensão; legado
sem extensão permanece byte por byte. Recusa vida sem corpo, duplicata,
idade/atributos inválidos, potro com sela/armadura e arquivo antigo
que tentaria reinterpretar HLF1. Morte elimina registro só do corpo vivo,
tombstone legado preservado; não cria corpo/fenótipo só pelo ID.
A alimentação real usa os seis alimentos já presentes no registro
(exceto feno, que precisa de bloco/item/receita próprios, não inventado).
Débito somente após proposta válida; potro cresce, amor e idade
contam em chunks ativos, pausa não avança, HLF1 persiste fase e atributos.
A prova injeta dois corpos em mundo novo descartável e usa mouse/uso
real para alimentar, reabre duas vezes. Não cria descendente, não muda
caixa de colisão do potro/a aparência ordinária, não liga atributos
a física de montaria ou spawn natural. Feature permanece opcional.

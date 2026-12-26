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

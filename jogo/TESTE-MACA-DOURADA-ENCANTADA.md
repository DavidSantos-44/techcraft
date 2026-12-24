# Maçã dourada encantada — item QA reservado 797

Referência auditada Java 1.21.1 (arquivo de evidência prévio,
sem distribuir bytecode/dados) Foods.ENCHANTED_GOLDEN_APPLE:
nutrição 4, saturação 9,6 (modificador 1,2); duração de
Regeneração II 400 ticks, Resistência I 6000, Resistência ao fogo I
6000, Absorção IV 2400. Usa alimento sempre possível mesmo com
fome cheia e pilha 64. Não há receita nem aquisição inventada.

O núcleo reutiliza os quatro efeitos, cadência de 32 ticks e
o footer ABS1/EPH1 existente, sem nova versão de save. Limite de
absorção 16 pontos; reconsumo não acumula 32, maçã normal não
rebaixa IV. Leite limpa efeitos/escudo. A integração futura deve
preservar V92 (efeitos ocultos da base Geral20); esta branch isolada
não afirma paridade de sobreposição, nem de todos os tipos de dano.
O App e o núcleo medem consumo, dano reduzido, expiração, imunidade
ao fogo/lava, save e reaberturas. HUD existente suporta 16 pontos.

O ícone vem da instalação original, primeiro caminho
`item/enchanted_golden_apple` e alternativa `item/golden_apple`;
usa atlas de sprite dos itens, sem tocar tiles dos blocos. Não
improvisa glint. A fixture comprova caminho local; não é imagem
do usuário nem avaliação visual.

## Fonte de loot: não habilitada em mundos normais

A tabela real de aquisição não está no conjunto de referência
local disponível nesta bancada. Em consequência, resolvedor
normal NÃO converte o item para loot/receita, nem injeta alternativa.
A fixture sintética apenas prova que um opt-in de teste converte
o ID quando explicitamente autorizado. O teste ignorado
`TECHCRAFT_JAVA_REF=<jar local> cargo test --lib enchanted_golden_apple_audit_real_chest -- --ignored`
exige a entrada no templo desértico e conversão integral de sua
tabela real, além de um resultado positivo em 65.536 sementes.
Não foi executado nesta bancada; item fica QA até fonte aprovada.

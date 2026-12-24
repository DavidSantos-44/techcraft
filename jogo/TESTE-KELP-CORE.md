# Alga e alga seca — núcleo QA isolado, Java 1.21.1

## Evidência de referência e limites

- [Mojang, Taking Inventory: Kelp](https://www.minecraft.net/en-us/article/taking-inventory--kelp) (2020): colheita em cadeia vertical, implantação em água fonte ou em queda, formação de fonte pela alga, chance de compostagem de 30%, forno e alimento de consumo rápido.
- [Mojang, Block of the Month: Dried Kelp](https://www.minecraft.net/en-us/article/block-month--dried-kelp) (2023): forno, defumador e fogueira; alimento de 1 fome; compactação de nove algas secas; combustível de 200 segundos, 20 operações.
- [Yarn 1.21.1 KelpBlock](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/net/minecraft/block/KelpBlock.html) e [constantes da mesma versão](https://maven.fabricmc.net/docs/yarn-1.21.1+build.3/constant-values.html): GROWTH_CHANCE 0,14; MAX_AGE da classe ancestral 25. A auditoria anterior local de GrowingPlantHeadBlock confirma idade de colocação 0..24, teste aleatório quando idade inferior a 25 e incremento de idade. Foods.DRIED_KELP da referência anterior confirma nutrição 1, saturação 0,6 e duração rápida de 16 ticks.

Recorte conservador: suporte específico da alga, crescimento em água lateral, efeito de farinha de osso, renovação de cabeça e lógica de fonte/proveniência em chunks não estão comprovados por classe específica nesta bancada. Planner puro cobre apenas fonte/queda e entradas já validadas, sem mutar World. Nenhum crescimento, placement ou geração comum foi ativado. Nenhum BlockId alocado ou registrado: os códigos semânticos KLP1 não são IDs de bloco. Um futuro formato DVXL exige mapa de IDs compartilhado, versão livre, claims e prova de persistência. A probabilidade de compostagem é registrada como referência, sem inventar composteira onde não existe sistema.

## Núcleo de processamento

Feature experimental-kelp-core opera somente **sem render**, para impedir exposição no App ou em builds comuns. ITEM971/972/973 são aliases temporários QA do núcleo antigo, não uma reserva definitiva; não são registrados no default/render. Com feature QA, são materiais de teste, bloco seco ainda sem places. Registro/receita compactação 9→1, consumo de alga seca em 16 ticks, combustível de fornalha de 200 s sem contaminar geradores/máquinas. Nenhum save/pacote de jogo. Arte apontada para os arquivos Java locais, não embutida; não valida animação/modelo colocado.

As três receitas de cozimento só são aceitas da fonte local, entrada exclusiva alga, saída exclusiva alga seca ×1, tempos 200/100/600 compatíveis com os relógios existentes; XP de forno e defumador obrigatório e lido da fonte, não inventado. Fogueira aceita fonte válida sem food flag para alga crua; XP não é concedido por esse sistema. Não há fallback de cocção. Receita de descompactação só é aceita se existir na fonte local; a auditoria ignorada exige nove algas secas. Fixture de teste usa XP deliberadamente distinto entre forno/defumador, não é alegação de valor original 1.21.1. Duplicatas para kelp são recusadas.

## Provas

cargo test --locked --no-default-features --features experimental-kelp-core --test dot_kelp_core -- --nocapture --test-threads=1

Fixture: 26 idades, 1 corpo, cadeia de 26, fontes/queda e veto de entradas não conhecidas, 3 receitas locais de máquina, 3 rejeições de dados inválidos, 20 itens por bloco combustível em forno e defumador, 600 ticks na fogueira, compactação 9→1, consumo no tick16. Nenhuma gravação ou edição de placement de alga.

cargo test --locked --no-default-features --test dot_kelp_core --test dot_comer

Default: IDs e combustível/receita ausentes, regressão de alimento normal.

TECHCRAFT_JAVA_REF=<arquivo local> cargo test --locked --no-default-features --features experimental-kelp-core --test dot_kelp_core kelp_real_java_1211_recipes -- --ignored

Opt-in exige o JAR original fornecido pelo jogador, sem baixar/embutir nada; não foi executado nesta bancada. Próxima etapa requer prova de regras específicas da planta e mapa de IDs e formato seletivo para novo conteúdo, não esta bancada como prévia.

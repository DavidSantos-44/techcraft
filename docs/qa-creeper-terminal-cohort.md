# Creeper: efeito final em App real, bancada isolada
Combina o relógio concluído, a seleção de células imutável e a admissão de
saúde do jogador em uma execução descartável assinada, sem mudar o caminho
normal. A exposição é medida antes das edições; a lista de células é validada
inteiramente antes de qualquer escrita. O efeito Keep explicitamente não
altera terreno, Change só admite o subconjunto simples já auditado. Material
desconhecido não se transforma em ar. Fila de luz/mesh/fluidos/redstone
recebe as edições reais. O jogador usa o DamageWindow local da bancada.
Não é prova de geração/IA completa, escudo, Blast Protection, outras entidades,
loot, relógio global compartilhado nem efeito em jogo normal. A borda da
geometria ainda é f32 do motor. Nenhum asset incluído.

R2 mantém a prova anterior e acrescenta receptor distante: ausência
comprovada de receptor ao alcance não veta terreno. Cobertura desconhecida
continua recusada. A regra Keep não calcula plano de terreno desnecessário.
O modo descartável usa tabelas JSON sintéticas locais (não yields Java);
catálogo incompleto ou limite de arquivo de itens atingido recusam antes
de qualquer efeito. Tabelas completas geram itens reais uma vez, mantidos
no save e reabertura. RNG de fixture e regras explícitas não certificam
RNG do jogo original nem autorização em mundo normal.

R3 prepara o estado do escudo/vida/janela do corpo real em snapshot
descartável antes de publicar qualquer alteração; catálogo/célula recusados
não publicam desgaste. Segunda execução após reabrir, com uso real na mão
secundária e relógio real, exige desgaste correto, zero HP, janela de
20 ticks com último dano zero e movimento separado. Snapshot é somente
bancada assinada, não desempenho aprovado nem hook comum. Ainda faltam
atributos encantados equivalentes, outros receptores, regra e RNG do
mundo e a janela compartilhada de todas as fontes.

R4 mantém as três provas e inclui a aquisição real do alvo jogador,
retenção com parede e soltura no 31º passe sem visada. Float JUMP
concorre com Swell MOVE: ambos podem correr, o recibo de pulo em
líquido profundo soma 0,04f32 promovido a f64 no eixo vertical em
blocks/tick (motor usa blocks/s). Referência factual confirmada em
LivingEntity.jumpInLiquid e JumpControl, sem áudio, temporários
removidos. Prova mede apenas o impulso real do relógio, não uma
trajetória de física de fluidos. Nível de lava comprimido desconhecido
não publica tick parcial; no seco solta Float. Reabertura preserva
corpo confirmado e reinicia seletores transitórios. Não é ativação
comum: pathfinding, HurtByTarget, gato/jaguatirica, prioridade,
relógio de física real, efeitos globais e política desconhecida
continuam em aberto.

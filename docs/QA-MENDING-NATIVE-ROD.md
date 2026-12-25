# Aquisição de vara com Reparação — QA isolado, sem ativação normal

A distribuição de tesouro usa a prova Java 1.21.1 registrada em
`QA-ROD-TREASURE.md`: mesmo pool completo de cinco encantamentos, pesos,
níveis, sequência de seleção e desgaste. Se houver Mending e nenhuma
maldição ainda não representada, a vara é materializada no carrier XEN
nativo com todas as combinações de Sorte/Isca elegíveis e Inquebrável.
Não há segundo sorteio, substituição por outro item ou duplicação de
metadados ICM1. Maldição de desaparecimento e durabilidade zero continuam
recusadas. O RNG do TechCraft não é a sequência interna do Java.

O port usa a sala assinada de pesca T existente. A vara nativa captura
os níveis de Sorte/Isca no lance, mesmo relógio de céu seco e aberto,
busca de loot e desgaste; com Mending equipada, o XP da captura vira
um orbe no runtime nativo, que repara durante a coleta real. A posição
e trajetória exatas do orbe Java ainda não foram auditadas; preserva-se
a implementação de XP já existente. A captura permanece no fluxo
próprio de inventário da sala, não simula todos os detalhes da trajetória
Java do item. A vara ICM1 antiga conserva a transação anterior de XP
direto e não adquire uma segunda representação.

Prova local: busca determinística de testemunhas somente no probe, clique
real de pesca, recompensa do sorteio, reabertura, equipar pelo inventário,
novo lance e captura, desgaste, salvar/reabrir com orbe não coletado,
coleta real e reparo, reabertura mantendo metadados e sete linhas ICM1.
Marcador e manifesto inválidos, execução comum e fonte descartável
intacta são testados. O multiconjunto de claims exige que cada nova
vara exista em inventário, baú ou drop certificado; o writer XEN nativo
continua recusando outros carriers. Sem relaxar validação de ICM1.

Limites: não habilitado em mundos comuns, sem livro de Reparação natural,
sem nova distribuição de pesca fora da sala, sem circulação para portais
ou estações não certificadas, sem equivalência de RNG ou todos os
itens/encantamentos Java. Nenhum asset de terceiros empacotado.

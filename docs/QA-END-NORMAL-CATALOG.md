# N — mundo novo com catálogo do End local, não fallback legado

Base `ac535057fb97489c89e0d4e28970a825f4c812ed`. Auditoria, QA apenas.

O End legado gera ilhas e um baú de recompensa; um save legado já
existente continua assim, por design. Não converter/sobrepor seu End
nem adicionar uma segunda recompensa. O ECP5 nativo persiste o plano
verificado e reabre sem o JAR. A cena procedural descartável em T não
prova geração nativa em N. A captura de David não contém identidade do
save/lançador, logo não se pode atribuí-la a um catálogo específico.

Causas concretas: `Jogar-Geral -MundoNovo -CheckOnly` aceitava nove
texturas PNG sem conferir NBT; `end_ship_jar` só descobria 1.21.1 sem
override, embora Java 1.21.8 explícito já fosse lido; `require_ship`
dependia da feature e, se build errado, strict podia cair no legado.

Correção focal:
- 1.21.1 primeiro em todas as raízes locais, depois 1.21.8. Nenhuma
  versão arbitrária descoberta automaticamente em N; pin/override
  autorizado continua absoluto/explicito. Override inválido não muda
  silenciosamente de referência. A prova não garante compatibilidade
  de toda instalação 1.21.1/1.21.8: valida o catálogo selecionado.
- `--techcraft-end-catalog-check <jar absoluto>` no exe normal somente
  com feature: usa `load_baked_catalog` real, 20 peças × 4 rotações,
  leitura apenas, antes de cwd/log/save. Recusa textura-only, JAR
  ausente/corrompido ou build sem feature. `CheckOnly`, preparação e
  processo de prova N exigem o resultado; lançamento comum avisa e
  deixa abrir mundos existentes se falhar. O worker real por seed
  continua necessário; um catálogo válido não garante rota/navio.
- Menu strict exige feature ativa e prova do worker: recusa antes de
  criar save ao falhar; nenhum fallback legado em strict, nenhum
  novo formato, ID, prêmio ou alteração do gerador.

Validação: fixture inteiramente sintética existente, sem copiar arquivos
Mojang. Gate Windows verifica launcher N real com 9 texturas + NBT vs
textura-only; App entra em `PendingAction::Create`, recusa override
inválido, descobre 1.21.8, cria ECP5, retira fixture, reabre/portal/
coleta uma élitra e reabre novamente, 2 baús e legado intacto. Também
executa mesmo App sem feature para comprovar duas recusas. A referência
real do Acer e a aprovação visual só David pode confirmar depois.

## Descoberta automática com pin incompleto

Somente N sem `TECHCRAFT_JAVA_REF` explícito: tenta pin autenticado,
pins A/B locais e instalações 1.21.1 antes de 1.21.8, com o mesmo decoder
read-only para cada candidato. Pin/texturas inválido para o End não
bloqueia a outra instalação local; não sobrescreve pin/JAR. Se nenhum
catálogo for válido, conserva a primeira fonte de texturas compatível
para abrir saves antigos, mas strict recusa criar. Escolha explícita
nunca é trocada automaticamente. O teste Windows coloca pin
texture-only e 1.21.1 incompleto com 1.21.8 íntegro, depois ambos
íntegros (prioridade 1.21.1), e override ruim com ambas válidas (recusa).

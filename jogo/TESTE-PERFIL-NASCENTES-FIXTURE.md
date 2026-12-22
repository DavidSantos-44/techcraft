# Protótipo persistente de identidade do perfil de nascentes

Ramo de prova isolado desde `ebd02370` (matriz e rota comprovadas).
**Não é alteração do schema DVXL, menu, mundo comum ou gerador.** O módulo
é compilado somente em testes com feature experimental. Nenhum código
executável de jogo chama o envelope. O piloto eb7ec377 fica intacto.

## Critério definido antes de executar

1. Envelope fixture SPR1 contém versão, identidade do perfil/receita base,
   solver, identidade do mundo, seed, tamanho do payload, payload DVXL
   do codec atual (bytes intactos) e checksum SHA-256. Negativos: versão,
   tipo, geração-base, solver, world_id incorretos; payload adulterado
   com/sem hash atualizado; truncamento e comprimento grande demais;
   seed incorreta e save Legacy recusados. Save controle Legacy byte a byte.
2. Diretório descartável canônico `mundo-nascentes-perfil-piloto` somente.
   Profile+payload são publicados juntos no mesmo arquivo do protótipo;
   temporário válido não é automaticamente o último save. Interrupção
   antes de rename deixa antigo arquivo legível, pendência impede gravar
   outro sobre ele, retomada explícita valida conteúdo; temporário
   corrompido não publica. Teste não representa corte de energia real de
   disco, flush de diretório, writer concorrente ou ameaça de symlink race.
3. Seed0 piloto real: duas fontes/93 writes em três chunks; salvar e abrir
   envelope com codec DVXL. Simular remoção dos dois blocos-fonte e aviso
   ao fluido (mesma operação de bloco/notify, não interface de balde),
   salvar 10 ticks depois, reabrir, comparar cada bloco dos chunks editados.
   Recomputar proposta determinística de nascente da mesma seed; os três
   chunks editados devem vencer e rejeitar publicação; 22 novos chegam,
   respostas com world_id diferente e época antiga recusadas (44 total),
   filas chegam a quiescência, duas fontes não ressuscitam, terceiro save
   reaberto confirma. Sem alterar o mundo controle.
4. Compilar núcleo sem feature experimental: gerador padrão intacto.

Este protótipo prova um envelope de laboratório com payload real e teste
atômico de interrupção: não é autorização para atribuir um novo número ao
DVXL nem escolher usuário/direção. A etapa futura de provider ainda deve
provar identidade multi-tile, cache, workers em voo e integração App,
perfil por mundo real, migrations e limites do armazenamento. A receita
base é fixada no `eb7ec377` e solver V1 apenas para fixture. Para o perfil
final, a geração-base precisa versão independente da branch e compatibilidade
explícita. Não usar em mundos existentes ou para substituir um save real.

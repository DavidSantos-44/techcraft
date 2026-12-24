# QA local: fechamento causal da iluminação (#152)

Pai G23 `0c06f9374d926f0bdabd97282db5af09d83fc676`. Feature
`qa-light-boundary-closure` e flags separadas
`TECHCRAFT_QA_LIGHT_CLOSURE=1` e `TECHCRAFT_QA_DIRECT_SKY=1`.
Sem feature não muda luz/fila normal; com feature mas flags zero mantém
luz antiga. Não inclui assets, não altera água/cadência/mesh/modelos, save,
shader, atualizador ou budget de 0,5 ms. Não é aprovação visual/FPS Acer.

## Causa reproduzida

A fase 1 semeia apenas fontes internas e externas ao grupo; a fase 2
relê as bordas da fase 1 mas jamais as novas bordas da fase 2. No grupo
2×2 uma fonte emissora15 no canto (15,128,15) ilumina (16,128,15)
com14, mas (16,128,16) fica0, esperado13. Oráculo independente por
distância Manhattan em ar: 819/262144 células erradas; fila0.

O céu direto também tem um erro separado: todos os voxels da coluna
são preenchidos15, mas somente o mais baixo entra na pilha. A propagação
não percorre novos valores iguais15, então uma abertura alta e estreita
não semeia lateralmente a altura inteira. Sob teto contínuo com uma
abertura de coluna, 15232 células ainda erram mesmo corrigindo a borda.
O toggle próprio semeia apenas intervalos distintos de altura entre
pares adjacentes da coluna, propagando o nível atenuado para destinos
transparentes; nenhum percurso de materiais/arte foi modificado.

## Solução de bancada

Fila deduplicada de chunks; cada unidade recalcula dois canais em
rascunho com as últimas bordas reais ou rascunhos, nunca publica fase
intermediária. Cada face efetivamente alterada acorda só o vizinho
residente que a consome. Não é expansão de halo: o trabalho segue
diferenças de sinal até o ponto fixo. Em geometria imóvel, qualquer
travessia horizontal entre chunks perde ao menos um nível, portanto
nenhum ciclo sustenta luz sem fonte. As sementes reais e perdas são
as do kernel existente. O conjunto pode crescer por dependência, sem
promessa de limite global de cardinalidade; a drenagem continua
limitada a uma unidade mínima por frame dentro do orçamento antigo.
A publicação é por unidade de troca dos vetores já calculados.

O caminho síncrono legado continua atualizando imediatamente e
registra reparo quando detecta efeitos na fronteira. A fila opt-in
corrige o estado final, não elimina todo possível transiente visual
da chegada síncrona. Geometria/arrivals concorrentes invalidam
dependências alteradas. A fila não muda regras de fluidos.

## Verificação

Teste independente `relight_corner_152`: 2×2, budgets 1/4/8,
emissor e céu sob teto, fechamento da abertura, remoção da fonte,
backlog zero e sem 14→0→14. Oráculo bloco por distância Manhattan
e céu por distância horizontal. Matriz seed7 adaptada da fixture
pública commit 7d6825cbb00bd247cab8d3c9f000449cac7305d2, com mesma
geometria 169 chunks, duas fontes (184,30,59)/(217,29,61), 21 writes,
três controles, 55 cenários e agendas 0/1/2/4/8 por tick, cruzadas.
A comparação original conserva vetos de histórico, footprint, bloco,
corrente, metadados, luz de superfície, codec e quiescência.

### Medição final Linux release (mesmo binário, execuções sequenciais)

| Critério | Flags=0 | Fechamento + céu direto |
|---|---:|---:|
| Matriz de chegada correta | 47/55 | 55/55 |
| Backlog ao final | 0/0 | 0/0 |
| CPU relight soma dos 55 casos | 22.732,954 ms | 17.555,675 ms (-22,8%) |
| CPU relight P95 por caso | 761,648 ms | 479,764 ms (-37,0%) |
| Tempo total dos 55 casos | 40.350,387 ms | 36.912,789 ms (-8,5%) |
| Reavaliações/fases de chunk computadas | 210.547 | 148.674 (-29,4%) |
| Despertares via diferença real de face | — | 3.263 |

As contagens de fases antigas e reavaliações novas são contabilizadas
no ponto de trabalho computacional; não são a mesma unidade semântica.
Trocas de vetores de publicação não entram nessa contagem, mas o tempo
de relight inclui o custo total das chamadas. No controle ocorreram oito
diferenças incluindo o testemunho exato (159,173,-17); todas as 55
provas do candidato terminaram sem veto. O critério prévio de custo
de no máximo +10% sobre o mesmo binário foi atendido.

Reproduções mínimas no kernel completo: bloco diagonal 0→13,
819→0 células diferentes; céu diagonal 0→13 e 26.971→0 células
diferentes em 132.096 sob teto (somente fechamento, sem a semente
lateral de céu, ainda deixa 15.232). Três budgets 1/4/8. Remoção de
fonte durante rascunho e unload/reentrada, nos dois modos, luz
14→0 sem voltar e sem backlog. Teste de gravidade com edição
durante relight também passou na bancada local.

Não é prova de frequência de nascentes nem autorização para relaxar
veto. Não substitui gate Windows ou teste visual Acer. Mantém piloto
e modo normal desligados; publicação somente ramo QA.

## Delta do contrato de notificações não seletivas

`process_light_units` e o caminho não seletivo mantêm a notificação
do grupo inteiro, incluindo canais que ficaram byte-idênticos. O
rastreamento é deduplicado, residente e entregue na própria unidade
que encerra o lote mesmo quando não há rascunho a publicar. A caixa
de notificações só é instanciada em `!FOR_MESH`; o caminho seletivo
continua notificando apenas alterações e não executa o rastreamento.
Não mudou nenhum cálculo de luz, água, orçamento ou fila seletiva.

O teste histórico de reentrada/edição conserva backlog inicial 4 e
interrupção após 2 unidades no legado; o fechamento conta trabalho
real, interrompe após uma unidade com backlog positivo e, no recorte
fechado de dois chunks, permite 32 unidades (15 níveis por região
mais duas publicações). Resultado Linux: 19/32 nas duas situações do
fechamento, 4/8 no legado; 2 notificações exatas, 14→0 e sem ressurgir
em nenhum passo, backlog final0. Suite integral `agua_vanilla`: 26/26
em ambos os modos e um teste de medição manual ignorado em cada.

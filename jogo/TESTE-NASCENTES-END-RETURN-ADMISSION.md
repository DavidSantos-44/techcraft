# QA: admissibilidade de retorno do End

Primeira etapa, não transação completa. O guard consulta somente a dimensão
inativa na mesma sessão, seed e footprint do corpo+apoio no spawn existente.
Ausência não vira ar/fundo/terreno procedural. Retorna Pending com até quatro
chunks, Veto para recusa conhecida/destino inválido, Ready apenas com apoio,
corpo livre e regiões residentes. A edição residente tem precedência sobre
um certificado antigo. Não cria posição ou piso alternativo.

No App QA instalado, sem destino admitido, o retorno não chama swap, não
toca áudio/pose/velocidade/inventário/stream_epoch e nem abre Loading. A trava
normal de portal requer sair/entrar novamente. A casca comum conserva a
sequência anterior. Nascentes comuns permanecem desligadas.

A fixture do App verifica 3 recusas Pending, Veto ausente, igualdade de
snapshot DVXL, leitura do codec (origem), injeta explicitamente Ready na
dimensão inativa, troca uma vez, preserva inventário e pose de destino e
reabre o codec (destino). Não é teste de reabertura de perfil real ou de
entrega automática off-thread.

Bloqueio concreto: insert_ready descarta Spring Events quando End ativo.
Não há rota certificada para inserir no mundo inativo, nem associação
persistida que reate o canal ao reabrir; replace_city_profile retira a lane
em qualquer troca de save. Uma próxima transação precisa associar tickets
a identidade/revisão/época/dimensão, guardar coorte fora do mundo até
verificação, cancelar ao sair do portal/salvar/trocar de save, nunca aplicar
resposta antiga, guardar/revalidar destino e garantir edição residente.
Não reclassificar Veto, não substituir por geração seca, não usar só seed
como identidade, não persistir nova fila sem projeto de formato.

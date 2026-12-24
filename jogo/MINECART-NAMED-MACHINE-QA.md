# Identidade do carrinho dispensado — laboratório TVN1

Recorte independente sobre 2e3c62a, readapta o codec privado e App
test-only verificados anteriormente em 2e5a80d3. Nenhuma nova versão
DVXL, nenhum registro CRT1 alterado, nenhum runtime T novo ou pacote.
A sessão de nomes exige assinatura do root e sala/seed/blocos conforme
o perfil TVN1 original; somente testes podem ativar a entrada App.
O modo de carrinho comum da máquina (T autenticado) permanece
separado e recusa nome. Fora da sessão test-only nenhum nome é admitido.

A máquina seleciona pilha real, valida a igualdade integral com carrinho
canônico + nome, e valida ID disponível no Ledger tipo/dimensão/id
antes de criar o carrinho no CartFleet. Nenhum nome original pode ser
perdido ou inferido por coordenada. Débito da unidade continua na
transação original da máquina, mesmo com jogador em Creative; fallback
preserva pilha nomeada na ejeção. O ledger de Creative do jogador não
é acionado pela máquina. Ataque real recupera o nome; capacidade de
drops checada antes de remover. Outros componentes não representados
continuam recusados. Não altera dano/rail/colisão/yaw.

Codec TVN1 original conserva o DVXL interior integral, guarda nomes
por ID/dim/tipo, rejeita leitura normal e valida multiset de slots
reconhecidos, incluindo inventário de dispensador e drops via
dimension_component_claims existente. Reabertura sem registro vivo
retorna o DVXL interior, sem versão adicional ou alegar compatibilidade
cruzada. A gestão de carriers opacos, renomeação durante sessão,
launcher e integração em jogo comum ainda não é promovida.

Teste: duas pilhas com nome igual viram IDs distintos; outra unidade
permanece no dispensador quando o primeiro carrinho ocupa o destino.
Segundo carrinho em Creative ainda debita, fallback mantém outro nome;
save durante pulso, duas reaberturas, ataque real de ambos, falta de
drop recusa save e mantém bytes originais; recuperação completa
retorna magic DVXL, resta um item no slot e dois drops nomeados,
backup da origem anterior ao primeiro envelope. Off normal e testes
de jogadores/codec anteriores são parte da mesma validação.

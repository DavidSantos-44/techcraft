# Produtor de coorte sob demanda (QA exclusivamente)

Critério: o App deve enviar Pending de um tile ainda sem prova, iniciar
exatamente uma certificação separada, não retornar fallback e despertar
o planner somente por snapshot integral. O produtor aceita apenas o
tile leste da coorte seed 0, já demonstrado pela prova de dez chegadas
em duas direções e estado frio. Não se extrapola para outros tiles.

- Fila 1 e limite global de uma thread de certificação. Deduplicação por
  estado atômico da coorte, identificada por mundo, seed, receita,
  época de perfil e revisão. O cache é o snapshot imutável da lane.
  O canal de resposta continua com o limite anterior, de 16 tickets.
- Cancelar não bloqueia o frame, impede entrega posterior e encerra uma
  thread ociosa. Uma prova em curso ainda precisa terminar: o limite
  global evita acumular essas provas. Isso não é cancelamento
  cooperativo dentro do algoritmo. O mecanismo de epoch/serial da lane
  continua protegendo solicitações individuais.
- A associação descartável SPR3 contém a época do perfil, revisão 1,
  envelope SPR2 e checksum. A verificação usa o descriptor certificado,
  identidade explícita (não seed isolada) e payload DVXL validado.
  Não existe save/menu novo no jogo, reabrir normal não instala
  automaticamente o provider. A recomputação independente de coorte em
  SPR2 continua como fixture anterior; SPR3 demonstra o vínculo e a
  recuperação dos bytes somente na bancada.
- Nenhuma física, orçamento aprovado, textura, seed, nível de rio ou
  controle normal muda. Pending de outra região fica Pending, não
  indica mundo vazio. Veto de prova não fabrica terreno.
- Prova real no worker e progressão do App são medidas separadamente:
  custo de planner/inserção ociosa durante a prova, não FPS nem tempo
  integral de frame. O custo alto de prova torna o provider inadequado
  para streaming geral por ora, independentemente do custo de poll.

Teste: primeiro preparo piloto original, depois 25 Pending reais pelo
planner do App, dedup 24, um worker; uma posição residente é introduzida
explicitamente para controlar a precedência de edição (não fallback
do provider); chegada das 24 outras posições; remoção de duas fontes
iniciais; associação e reabertura dos bytes sem substituir o save.
Negativos de identidade, corrupção, truncamento e cancelamento.

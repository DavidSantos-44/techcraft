# Coorte regional — prova de chegada pela casca real (somente teste)

Parte de `dot/qa-nascentes-provider-region`. O provider continua indisponível
no executável comum. Esta bancada percorre o mesmo canal/planejador/inserção
do App com terreno preparado **antes** de iniciar os pedidos. Não é solução
para selecionar novos tiles em streaming normal ou persistir o perfil.

Dois mundos descartáveis de seed 0: controle via criação normal e piloto
de nascente via publicação real. Uma coorte verificada de 50 chunks em duas
regiões contém 155 escritas; 62 pertencem ao vizinho leste. Para controlar o
ensaio, ambos usam raio 2 e 1 pedido em voo — não altera o preset Bonito de
David. O worker de teste recebe os 50 chunks conhecidos, não inventa/faz
fallback em região desconhecida. Cada resultado entra pelo caminho real
`plan_streaming -> GenerationPool -> insert_ready`, com os mesmos hooks de
chegada do jogo. São 25 pedidos para a região vizinha, cinco ticks de água
por chegada, mais 1.200 ticks após a última chegada. Compara-se:

- conjunto ativo, solicitação de malha nos 25 chunks, histórico de alterações a cada tick (incluindo repetição),
  e nenhuma alteração da footprint;
- quiescência, metadados de rios/aquíferos, luz superficial e todos os voxels
  dos 25 chunks da região vizinha fora das escritas certificadas;
- saída/armazenamento dos três chunks editados da região inicial, save por
  App, reabertura com esses chunks frios, prime de retorno e outros 1.200
  ticks de água; arquivo de controle permanece byte a byte igual.

Não testa GPU/tela/FPS, IA, combate, physics de movimento, um usuário andando
pelo caminho ou seleção de região desconhecida. O jogador é posicionado no
tile certificado para exercitar os pedidos reais do planejador. Não muda
save comum, atualizador, distribuição de nascentes ou águas aprovadas.

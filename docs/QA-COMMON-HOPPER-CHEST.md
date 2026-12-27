# Funil e baús nativos — validação isolada

`qa-common-hopper-chest` estende o adaptador de funil orientado, sem
alterar a main. O inventário nativo de baú já representava estados
simples e duplos por dois blocos persistidos; agora o funil usa essa
mesma visão em vez de exigir somente o ID histórico CHEST.

- Mapeamento de índice por `ChestView.locate` (ordem canônica do projeto:
  metade esquerda, depois direita). A orientação exata das metades na
  Java 1.21.1 ainda precisa de comprovação independente; o contrato
  atual preserva a ordem do inventário já existente no TechCraft.
- Varre slots em ordem para inserir uma unidade; um vazio anterior
  precede uma pilha compatível posterior. Para extrair, testa as
  pilhas na ordem de origem até encontrar espaço no destino.
- Ambas as metades precisam estar residentes, recíprocas e conter
  pilhas permitidas. Não cria conteúdo de baú ausente ou inválido.
- Tampa bloqueada não nega automação. Um baú simples ainda não aberto
  só recebe um estado de inventário quando uma unidade entra.
- A notificação original do baú acorda comparadores de ambas as
  metades. Redes legadas com correia/máquina mantêm a guarda de dono.
- Prova no App comum: pares atravessando x=15/16, origem com tampa
  bloqueada, baú simples sem estado prévio, dois funis adotados,
  ordem/contagem, duas reaberturas. Os testes também recusam metade
  ausente/incompatível e pilha inválida na outra metade.

Não prova aparência no Acer, não inclui assets, não ativa coleta de
itens caídos e não promove o adaptador para a configuração padrão.

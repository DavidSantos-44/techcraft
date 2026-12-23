# Provider regional — bancada isolada, não fluxo de jogo

Objetivo: provar uma transição de perfil gerado imutável para um tile adjacente,
sem ressuscitar fontes removidas nem fornecer terreno natural como se tivesse
passado pela preparação. O piloto inicial já tem seu próprio gate. Não é
mudança do gerador, do menu, de saves DVXL ou da água aprovada.

- A identidade da solicitação inclui mundo, seed, epoch e ChunkPos; a resposta
  traz uma referência exatamente ao chunk do provider. A chegada usa
  `World::insert_generated_chunk`, que recusa um chunk já residente/persistido.
- A primeira janela é o piloto de 25 chunks que passou todas as seis provas.
  Uma expansão axial opt-in (distância de cinco chunks) exige proposta natural
  no novo tile. Ausência de proposta é veto, nunca chunk vazio/natural disfarçado.
- A proposta usa o halo imutável da geração, não toma o mundo editado por base.
  Só o miolo 3×3 pode mudar. Conserva todos os handles publicados pelo piloto.
- A prova conjunta usa o mesmo solver e comparador real de chegadas do piloto,
  numa janela de 169 chunks que inclui ambos os tiles: prime de cada lado,
  novo/reaberto, ordem direta/inversa, e prime frio deslocado perpendicularmente
  que exclui ambos os miolos (reaberto, duas ordens). São dez provas, incluindo
  o codec real e invariantes do relevo/luz superficial/água/corrente anterior.
  O piloto original conserva os 1.200 ticks depois da última chegada. Na
  prova da coorte, uma única observação adicional (limite 30 ticks) exige
  igualdade de posição, ID, ordem, atraso e cursor das pendências e
  ambas as filas de luz vazias no horizonte antigo; não encerra a prova
  sem quiescência, não muda a cadência de jogo. Na seed 0 leste, a cascata
  natural do recorte frio invertido ainda estava avançando no tick 1920,
  com 2 posições e 1 tick restante em ambos. Encerrou no tick 1921.
  Testes negativos recusam mesma contagem com ordem, atraso, ID ou luz
  pendente diferentes e conferem que a inspeção não modifica a agenda.
- Apenas depois de passar **todas** as provas o provider oferece os 25 chunks
  adjacentes Ready. Se houver veto, os 25 primeiros permanecem iguais e a
  nova janela continua indisponível; nenhuma publicação parcial. A terceira
  região e pedidos sem prova ficam Pending. A mesma tentativa é memorizada.
- Teste real com seed 0, inicial natural, vizinho leste. O relatório distingue
  uma expansão aceita de um veto com diagnóstico; veto correto não significa
  que a expansão foi entregue. A coorte leste da seed 0 tem 3 fontes e 155
  escritas (62 no novo tile), confirmadas por 10 provas reais; oeste, norte
  e sul da mesma seed foram recusados antes de publicar por falta de proposta.
  Não é frequência do jogo. Testa ainda identidade errada, resposta antiga,
  remoção de fonte, reabertura DVXL e publicação em ordem inversa.

A janela ainda é finita e cara; não se chama no frame, não autoriza a frequência
de nascentes em Java 1.21.1 e não é garantia para expansão contínua. O próximo
passo precisa de um conjunto de regiões persistível e compacto, conflito de
dependências resolvido antes da publicação e navegação real do App. Nenhuma
mudança no player, textura, água externa, pacote ou atualização.

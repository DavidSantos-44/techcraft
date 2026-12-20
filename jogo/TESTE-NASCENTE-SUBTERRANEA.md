# Nascente subterrânea: sonda, não alteração de mundo

A parede de um aquífero preexistente e uma nascente em rocha são casos diferentes. Na referência Java 1.21.1, a nascente tem suporte em cima e embaixo, um único lado aberto e uma fonte de nível 0 que recebe um tick ao nascer. Nesta bancada usamos o subconjunto de materiais que o TechCraft já representa. A busca é controlada, não replica a distribuição de ocorrências do Java.

`cargo run --release --example dot_sonda_nascente_subterranea` procura bocas em cavernas geradas e executa o solver existente por 1.200 ticks. A sonda exclui candidatas que alcançam o limite da amostra, modificam fluidos preexistentes ou sobem além da boca. O teto de 96 novos blocos é um filtro da bancada, não um recorte artificial do fluxo. O jogo normal, a cachoeira aprovada e o gerador de rios continuam intactos.

`cargo test --release --example dot_sonda_nascente_subterranea` verifica a forma e compara os mesmos voxels e níveis de três cavernas em três ordens de inserção/notificação. Não embute dados do Minecraft, não empacota prévia nem abre mundos pessoais.

`cargo run --release --example dot_sonda_nascente_subterranea -- --world PASTA-NOVA` prepara opcionalmente um mundo descartável em Criativo, com câmera no chão seco e uma luz de QA. Salva só as mudanças da nascente e a luz. A mesma rotina recarrega os chunks originais e verifica a queda após mais 1.200 ticks. O pacote Geral 6 não inclui esta sonda.

O gate Windows usa a mesma bancada descartável para abrir pelo menu do App, salvar pela tela de pausa e reabrir. Confere a água em volta por mais 1.200 ticks, a queda na linha de visão da câmera e que o save vizinho de controle não muda. A linha de visão automatizada ainda não equivale à aprovação visual do David.

Um teste de diagnóstico também compara a simulação inteira com uma execução que sai quando a fila esvazia. No cenário fechado, sem chunks novos ou edições futuras, o solver chega ao mesmo resultado nas três nascentes, após 91, 116 e 166 ticks em vez de 1.200. Isso não demonstra ganho de tempo de quadro: montar/copiar o cenário continua dominando a medição. Não se usa esse critério para interromper o fluxo em um mundo aberto.

`cargo run --release --example dot_sonda_nascente_subterranea -- --worker` roda o protótipo em uma thread com um halo completo de 5×5 chunks não editados. A busca é limitada a oito candidatas do chunk central. Só retorna uma proposta ordenada (posição, bloco anterior e bloco novo), nunca a aplica. A saída exige que toda mudança seja subterrânea, longe da borda externa, e que o recorte inteiro não contenha diferenças além da fonte e da água nova. O cronômetro inclui a thread e a prova, não a geração do terreno nem o custo de quadro. O protótipo não roda no streaming e não define frequência de nascentes. Aplicação em mundo ativo ainda exigiria validar a versão do terreno e as dependências do halo.

A triagem lê a geometria diretamente dos chunks imutáveis. Um recorte sem boca não monta `World`, não copia o terreno para o solver e não recalcula iluminação. Com uma boca válida, a prova completa é a mesma. A leitura no halo usa as coordenadas locais também em chunks negativos; vizinho ausente não conta como ar.
O solver monta somente o mundo que pode mudar. O estado anterior e a comparação final vêm dos chunks imutáveis, sem montar um segundo mundo de referência.

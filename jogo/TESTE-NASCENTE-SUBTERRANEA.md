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

`cargo run --release --example dot_sonda_nascente_subterranea -- --apply-qa` demonstra a troca atômica dos chunks preparados em um cache descartável, antes de publicar luz ou malha. O worker conserva referências imutáveis aos 25 chunks usados como prova. Na aplicação, as referências precisam continuar idênticas: uma edição que copie o chunk, nova geração, ausência ou segunda tentativa rejeitam a proposta inteira. O worker copia antecipadamente só os chunks de saída já resolvidos; a aplicação não percorre voxels, não toca saves e não está ligada ao streaming. Um futuro consumidor precisaria recalcular iluminação e decidir como persistir a origem de geração.

`--world-staged PASTA-NOVA` constrói a mesma cena através do cache imutável e da aplicação atômica. A inserção em lote recalcula iluminação antes de escolher a câmera; só os chunks editados são gravados. O teste exige save idêntico ao da bancada direta e abre as duas cópias no menu do App. A prévia Geral 7 já empacotada continua usando `--world`; o modo preparado é só um teste separado, não uma prévia nova.

`--sample-qa` compara 25 tentativas por chunk em cinco janelas fixas. O sorteio de bancada reproduz apenas a faixa de alturas de referência; não reproduz o RNG do Java nem define a frequência final. Uma boca encontrada só conta como aceita se o solver real der a mesma proposta em três ordens e os blocos não mudarem após inserir de novo e rodar 1.200 ticks. Não aplica a proposta a nenhum mundo de jogador.

Sobreposição é um veto à combinação de propostas independentes. Em um par de nascentes da seed 23, 25 posições recebem níveis conflitantes nas provas separadas. A simulação conjunta estabilizou os mesmos 69 voxels nas ordens ensaiadas, mas com 12 níveis diferentes da simples união com sobrescrita. O teste não libera aplicação conjunta em mundo normal.

`--pair-qa` prova duas bocas no mesmo halo fechado: ambas as fontes existem antes do primeiro tick e o solver resolve a interação sem mesclar listas de níveis. O cache só recebe a transação completa se seus 25 chunks ainda forem os mesmos; a margem, o teto de água nova e o terreno preexistente continuam protegidos. Uma origem duplicada ou fora da margem não vira uma fonte solta. A bancada valida a mesma saída em três ordens e após reinserir por 1.200 ticks, sem ativar geração normal.

## Duas nascentes: fronteira de carregamento

A sonda da seed 23 começa com as 69 células preparadas pelo
solver conjunto. O streamer real muda o centro oito chunks,
mantém quatro editados residentes e descarrega os outros 21.
Na volta, os reativa em lotes, entrega o terreno gerado em
ordem inversa e usa as notificações comuns do jogo. O ensaio
exige zero mudanças de bloco, inclusive transitórias, por
1.200 ticks após recuperar a área.

Um estresse separado força a ausência física de chunks editados,
algo que o streamer atual não faz. São seis cortes, seguidos
de carregamento em etapas. Podem ocorrer ajustes de nível
temporários dentro da água já existente, mas nenhuma célula
seca deve molhar e todos os IDs precisam voltar ao estado
inicial. Os testes não ativam nascentes em mundos comuns.

## Duas quedas na mesma caverna

`cargo run --release --example dot_sonda_nascente_subterranea -- --world-pair PASTA-NOVA`
cria o mundo descartável **QA Duas Nascentes**. A dupla da prova de
fronteira não é a dupla desta cena: a queda menor daquela dupla quase
não tem vista aberta. Aqui as duas bocas de rocha ficam em colunas
separadas (seed 23, X14/Y−27/Z113 e X14/Y−27/Z116, como no F3).
A primeira vista abre em X17,5/Y−38/Z115,5. A partir dali, um pulo
para sul leva à segunda vista, X17,5/Y−37/Z118,5; olhe para noroeste.
O ensaio usou a colisão do jogador, sem voo, água no corpo ou escavar
uma passagem. As duas luzes substituem só o piso sólido nas vistas.

O gate confere 8 e 7 pontos das respectivas colunas dentro da câmera,
23 ticks de trajeto e as mesmas 71 células de nascente após salvar,
reabrir e rodar 1.200 ticks. A comparação cobre todo o halo carregado.
A sonda não verifica a aparência renderizada; esta cena fica fora da
Geral 7 e não é ativada em mundos comuns.

O ensaio de menu também abre esse mesmo save descartável, faz a
travessia e usa **Salvar e sair** na segunda vista. Depois de reabrir,
compara posição e ângulo, todos os blocos carregados e a água derivada
das duas fontes contra a geração limpa. Exige terreno intacto por mais
1.200 ticks e confere que o save vizinho não foi modificado.

A sonda de geometria lê as malhas transparentes geradas por seção com
os vizinhos residentes, sem abrir janela. No recorte da dupla, cada
triângulo de água deve apontar para água imediatamente atrás da face;
os 270 triângulos associados à água nova também têm área não nula.
Como controle, ao apagar uma célula sem atualizar a malha, duas partes triangulares
antigas continuam apontando para ela e a sonda as denuncia. Isso não
detecta artefatos de shader, transparência no quadro ou casos fora
desse recorte.

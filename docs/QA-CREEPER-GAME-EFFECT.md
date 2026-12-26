# Creeper — recibo virtual de efeito em entidades e cobertura

Contrato isolado de jogo voxel, sem ativação em mundo comum. Referência factual da distribuição oficial Java 1.21.1 (servidor SHA-1 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mapeamentos 03f8985492bda0afc0898465341eb0acef35f570; ZIP externo/interno sem áudio, temporários removidos).

A inspeção de Explosion e ExplosionDamageCalculator confirmou:
* A consulta de cobertura usa uma grade de amostras sobre a caixa real da entidade, com passo por eixo 1/(2×extensão+1) e recentralização horizontal. Raios de colisão ignoram fluido; fração retorna em f32.
* A distância relativa é medida nos pés da entidade, enquanto a direção da reação usa o olho (TNT primada é exceção fora deste escopo).
* O valor bruto dos pontos de vida é fracionário em f32, não inteiro truncado. Cobertura totalmente bloqueada ainda produz o termo 1 quando a entidade passa pela admissão; o vetor de movimento é nulo. Resistência de knockback reduz somente reação, não o cálculo bruto de HP.
* Fora do limite da potência virtual, ou direção nula, a consulta da entidade não gera recibo.

O módulo calcula a grade em f64 original, usa as caixas e raios reais do motor em f32, rejeita chunk ausente em vez de inventar cobertura. Os testes distinguem ar livre, laje e parede inteira, além de valores fracionários e limites. Isso não prova identidade de raios na fronteira numérica Java, dano efetivamente admitido, encantamentos, dificuldade, aplicação de movimento, destruição de blocos, itens, nuvem ou cabeças. Nenhum desses efeitos foi habilitado ou alterado. A rotina legada continua intacta.

## Células candidatas do efeito virtual (sem destruir)

Auditoria adicional de Explosion e dos dados de propriedades dos blocos na mesma referência oficial sem áudio. O conjunto de direções usa a casca de uma grade cúbica de 16³ células; são 1.352 amostras. Convenções numéricas e ordenação do sorteio foram verificadas contra uma referência independente em Java, com seed fixa e ar conhecido, posições ordenadas e SHA-256.

O adaptador de bloco resolve resistência virtual (diferente de dureza) explicitamente apenas para IDs de jogo auditados: pedra/pedregulho/ardósia/lajes de pedra, terra/areia, grama/cascalho, vidro, tábuas, obsidiana, rocha-base e fluidos água/lava. Blocos desconhecidos e chunks ausentes recusam o plano integral. O plano também guarda os bloqueadores consultados, mesmo quando não selecionados, para recusar estado alterado. A prova em geometria real confirma vidro/terra selecionados, obsidiana e líquido preservados, recusa de material desconhecido e ausência de mutações.

Não há pressuposto de paridade de border/altura Java, RNG global, tabela inteira de materiais, callbacks de blocos, gotas, reações em cadeia ou regra de mobGriefing. Nenhuma modificação de terreno foi habilitada na prova.

## Commit isolado em mundo real, sem shell App

O commit tem uma permissão de terreno explícita, valida todas as células consultadas (inclusive bloqueadores que não seriam removidos) e valida a lista ordenada antes da primeira edição. Só admite IDs simples auditados no Overworld residente; um plano forjado com obsidiana ou material desconhecido é recusado. Escrita usa o setter normal de bloco sem relight individual, preservando o diário de alterações/observadores; o recibo lista posições e blocos anteriores para a futura casca aplicar iluminação em lote, malhas, física e loot. Teste usa mundo real e duas células selecionadas, rejeita regra de terreno desativada e plano antigo/forjado, verifica o diário real e recusa replay. Não ativa IA ou efeito terminal normal, não alega loot/ordenação de callbacks Java completos.
## Admissão do dano virtual do jogador (sem hook global)

Consulta adicional à distribuição oficial, mesmas SHA-1 verificadas, sem áudio e temporários removidos. Os tipos de dano explosion/player_explosion têm escala de dificuldade sempre e exaustão 0,1. O ajuste da entidade jogador é fácil min(bruto, bruto/2+1), normal bruto, difícil bruto×3/2 (ordem em f32), pacífico zero. O tipo não pula armadura, efeitos ou resistência e pertence à tag no_knockback: o movimento do efeito é calculado separadamente da admissão de HP. As tags não autorizam ignorar a janela de dano. Escudo continua uma decisão distinta de bloqueio, não é presumido nesta camada.

O adaptador recebe um relógio transitório DamageWindow comum do futuro chamador e o resultado explícito do escudo. Aplica HP ao SurvivalState real com a redução, absorção e desgaste já disponíveis no motor; o helper compartilhado mantém a rotina anterior de flecha sem alteração de comportamento. Testes de dificuldade, dano fracionário, recusa, movimento separado, escudo, exaustão, armadura real e absorção. Encantamento específico de proteção contra explosão, a rolagem de desgaste completa, regra da direção do escudo, totem e integração efetivamente compartilhada da janela e do movimento ainda não foram validados. Não há ativação em jogo comum.


## Transação de loot local (sem ativação normal)
Candidato separado, usa a mesma pré-validação de células e exige tabela
convertida para cada bloco que seria alterado. A escolha entre rendimento
integral e redução por potência virtual, a presença da entidade causadora e
o fluxo de seeds são parâmetros explícitos: não presume configuração Java
nem substitui RNG global por coordenada fixa. O motor atual ainda usa seu
conversor/RNG próprio. Sem tabela, recusa antes de consumir seeds. Prepara
itens persistíveis em memória e só os insere após confirmar o commit real;
plano antigo não cria drops. Fixture de duas tabelas JSON sintéticas, com
16 unidades, verifica contexto e conversão, não os yields originais Java.
Não altera o comportamento legado ou ativa a frente normal.
## Admissão separada da cobertura
Entidade comprovadamente fora do limite ou com vetor de direção nulo não
é o mesmo que colisão desconhecida. O código diferencia esses estados,
preservando o antigo retorno opcional por compatibilidade. Na fronteira
inclusiva a cobertura é consultada; um alvo fora não exige carregar chunk.
Origem/entrada inválida continua desconhecida. Não altera o caminho
normal; prepara o futuro commit de terreno mesmo sem jogador no alcance.
## Escudo: recibo isolado no item real
Referência oficial Java 1.21.1, hash servidor 59353fb40c36d304f2035d51e7d6e6baa98dc05c,
mapeamentos 03f8985492bda0afc0898465341eb0acef35f570, ZIP externo/interno
sem áudio e temporários removidos. Os tipos explosion/player_explosion
não estão nas tags de bypass de escudo/armadura; a rotina de bloqueio
consulta ângulo horizontal por yaw com pitch zero, produto escalar
estrito e normalização, além de escudo ativo. O caminho novo usa
slot real de ambas as mãos, a ativação de cinco ticks já existente,
dano ajustado por dificuldade, limiar de desgaste de 3 HP, piso+1,
e sorteio por ponto (Unbreaking de item não-armadura, chance L/(L+1)
a partir do JSON oficial). RNG explícito, geometria de yaw do motor;
não se pretende igualdade trigonométrica na fronteira nem RNG global.
Recebimento de valor inválido não modifica a pilha. Desgaste legado
não foi alterado, não ativa o escudo na frente comum de Creeper.

Auditoria bytecode adicional de LivingEntity.hurt (mesmo servidor oficial,
sem áudio, temporário removido): um golpe positivo bloqueado pelo escudo
primeiro gasta o item e vira zero antes da condição de invulnerabilidade.
Se a janela atual está acima de 10, zero não supera lastHurt; a saúde
não muda e a janela permanece. Se está a 10 ou menos, lastHurt=0
e a janela reinicia em 20, mesmo sem perda de HP. O golpe desprotegido
positivo subsequente entra como diferença mantendo a janela. Pacífico
continua zero anterior à admissão. Correção isolada do helper de janela,
não mudar a política de zeros de outros tipos de dano.

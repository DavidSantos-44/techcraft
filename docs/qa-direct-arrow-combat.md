# Java 1.21.1 — escudo e desgaste mínimo em flecha direta

Auditoria por fatos, sem recurso, código Mojang ou áudio incorporado.
Referência oficial 1.21.1: manifesto
https://piston-meta.mojang.com/v1/packages/4716ef683133d703f02d4be1a8cea470c3b60808/1.21.1.json
SHA1 4716ef683133d703f02d4be1a8cea470c3b60808, server mappings SHA1
03f8985492bda0afc0898465341eb0acef35f570, server JAR SHA1
59353fb40c36d304f2035d51e7d6e6baa98dc05c. Os três foram
verificados em RAM, sem reter/distribuir o JAR.

Fatos verificados:
- LivingEntity.doHurtEquipment recebe fonte elegível e dano positivo;
  desgaste pedido = int(max(1,dano/4)). Só equipamento do tipo armadura
  elegível pela fonte recebe desgaste. Unbreaking atua adiante.
- CombatRules.getDamageAfterAbsorb: clamp(pontos-dano/(2+robustez/4),
  pontos*0.2,20), divide por25, efeitos da arma podem modificar a
  fração; multiplicação do dano pela fração que resta. Protection
  soma EPF, Resistance entra antes do EPF limitado a20 e absorção
  depois. O modelo TechCraft já aproxima a mesma fórmula quando não
  existem modificadores da arma; não afirmar ordem de float,
  quebra de armadura, RNG ou admissão temporal globais exatas.
- LivingEntity.isBlocking: uso ativo, animação BLOCK, >=5 ticks.
  Player.hurtCurrentlyUsedShield só pede desgaste se dano>=3, pedido
  floor(dano)+1. Criativo não gasta. Shield bypass/piercing rejeitam o
  bloqueio; ainda não são modelados por este recorte.
- LivingEntity.isDamageSourceBlocked usa posição da fonte relativa ao
  defensor (horizontal, dot), não o inverso da velocidade do projétil.
  DamageSource.getSourcePosition retorna posição explícita ou a
  posição da entidade direta. AbstractArrow.tick despacha contato antes
  de avançar a posição; o projétil é a entidade direta do dano arrow.

Correção estrita das duas rotas reais já existentes: SkeletonArrow e
DispenserArrow. O App usa a posição da flecha antes do passo para
determinar escudo; conserva ângulo/tempo, desgaste e tratamento do
ricochete já existentes. Um contato rasante pode vir da frente mesmo
com componente da velocidade apontando para a frente, ou de trás na
situação inversa. Não confundir direção do movimento com posição.

Flecha direta positiva não bloqueada agora pede ao menos 1 desgaste de
armadura, mesmo abaixo de quatro de dano bruto; a redução legada e
aproximação de Unbreaking ficam inalteradas. A prova física usa peças
sem Unbreaking e sem quebra. A rota de janela global de dano, modificadores
de arma, RNG Unbreaking, outras fontes, ataques agregados de mobs,
folhas de espada e recursos visuais não mudam. Nenhum ID, componente,
versão DVXL, textura, updater ou pacote.

Provas App: ambos os projéteis contra AABB real com origem/velocidade
discordantes; cinco ticks, frontal/lateral traseira, limiar3, armadura
sem desgaste se bloqueado; sete valores brutos por fonte, armadura20,
robustez8, Protection4, Resistance I, sem duplicidade, reabertura
ordinária exata. Chamadas legadas de outras fontes não foram alteradas.

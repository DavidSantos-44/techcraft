# Projéteis em voo v78 (QA)

Referência de estado/identidade: Java 1.21.1
[ProjectileEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/projectile/ProjectileEntity.html),
[PersistentProjectileEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/projectile/PersistentProjectileEntity.html)
e [ShulkerBulletEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/projectile/ShulkerBulletEntity.html).
Não copia código/arte; a trajetória já implementada no TechCraft não é
recalibrada por esta mudança. Corrige perder um projétil ao salvar no voo.

- 13 tipos existentes no EndgameState, além da bala separada do shulker:
  ordem de processamento, posição/velocidade, idade/vida, dano, item da
  poção, sorteio de ovo, flags de recuperação/criativo, alvo implícito e
  origem estável. Bala guarda velocidade/idade/curva/origem e relógio de
  passo fracionário. Dimensões ativas e inativas, sem reativar a outra.
- Origem explícita no lançamento, `ProjectileOrigin`: jogador, `Mob{kind,id}`
  com id u64 congelado, dispensador em posição (sem atacante mob/jogador),
  dragão/wither, ou desconhecida para fixtures. Escudo que rebate flecha de
  esqueleto muda para jogador. Não atribui ao mob encontrado depois.
- PJF1/PRJ1 v78 externo a DVXL suportado, inclusive 70→67→76 abaixo.
  CRC+validação estrutural; contagens limitadas, códigos fixos, floats
  finitos, enum/flags/ordem inválidos recusados. Não entra nos envelopes
  internos 67/70 nem se duplica; ausência de voo mantém bytes legados.
- Gate: 13 tipos +1 bala em 3 dimensões, identidade do atacante ausente,
  relógio exato, 7 alterações com CRC correto rejeitadas e bala do shulker retoma fração de passo com um impacto, sem repetir. Prova cumulativa
  27 rodapés nativos. App dispara flecha real do dispensador, salva no voo,
  compara posição exata do drop contra trajetória contínua, salva após
  impacto; ovo com sorteio positivo real salvo no voo gera 1 pintinho uma
  única vez. Quatro reaberturas, sem munição/ovo duplicados. Regressões
  escudo, arco, esqueleto, água, chefes, animais e máquinas.
- Não acrescenta colisão de flecha de esqueleto contra mob intermediário;
  a origem persistida habilita a frente causal de loot seguinte. Não altera
  taxas, física, altura/qualidade ou atualizador. Não inclui AVN1.

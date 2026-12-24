# Carrier de alvos da bola de neve (QA, não gameplay)

SBT1 é um envelope seletivo exclusivo de QA, sem versão DVXL/BlockId/ItemId novo. Dentro vai DVXL comum ou SBQ1 exato, com seed e geometria assinada da bancada. O corpo comum não pode conter outros atores, nem o mesmo alvo no curral/vila. Leitor comum e leitor SBQ1 isolado recusam SBT1. Sem alvos, devolve os bytes internos exatos. Dois alvos no máximo, origens explícitas Blaze/Cow, IDs privados estáveis 184221/184223, ordem e CRC estritos.

O wrapper é dono de um Mob real, somente leitura fora dele. Origem/seed recompõem estado canônico, e apenas os campos de dano já provados podem mudar. Registro exato de HP, pose, velocidade, yaw, OnGround, HurtTime e HurtByTimestamp. Sem simular AI, deslocamento físico, morte, armadura ou outros efeitos. A futura fase App deve autenticar a capacidade da sala e comprovar colisão/efeitos; este codec não habilita o fluxo.

Java 1.21.1: auditoria factual oficial em RAM, servidor SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mapping 03f8985492bda0afc0898465341eb0acef35f570. LivingEntity grava/lê Health, HurtTime, HurtByTimestamp e outros campos não usados nesta sala. Entity grava/lê Pos, Motion, Rotation, OnGround. InvulnerableTime, lastHurt, tickCount, lastHurtByMob/Player, lastDamageSource e crédito de dono não aparecem no NBT dessas rotas: restauramos janela e atribuição transitórias zeradas, preservando hurtTime/timestamp e motion. Após reabrir, novo hit elegível é Full, não diferença de uma janela inventada.

A prova usa três bolas debitadas, IDs1/2 atingem alvos e a terceira permanece no SBQ1. Uma quarta bola é debitada depois de abrir e prova novo Full3 no Blaze. Duas reaberturas exatas, HP Cow inalterado, posição/velocidade/tempo de hurt persistidos, fonte/ventana/tick transitórios reiniciados. Sem recursos Java retidos, sem integração normal.


## Prova real restrita de processo

A feature qa-player-snowball-target-runtime exige o par explícito de alvo e dois markers adicionais, além de T/neve já autenticado. Somente o argumento de prova real e o preflight são aceitos; abertura interativa é recusada. A bancada de bloco original continua funcional e não registra alvos. O processo real usa a lista/menu do App, use_right, ticks do projétil, HP/hurt/vel do Mob real, modelos já usados e save/reopen. Os alvos fixos pertencem somente ao carrier, não são adicionados a mobs/AI comuns.

ProjectileUtil Java 1.21.1 (mesmo servidor/mapping verificados) usa bloco COLLIDER/NONE primeiro e corta segmento no hit. Broadphase AABB físico do projétil expandido pelo delta e inflado 1.0; candidatos inflados 0.3f, menor distância estrita. Blaze largura0.6/altura1.8; Cow largura0.9/altura1.4. A largura normal TechCraft do Blaze (0.7) não foi mudada. O recorte usa clipping f64 para contatos não limítrofes, recusando empates, tangência, origem dentro e ponto limítrofe do bloco. Sem alegar seleção completa de entidade/portal, locomoção/AI/física real de mob, colisão do jogador com alvo fixo, morte/loot ou paridade visual. Nenhum pacote será publicado a partir deste experimento.

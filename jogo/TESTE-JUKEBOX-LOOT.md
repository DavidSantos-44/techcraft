# Loot de discos, núcleo experimental independente

Feature experimental-jukebox-loot. Não altera flechas, projéteis,
ataque de jogador, IA ou máquina/hopper. Novo contexto tipado separa
entidade atacante e direta; nenhuma identidade vem de has_entity ou
simples killed_by_player. A API Mob::death_loot_with_cause ainda não
é chamada pelo solver: é ponto de ligação futuro com autor comprovado
do dano, sem XP automático para atacante não jogador.

O bake aceita entity_properties/type do atacante/direto por id, lista e tag entity_type
local (e damage_source_properties/source_entity/direct_entity com
type). Tags incompletas/cíclicas são recusadas, sem aproximar tipos
que ainda não existem no jogo. O conjunto de itens vem da tag local
do datapack; sem fonte válida, fallback existente nunca cria disco.
Expand:true em pool simples dá o peso de cada membro, expand:false
entrega todos os membros se a entrada for escolhida. Não tenta
alterar semântica mais ampla de grupos/sequências compostos nesta
fatia, nem igualar seed do RNG Java (sorteio próprio anterior).

Fixtures próprias em tests/jukebox_disc_loot.rs: 256 mortes com causa
esqueleto → um de três discos da tag sintética + pólvora, 128 controles
player/ambient/outro/direto sem fonte → nenhum disco; source vs direct,
tag expandida de 4 candidatos em 4096 sorteios, não expandida 3 itens,
quatro tags inválidas e falta de instalação → zero disco inventado.
O artigo oficial Minecraft Taking Inventory: Music Disc (histórico
2020) confirma comportamento básico de creeper morto por flecha do
esqueleto; a lista exata e predicados da 1.21.1 devem vir da instalação
local. Nenhum JAR/arte/código/loot Mojang incluído, nem catálogo
histórico fixo. Próxima etapa: integração com sweep de flecha e autor
sem alterar controles e projéteis anteriormente aprovados.

## Integração causal com origem persistente v78 (candidata QA)

A origem explícita do projétil fica congelada no disparo, inclusive se
o atacante já saiu do mundo. A flecha de esqueleto com origem Mob
identificada usa exatamente o segmento e os limites de colisão já
existentes: bloco/quadro/pintura/jogador mantêm precedência nos empates;
apenas um mob vivo e residente estritamente mais próximo ganha o impacto
e o dono por ID é excluído. Empates entre mobs usam o ID estável.
Projéteis antigos Unknown preservam a colisão anterior: não inferimos
um dono pelo tipo visual da flecha. Flecha de jogador/dispensador mantém
o mesmo solver; crédito da morte causal segue origem Player, não tipo
visual. A tabela local recebe entidade atacante e entidade direta
(flecha) separadamente, sem disco procedural e sem XP novo de não jogador.

O teste App usa o mesmo `tick_projectiles` interno, com dados locais
sintéticos explicitamente fornecidos, sem substituir a instalação global.
Salva flecha em voo no v78 e reabre sem o atirador. A vítima sintética
é reposta na mesma posição porque mobs comuns não fazem parte do v78,
que conserva apenas projéteis (não reivindicamos persistência de creeper).
O primeiro contato e o drop precisam coincidir com a execução contínua;
um segundo save/reopen conserva um disco e a pólvora sem duplicação
nem XP. Player/Unknown/Dispenser e ausência de dados são controles
negativos para disco. A auditoria ignorada da tabela original 1.21.1
continua exigindo um JAR local legítimo; nenhum arquivo Mojang incluso.

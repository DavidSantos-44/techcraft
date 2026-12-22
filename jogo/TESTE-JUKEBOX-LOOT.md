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

# Persistência de sentinelas do End (QA)

Critério: reabrir o mundo com o End ativo ou inativo mantém vida e posição
do shulker, e reinstalar o cenário não recria um shulker já derrotado.
A identidade é a posição do marcador local, não o primeiro piso encontrado
no novo terreno. Saves sem sentinelas continuam no formato anterior.

O save v32 acrescenta SHK1 apenas quando há registros do End.
São 24 bytes por sentinela (até 32): marcador, deslocamento em Y, face de
apoio, vida, intervalo e sequência de tiros. Vida zero é a marca de derrota.
O leitor recusa seção dupla ou ausente no v32, marcador ou posição repetido,
coordenadas inválidas, face inválida, vida não finita ou intervalo inválido.
Projéteis, abertura visual e seleção de alvo são transitórios; não é um
serializador de todos os estados Java. O código não ativa cidades normais,
não muda o loot e não inclui arquivos do Minecraft.

Validação reproduzível a partir de jogo/:
- `cargo test --locked --lib shulker`
- `cargo test --locked --features render,audio --lib dot_shulker_app`
- `cargo test --locked --test final --test dimensao --test dot_bau_versao --test dot_drops_save --test dot_porta_redstone`

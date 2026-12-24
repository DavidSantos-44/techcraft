# Isolamento da geração experimental de abelhas do Muse

Base c9917c874f91622c61eeabdb589f95858b552494.

Causa: a geração misturava bétulas por hash e criava ninhos/flores com
frequência aproximada de 5%; toda inserção de chunk inferia uma colônia
de qualquer ID de ninho/colmeia, inclusive de um save decodificado.
Isso convertia chunks não editados em editados e podia inserir V120 e
metadados BEE em saves de sistemas sem relação com abelhas.

A receita aproximada do Muse continua disponível exclusivamente pelo
preparador explícito `generate_chunk_natural_bees_qa` (feature
`qa-natural-bees`, desligada por padrão), que retorna o chunk com
seed e lista das posições/IDs realmente carimbados e ainda presentes.
O método `World::insert_natural_bees_qa` recusa seed/dimensão errada,
residente, capacidade/IDs esgotados e qualquer ninho sem marca. A
admissão usa uma colônia temporária e grava o chunk editado somente
depois que todos os ninhos e ocupantes foram admitidos. Bétulas
experimentais sem ninho também persistem: o gerador comum não as recria.

O fluxo comum não percorre a fatia de blocos para criar colônias; mantém
a geração de árvores anterior ao experimento. A colocação por
`set_block`/`set_block_quiet` continua registrando colmeia vazia e nível
de mel, sem criar abelhas. Saves BEE/BGR existentes são decodificados
pelo leitor original e validados contra os blocos já residentes; não se
criam ocupantes em dados que não os gravaram. IDs de bétula e V120 não
mudaram; bétula colocada continua certificada pelo envelope.

Provas: `cargo test --locked --lib natural_bees_qa_provenance_common_and_save -- --nocapture`
e teste original `abelha_ninho_natural_e_betula_na_geracao` (mesmas
asserções, usando preparador QA). O teste novo confere mesma seed/chunk
normal e QA, inserção individual/lote, não edição/V120, reabertura
byte a byte, recusa de residente/seed/capacidade, ninho colocado vazio
e rejeição de bloco cru sem colônia.

A frequência e distribuição de ninhos/bétulas ainda precisam de
evidência Java 1.21.1 antes de ativar geração automática; nenhuma
alteração ao registro de itens, saves legítimos ou mundo pessoal.

# QA G42 — carga da lhama: guard de save ALZ1

Base exata a48a2e36adf47deba1932d1d8be74e7fbee0b87c/tree 4e279ec603ca6acab672ef4eb79d560c1c0cdee5. Mudança independente, sem nova mecânica, IDs, atlas ou save version.

O carrier ALZ1 usa slots v5. Antes desta correção, Lhama::usar_com_modo só excluía três sidecars (hive, shulker e fish). Um item tipado reconhecido pelo runtime QA podia ser movido à carga, embora save::write_slot rejeitasse components não vazios com assert; quantidade/desgaste inválidos ou IDs de carriers exclusivos também podiam ser admitidos.

A nova validação reusa persistable_stack e o próprio codec v5 (encode+decode iguais ao stack original), exclui sidecars sem suporte e IDs já privados. A transferência para carga só ocorre após validação; a mão original permanece se rejeitada. O leitor ALZ1 não admite stack não representável e App save valida todas as lhamas (ativa/inativas) antes do writer; erro deixa o arquivo anterior intacto. Não se adiciona suporte a componentes na lhama nem se altera o formato de gravação.

Testes: item válido de ferro com nome, desgaste e Protection II exatos, três clicks inválidos conservados, save malformado recusado sem mudança de bytes, dois reopens e recuperação de uma unidade; fixture tipada criada pelo próprio carrier Feather permanece na mão, injeção controlada em carga recusa save antes da escrita; codec válido roundtrip byte a byte e três dados CRC válidos mas inválidos recusados. Feature-off não registra alterações. O formato direto game_to_bytes ainda pressupõe estado validado, como antes; proteção do App não é uma revisão de todos os callers da API.

Sem promover outros itens ou alterar o inventário compacto da lhama, que ainda não é o grid Java.

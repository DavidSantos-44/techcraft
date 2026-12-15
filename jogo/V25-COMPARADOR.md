# Proteção de versão do comparador

IDs 362–489 do comparador são registrados como **v25 somente quando algum aparece no RLE de um chunk editado** (dimensão ativa ou inativa). Não há seção extra nem segunda varredura de voxels. O writer corrige o cabeçalho antes do CRC. FAL1 continua em v24 quando só há voo/pendência; v25 pode conter FAL1 ou não. v25 sem IDs de comparador é arquivo não canônico e é rejeitado.

A prévia isolada anterior do comparador ainda emitia v16–24 com os IDs crus. O leitor novo aceita esses arquivos e protege na primeira gravação. Leitores ≤24 não sabem associar seu comportamento e recusam o novo marcador antes de tocar no mundo ou no arquivo. Um save novo pode voltar a v24 (voo), v23 (pose de baú) ou formato anterior quando o último comparador sai, sem conversão de voxels; o caminho transacional de save guarda a versão substituída em backup.

Somente arquivos sintéticos no teste cruzado. Não encaminhe saves de prévias entre executáveis antigos. O patch não inclui alterações na lógica de comparador, forno ou interfaces tech/mod.

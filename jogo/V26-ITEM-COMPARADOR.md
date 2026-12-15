# Guarda v26 para o item comparador

Sem seção nem campo novo. Se uma pilha vanilla gravável contém o item 645, a versão vira 26, mesmo havendo comparador colocado. Comparador somente no chunk editado continua 25. Sem os dois, a regra anterior escolhe a versão e os bytes não mudam. O fechamento normal da interface devolve o cursor à mochila ou o lança no chão, que já entra no save.

O preflight percorre somente os slots vanilla persistidos: mochila, mão secundária, armadura legada, drops, baús, bigorna, fornalha, encantamento e suportes de poção, incluindo dimensões inativas. Não varre blocos, não roda por frame e não lê estoques Tech. A leitura v26 exige quantidade positiva do item nessas rotas. Saves antigos que já guardaram o ID cru são importados sem alteração até o próximo save.

A compilação v25 anterior emitia o item sozinho num save v16. O leitor v24 aceita esse v16 e devolve a pilha 645 mesmo sem definição no registro. O leitor v25 anterior rejeita o payload item-only com header v25 e CRC válido, mas o escritor v25 sobrescreve o arquivo porque valida somente o número do cabeçalho anterior. Com v26, leitores e escritores v24/v25 recusam e deixam bytes intocados.

Na troca de versão, o escritor conserva o backup correspondente. Após a remoção da última pilha, volta à menor versão que ainda representa o mundo; um bloco de comparador sozinho continua exigindo 25.

Reprodução sintética: examples/dot_v26_cross.rs aceita os modos legado (v25 anterior), novo (candidato), verifica (v25 anterior) e legacy-v24 (checkout pré-comparador v24), com diretório novo de fixtures. Compare legado-base16/23/24.dvxl com seus correspondentes novo-base por cmp.

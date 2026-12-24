# Salmão e bacalhau no mesmo sistema (QA V96)

## Referência e escopo
Foram conferidos o manifesto oficial e os SHA-1 do cliente e mappings Java 1.21.1 em memória. O salmão tem caixa 0,7×0,4 blocos, saúde máxima 3, folha de entidade 32×32, balde 16×16, escola até 5. O modelo tem duas seções de corpo, cabeça, cauda e quatro barbatanas; a articulação posterior usa a fase de natação. A geometria é implementada no sistema próprio, com UV da folha do jogador; não se distribui código, textura ou JAR do Minecraft. Os dois caminhos locais são `entity/fish/salmon.png` e `item/salmon_bucket.png`; sem instalação compatível há arte procedural própria.

Salmão adicionado como item 789 (balde, pilha 1) na frota que já existe. Saúde, nome, espécie e transação Survival/Creative preservados. Um orçamento de no máximo 8 peixes por atualização e a mesma movimentação existente: nenhuma AI paralela, nenhum passe de GPU novo, nenhuma leitura de disco em frame. O render reaproveita da simulação a informação de água. As duas camadas de atlas são anexadas, sem renumerar camadas antigas. A forma/articulação é baseada na referência, mas ainda requer verificação visual na tela do David; a física de peixe, colisões com outras entidades, sufocamento por tempo, animação de peixe fora da água e loot extra/efeitos não são declarados cópia integral do Java.

Não habilitado spawn natural de salmão. Os biomas originais verificados têm peso 15, grupo 1–5 em oceano frio/congelado e suas variantes profundas; peso 5, 1–5 em rio/ rio congelado. Falta o mapeamento específico dos biomas, posição, cap e cadência Java antes de ligar. O gerador natural de bacalhau permanece inalterado.

## Codec
V96 FSP1/FSPF envolve V94 ou versões nativas anteriores. Os registros COD1 mantêm o tamanho; o byte 0xE1–0xE3 significa saúde 1–3 de um salmão. Bacalhau e tombstones continuam 0–3. O rodapé liga cada salmão à dimensão, ID vivo e espécie e certifica o multiset de portadores do balde de salmão, mesmo quando vem do catálogo sem saúde extra. Não é possível retirar V96 e obter um bacalhau: o marcador explícito é recusado sem o envelope. Nome continua no V94, com os mesmos bytes do cod-only. V94 cod-only permanece byte-idêntico na recodificação. Não se reutiliza rodapé de máquinas/avanços, nem se muda o solver da água. Perfis auxiliares V36/37 recusam portar o novo balde enquanto não houver suporte de versão correspondente.

## Critérios de QA
- Captura de ambos na mesma frota; nomes e saúde distintos, sem converter espécies. Creative mantém água, adiciona o resultado; soltura mantém pilha. Loot básico do salmão usa o item salmão, não bacalhau.
- Três reaberturas, corrupção/stripping recusados, downgrade V94 para cod-only, avanços separados por ItemId real sem duplicação de XP.
- App usa ação de balde, inventário, save real, avanço assinado e render de partes; duas reaberturas. Folha, ícone, mão e drop validados por fixture sintética (não é captura visual).
- Sem pacote/release, sem atualização automática e sem saves pessoais.

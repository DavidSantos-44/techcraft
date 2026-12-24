# Reposição diária de aldeões (candidata VRC2)

**Referência primária:** [Village & Pillage, Java](https://www.minecraft.net/en-us/article/village---pillage-out-java-) confirma até duas reposições no dia quando o aldeão pode trabalhar na estação; [Yarn 1.21.1 VillagerEntity](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/passive/VillagerEntity.html) expõe os relógios/contadores e condição de oferta usada. [VillagerWorkTask](https://maven.fabricmc.net/docs/yarn-1.21.1%2Bbuild.3/net/minecraft/entity/ai/brain/task/FarmerWorkTask.html) comprova a tarefa de trabalho. Não se copiou código nem recursos. O intervalo de 240 s e aceleração/alcance anteriores do TechCraft permanecem provisórios, sem afirmar paridade exata do cronograma, pathfinding, demanda ou preços Java.

- DayCycle mantém índice da mesma virada que move o sol, incluindo sono. Somente saves marcados pelo cenário VRC2 ativam o limite; saves antigos e tabelas não mudam.
- Reposição exige uso anterior, dia, estação correta residente e linha sólida livre (DDA do jogo; bloqueio de ausência ou parede) e contador <2. A checagem de raio só ocorre quando o timer permite a tentativa; não varre o mapa e não muda malhas/visuais.
- Salvar restaura fase, contador por aldeão e valor existente do timer, inclusive Overworld inativo. V62 anexa VRC1/VRC2 após todos os envelopes antigos; validação rejeita contagens, dias futuros, IDs ausentes/duplicados e payload inválido antes do write.
- O cenário descartável tem dois fazendeiros com trigo esgotado, à esquerda (uma reposição registrada) e à direita (duas). O da esquerda pode repor uma vez, o da direita não repõe nesse dia mesmo após o timer. Cama atrás do jogador; no anoitecer dormir para testar reabertura no próximo dia. A rotina/IA e o intervalo antigo são candidatos, não validação visual.

## Encaixe com Geral16 (candidato separado, sem empacotar)
- Sobre a base 8de9a07, VRC2/v62 envolve SCF3/v58, BGR2/v57, BEE2/v56, SGN1/v55, GFI1/v54, SQI1/v53, EPH1/v52, IFM2/v51, ABS1/v50 e FEX1/v49. O leitor percorre esses envelopes de fora para dentro; os dados dos dez internos são preservados.
- `GENERAL_ELEVEN_FOOTERS_OK`: duas serializações pós-transação em dias diferentes, preservação das ovelhas, colônia, placas, lulas, molduras e sobrevivência; contador impede a terceira reposição e a manhã seguinte permite uma nova.
- `GENERAL_MERCHANT_MIXED_APP_OK`: duas transações com os slots da UI e duas reaberturas no save que já continha ovelha colorida, colônia e placas; sono avança o relógio e o mesmo aldeão recupera estoque apenas no dia seguinte.
- Os dois cenários continuam isolados. Não há alteração do atualizador nem pacote/release novo.

## Convergência observador v59 + comércio v62 (candidato separado)
Base observador validada 315eb83. O arquivo misto usa VRC2→OBS1→SCF3→BGR2→BEE2→SGN1→GFI1→SQI1→EPH1→IFM2→ABS1→FEX1, sempre do externo para o interno. Os testes isolados de 11 rodapés continuam presentes; o novo teste percorre os 12, salva com pulso pendente e estoque no limite, reabre com o pulso ativo, verifica desligamento e reposição no dia seguinte, e rejeita dois encadeamentos corrompidos mesmo com CRC válido. O App de ovelhas, colônia, placas e lulas faz transações reais, reabre pulso pendente junto a V62 e dorme para avançar dia/contador.
Sem renumerar os formatos ou IDs, sem duplicar o helper de itens da automação, sem alterar atlas/modelos nem pacote. O wrapper V62 continua opt-in somente no cenário marcado.

# Mapa de colisões antes da próxima integração QA

Base de referência: Geral25 `c7060e03`; reconciliação técnica `ac535057`
(árvore `38425ece0f675e3f80f12e0359cdce765479c303`). Não é alocação de IDs, não é migração e não altera nenhum save. O próximo merge precisa ler este mapa e as branches dos donos; não se deve copiar números antigos de uma bancada para o runtime.

## Versões já ocupadas no candidato atual

| DVXL | Reivindicação atual |
|---|---|
| 111 | redstone QA |
| 112 | SAVE_VERSION_NEW_MOBS |
| 113 | SAVE_VERSION_RESTANTES (fauna) |
| 114 | TRIM (enfeite) |
| 115 | vela/corda |
| 116 | tartaruga |
| 117 | lacuna numérica; reserva antiga de ensopado, **não alocar** sem revisão |
| 118 | golfinho |
| 119 | cobre |
| 120 | abelha/bétula |
| 121 | raposa |
| 122 | urso |
| 123 | panda |
| 124 | fauna infernal |
| 125 | cerco |
| CAM1 e CTS1 | perfis experimentais textuais, só T |

Fonte: constantes `src/save.rs`, `src/save/{trim,vela_corda,tartaruga,golfinho,cobre,abelha,raposa,urso,panda,fauna_infernal,cerco,redstone_block}_profile.rs`, `save/{camaras,cidade}.rs`. O leitor vigente tem ordem de estágios finita; v125/V111 já foram testados juntos. Não inferir que uma lacuna numérica é livre. Não usar v126+ antes de coordenar as demais frentes.

## Deltas próprios G25 que NÃO podem ser transplantados cegamente

| Branch e HEAD auditados | Motivo e caminho seguro |
|---|---|
| `dot/qa-geral25-lava-v113-stack` `1b21ec05` | V113 agora significa fauna, não lava Nether. BlockIds975–981 são temporários da bancada; trate-os como não autorizados até inventário completo. Necessita identidade compatível e nova prova de V111 coexistente, sem tocar física aprovada. |
| `dot/qa-eye-ender-v116-escopo-g25` `bc7d6be4` | V116 está ocupado por tartaruga. Preservar item/olho existentes e recusar o envelope antigo fora do root histórico; trocar identidade só depois de revisar a cadeia externa. |
| `dot/qa-regular-slab-prepared` `5d7ce4fb` | V115 ocupado por vela/corda. A laje QA usa BlockIds990–992 e Item974; **Item974 atual é calcita**. Não reaproveitar mesmo ID de item, nem interpretar seus saves como V115 normal. |
| `dot/qa-kelp-support-drop` `50780d85` | KLP1 é checkpoint sem DVXL. Itens antigos971/972/973 são agora ametista/luneta/basalto liso; bloco947 é teia e 948 spawner, dentro da antiga faixa proposta de kelp. Não registrar essa faixa. O núcleo semântico pode ser reaproveitado. Seagrass atual é uma espécie diferente. |
| `dot/qa-feather-v120-app` `6550b09f` | V120 atual é colmeia/bétula. O byte alto de armadura agora está sendo certificado por V114; bits de encantamento QA também têm semântica própria. Não guardar Feather Falling nesse byte/nibble sem contrato de carrier explícito. |
| `dot/qa-stonecutter-app` `fe132461` | UI/transação já existente em QA, sem ID de bancada normal nem DVXL. Não usar V118 (golfinho). Próxima prova: geometria Java1.21.1, depois reservar identidade em consenso. |
| `dot/qa-pearl-runtime` `87584bcc` | PRL1 é sidecar/escopo de QA, não versão numérica DVXL nem item novo. Candidato mais estreito para rebase e novo gate real, normal Pearl permanece legado. |
| `dot/qa-vehicle-names-app` `2e5a80d3` | TVN1 é profile isolado; reaproveitar a identidade existente e testar nomes/owners reais antes de alterar dispensa. Não introduzir outra versão numérica. |

O ensopado suspeito Muse já tem Item1929 e variantes de vela/olhos; o Item795/V117 antigo era uma reserva experimental, não um mandato para duplicar itens/efeitos. Auditar a semântica atual antes de acrescentar qualquer receita.

## Critério de integração futura

- Preserve IDs e byte-prefixo do atlas existente, cada ID temporário/escopo/marcador identificado.
- Prove os dados de origem, as versões antigas recusadas fora da sua bancada, coexistência com os rodapés atuais, e leitura/gravação byte-exata quando não há novo claim.
- Não substitua o writer/reader inteiro de G25, nem combine wrappers conflitantes por coincidência do número. Se conversão for necessária, faça-a apenas em cópia autenticada e com origem inequívoca; nunca adivinhe histórico ausente.
- Reexecute a prova App real, Windows, e os controles sem feature em branch própria. Nenhum save pessoal, release, atualizador ou promoção automática em main.

Ordem sugerida: primeiro rebase dos recortes sem número novo (pérola PRL1, veículo TVN1, UI pedra), depois alocar identidade não conflitante por evidência para lava, olho, laje, kelp e Feather Falling. Não bloquear trabalho independente enquanto a alocação é discutida.

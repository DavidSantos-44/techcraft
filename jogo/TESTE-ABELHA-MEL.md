# Abelha + mel (frente muse/abelha-mel, base c6cde32)

## Já existia
Colônia completa em `bee.rs` (HP 10, voo, pólen de papoula/
dente-de-leão, retorno chuva/noite, polinização de trigo e
culturas, mel 0–5, capacidade 3, reprodução com flor + filhote,
ferroada com veneno por dificuldade e morte depois, save
BEE1/BGR1, toque suave com abelhas dentro, comparador,
dispensador colhendo), itens 722–727 (favo, garrafa de mel que
bebe e remove só veneno devolvendo a garrafa, ninho, colmeia,
bloco de favo, bloco de mel), receitas (colmeia tábuas+favos,
bloco de favo, bloco de mel ↔ 4 garrafas, açúcar), colheita com
tesoura (3 favos) ou garrafa, fogueira acesa embaixo acalmando
a colheita, modelo/texturas de abelha e tiles de ninho/colmeia/
mel já no atlas.

## Implementado nesta frente
- **Ninho natural**: ~5% dos carvalhos/bétulas de planície/
  floresta nascem com ninho encostado no tronco, frente livre e
  até 3 flores carimbadas perto da base. Ao inserir o chunk no
  mundo, o ninho entra na colônia com 3 abelhas dentro; o chunk
  do ninho persiste no save (senão a colônia apontaria para fora
  do arquivo). Sem spawn normal era o buraco principal.
- **Bétula mínima** (não existia): tronco/folhas/tábuas/muda,
  misturada na floresta (1/3) e planície (1/5), muda dropa das
  folhas e cresce (random tick e farinha de osso), tábuas 1→4,
  carvão e combustível. Família completa (escada/cerca/porta/
  descascado) fora do escopo.
- **Retaliação em grupo**: ferir uma abelha, colher sem fumaça
  ou quebrar o ninho enfurece o grupo num raio de ~16 blocos
  (além das associadas); fogueira acesa embaixo acalma também
  ao quebrar. Morte pós-ferroada ~60 s.
- **Flores novas**: as 11 flores, flor-olho, azaleia florida e
  flor-tocha madura servem de pólen e de comida/reprodução.
  Polinização também acelera baga doce.
- **Bloco de mel no mundo normal**: saiu da arena QA — gruda no
  topo (anda devagar, pula baixo), desliza devagar na parede,
  amortece queda, forma de colisão menor e adesão em linha de
  pistão valem em qualquer mundo/seed.

## IDs / tiles / save
- Blocos 3000–3003 e itens 3000–3003 (bétula), da faixa
  reservada 3000–3099. Nenhum outro ID novo.
- Tiles placeholders 1246–1250 (5) no fim do atlas (1246 era o
  fim da base); atlas 1246 → 1251 camadas. Fallback procedural
  próprio; texpack mapeia `block/birch_*` dos arquivos do David.
- Save v120 condicional (envelope ABE1, fora do v119 cobre,
  dentro das câmaras QA): só com claim de bétula (bloco em
  chunk editado ou item alcançável); sem claim sai legado, sem
  forçar versão. Downgrade com claim é recusado.

## Testes (filtrados)
Novos: `abelha_ninho_natural_e_betula_na_geracao`,
`abelha_grupo_revida_fogueira_acalma_flores_novas_e_morte_pos_ferroada`,
`abelha_v120_condicional_e_sem_claim_e_legado`. Existentes de
abelha/mel/colmeia/cobre/save/pistão rodados por filtro.
Falhas pré-existentes na base (arquivos não tocados):
`colmeia_toque_suave_qa_identidade_compacta` (tamanho de
ItemStack) e `camelo_selvagem_nasce_no_deserto_e_bogged_perto_da_agua`.

## Limitações
Tempos/raios da colônia são aproximações declaradas (não
medidos no Java); sem XP de abelha (1–3 clássico não calibrado);
mel só afeta o jogador (mobs não grudam); bétula sem família de
madeira completa nem bioma próprio; ninho natural só em
planície/floresta (sem floresta de flores).

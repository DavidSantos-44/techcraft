# Bancada isolada de geração: interpolação de cavernas

Pai: G24 de89b9436563ee93e5e8bd8e66a7f83af32307d0, sem mudanças em main, prévias, saves, shaders, água, luz ou geografia. Feature `qa-cave-column-cache` e env `TECHCRAFT_PERF_CAVE_COLUMN=1`, off por padrão; nunca habilitada em pacote.

Perfil Linux anterior (192 chunks, seed 7/0, 64/cena): is_cave efetivamente consultada 2.184.976–2.361.040 vezes/cena, replay 24,849–29,091% da geração total; ore_at 9,477–10,433% e ravina 9,569–10,376%, abaixo limiar de perfil 15%. O replay não é ganho real. A proposta conserva os quatro lerps X por coluna/banda/campo; lerps Y e Z mantém operações e ordem f32. As consultas de campos seguem short-circuit original, nenhuma troca de RNG; não altera o plano de geração.

Prova anterior ao reset: 2.752.512 valores f32, 32 chunks/2.097.152 voxels, 166.620 água, 195 correntes, 22.748 marcas de aquífero, 507.156 vértices e índices idênticos. Workspace perdeu-se e candidato foi reconstruído; a prova será repetida em Windows CI flags 0/1 e regressão água, mais check padrão. Sem assets de terceiros.

Critério fixado ANTES da única A/B (não repetir): P50 da geração inteira >=10% ganho em floresta, outros terrenos e rio; P95 não pode piorar >5% em nenhuma. 24 pares alternados por cena, 8 chunks/amostra após 4 aquecimentos. Métrica CPU headless da VM, NÃO FPS Acer. Se falhar, veto e nenhum pacote/integração. Só este gate QA poderá ser executado.

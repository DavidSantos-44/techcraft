# Shulker 1.21.1 — prova diagnóstica de orientação, abertura e tampa

Somente testes, no checkout Geral20. Nenhuma colocação nova, alteração de voxel registrado, save, colisão do jogo ou renderer habilitada. Cliente Java e mappings oficiais verificados em memória: SHA-1 `30c73b1c5da787909b2f73340419fdf13b9def88` e `2244b6f072256667bcd9a73df124d6c58de77992`. Não contém arquivos da Mojang.

- A face frontal é posição de máquina + direção. Se o bloco abaixo do alvo é air, a face clicada é a direção da máquina; caso contrário, UP. O BlockItem (e não uma queda genérica) usa essa face como FACING. Se a colocação não for possível, não consome.
- A caixa fechada verifica a parte que a tampa ocupará ao abrir: 0.5 bloco adjacente do lado da face, reduzido em 1e-6. A consulta Java noCollision inclui blocos e entidades. Esta prova usa somente a parte dos blocos; as entidades ainda não foram integradas.
- A animação avança/volta 0.1 por game tick, dez ticks. O AABB do corpo estende 0.5 × progresso. O empurrão Java usa caixa do delta de progresso bruto (não a metade) e soma margem 0.01 no deslocamento, com PushReaction filtrada; não habilitado.
- Renderer Java: o pivô Y local da tampa passa de 24 para 16 pixels de modelo, viagem de 0.5 bloco, com torção Y de 270 graus e progresso interpolado; escala da caixa 0.9995. A prova numérica não é prova visual/GPU.
- A prova combina seis direções, dois estados de apoio inferior, seis AABBs fixos, 24 consultas em formas de mundo real (AIR, bloco cheio e duas lajes), dez ticks para abrir/fechar e cinco keyframes da tampa. Sem novos IDs nesta branch, mesmo código comum.

Próxima fase, somente QA: cinco IDs 941–945 reservados, 565 mantém semântica UP já existente e bytes legados. Nenhum direcionamento novo pode ser habilitado antes de validar armazenamento assinado, redstone, colisor e modelo.

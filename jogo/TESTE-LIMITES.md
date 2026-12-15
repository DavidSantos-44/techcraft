# QA: limites de chunks e partículas de copa

A prévia contém dois mundos Criativos de teste, gerados só com dados
próprios. Não há chunks gravados: aparecem com a geração real na
primeira abertura. Cada mundo contém a seed, posição, olhar e
inventário inicial; não foi copiado de um save do jogador.

1. **QA bordas voando**: ligue voo com F. Cruze várias divisas de
   chunks, volte imediatamente e repita em diagonal. Compare na mesma
   resolução/preset, Bonito raio 6 e sombra 1280. Buracos temporários
   durante geração ainda são possíveis; não deve sobrar uma face
   ausente depois que as filas de malha zerarem no F3.
2. **QA folhas na floresta**: voe para cima e volte rapidamente.
   Folhas podem cair junto de copas reais; não devem nascer perto
   da câmera longe de uma copa. O limite considera blocos internos
   (mesma coordenada usada para coletar a copa), não a altitude do HUD.

## Reproduções automatizadas
Uma recarga na mesma época não pode aceitar o resultado da permanência
anterior. Em geração real, descarregar um vizinho alterou a face correta
de 57 para 1.303 blocos²; carregar diagonal mudou AO de 1,00 para 0,82.
70/70 recargas repetiram os blocos exatos. O ajuste invalida os oito
vizinhos quando o halo muda e distingue dados guardados de malha ativa.
No modelo de pressão, 2.380 frames, a fila chegou a 44 e voltou a zero
(20 de pico no controle; 284 snapshots adicionais). Não é teste de FPS.

Em 64 frames por caso, a filtragem local manteve 251→251 folhas;
ao sair da janela, 251→0 na vertical e 248→0 na horizontal. Retornar
antes da próxima coleta mantém as âncoras ainda válidas. Filtro sem
alocação no heap, 3.468 B de pilha; 1,14 µs por 289 copas na VM.

Para gerar os dois mundos de QA num diretório que ainda não existe:
```sh
cargo run --locked --release --example dot_qa_cenas -- /tmp/techcraft-qa terreno
```
O exportador recusa reutilizar a pasta de destino.

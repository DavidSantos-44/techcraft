# Medir as quedas de FPS no Acer

Abra `Iniciar-medicao-do-fps.cmd` e entre em **QA encosta e fluxo**,
na pasta separada desta prévia. Use o preset **Bonito**, sem mexer no
raio ou nas sombras.

1. Fique alguns segundos olhando a mesma água, com F3 desligado.
   Espere cerca de 12 segundos jogando, sem deixar o inventário aberto.
2. Sem mover a câmera, ligue F3 e repita. Assim dá para separar o custo
   do painel de mudar tudo ao mesmo tempo.
3. Se a queda aparece andando, siga pela encosta com a água escorrendo
   por mais alguns segundos, sem mudar o preset.

A medição separa resolução, troca de mundo e F3; descarta 120 quadros
após uma troca e mede lotes de 600. `perf-jogo.txt` fica na pasta isolada
da prévia, sem upload. O arquivo mostra quantos intervalos passaram de
5,56 ms e P50/P95/P99 do quadro e de cada etapa de CPU. O tempo de
desenho na CPU não é o tempo de execução na GTX 1650.

A sonda não muda a qualidade, a velocidade do jogo, o limite de FPS ou
a água. O atualizador está desligado. Não importe seus saves.

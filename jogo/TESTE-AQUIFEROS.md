# Teste dos aquíferos

Quatro mundos descartáveis em Criativo, sem chunks no arquivo. A câmera
é recriada no save; terreno, cavernas e água são a geração normal. Esta
prévia não migra os chunks já salvos.

1. **QA caverna com ar** — seed 0, X204 Y−44 Z58. A posição que antes
   tinha água agora tem ar nos pés e na cabeça, piso sólido e duas saídas
   de pelo menos dois blocos de altura. Coloque uma tocha se estiver escuro.
2. **QA agua subterranea** — seed 0, X172 Y−43 Z55. De chão seco, olhe
   adiante para a água que permaneceu, sem precisar cair nela.
3. **QA costa preservada** — seed 15519864123447623592, X−344 Y65 Z−328.
   Na praia, olhe o nível do mar. Caminhe cinco blocos na direção inicial
   para a coluna usada no controle de oceano.
4. **QA caverna costeira** — mesma seed, X−339 Y−48 Z−328. Nasce
   submerso (proposital; Criativo), com área livre para se mover e piso
   sólido. O teto/volume de água permanece, sem uma câmara de ar nova.

O ensaio A/B de CPU usou o mesmo gerador do #74 (0460445), sem alterar
o gelo, o rio e a ordem de criação dos chunks. Comparou todos os 4.718.592
voxels de 72 chunks em oito recortes com borda extra. 102.353 células
(2,17%) mudaram de água para ar, todas sob terra firme, fora do canal.
Sob terra firme, 147.627 de 249.980 células de água permaneceram
(59,06%). As 73.341 águas em colunas marítimas e as 23.506 lavas
permaneceram idênticas. Busca de seis vizinhos a partir do mar aberto
no volume amostrado: zero das novas células de ar conectadas ao mar,
incluindo atravessamento de borda de chunk. Não é prova para toda seed.

Tempos na VM, não FPS/GPU: 90 pares alternados por recorte. Diferença
em medianas pareadas entre −0,020 e +0,005 ms/chunk; P95 pareado entre
+0,143 e +0,836 ms. A compilação otimizou o pacote em nível 2; o teste
alerta para a cauda variável, não demonstra performance no Acer.

Para recriar os quatro mundos, use uma **pasta que ainda não existe**:

    cargo run --locked --release --example dot_qa_aquiferos -- /tmp/qa-aquiferos-novo

A câmera e os blocos foram verificados no núcleo sem janela. A aparência
na GTX 1650 ainda depende do teste de tela. Referência de comportamento:
[notas oficiais do Minecraft Java 1.18](https://feedback.minecraft.net/hc/en-us/articles/4415128577293-Minecraft-Java-Edition-1-18);
não é uma comparação executada no Minecraft nem uma cópia do código.

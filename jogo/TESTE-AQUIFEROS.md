# Cavernas profundas e aquíferos

Na geração anterior, as cavidades de terra firme abaixo do lençol
eram sempre preenchidas por água, com exceção da lava de fundo.
Agora o lençol é mais baixo nas terras do interior. A faixa costeira,
os rios e lagos amortecem essa transição; o mar, leito, rocha, minérios
e lava mantêm a regra anterior. Não foram alterados saves existentes.

**Na prévia:** inicie pela pasta separada. Em **Jogar**, “QA caverna
com ar” abre numa câmara com chão e espaço para respirar abaixo de
Y −17. “QA agua subterranea” abre numa posição seca, olhando para o
aquífero. Os mundos são originais e não contêm chunks salvos: a
geometria vem da geração de verdade.

**A/B Linux:** 12 seeds, janelas costeiras perto do spawn e do
interior (384 chunks, incluindo controle marinho, em cada conjunto).
Entre Y −54 e 15, terra perto do spawn foi de 0 a 78.184 voxels de ar
subterrâneo, mantendo 380.016 de água. No interior, 0 a 390.258
voxels de ar, mantendo 401.861 de água. As 12 seeds ganharam ar em
ambos os conjuntos. Sólidos, lava e água protegida tiveram assinaturas
idênticas nos 288 pares de linhas/faixas; o controle marinho manteve
as mesmas contagens. Conexão medida por BFS de 6 vizinhos, não por
uma rota já jogável em Survival. Não representa todas as seeds.

Mediana de geração por janela por chunk: 2,876→2,713 ms perto do
spawn e 3,625→3,558 ms no interior. Recorte de VM, sem repetição
suficiente para afirmar ganho ou converter em FPS. Não há alocação
persistente nova.

A referência de comportamento é a descrição oficial de aquíferos
locais na Java Edition 1.18, não código nem proporções do Minecraft:
https://feedback.minecraft.net/hc/en-us/articles/4415128577293-Minecraft-Java-Edition-1-18

```sh
cargo test --locked --release --test dot_aquiferos_profundos --test geografia_v8
cargo run --locked --release --example dot_cavernas_aquifero
CAVE_INLAND=1 cargo run --locked --release --example dot_cavernas_aquifero
cargo run --locked --release --example dot_qa_aquiferos -- /tmp/techcraft-aqui-qa-novo
```

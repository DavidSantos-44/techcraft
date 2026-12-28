## Serra • lhama

Base `c1a911cecaddf2100b9d3c090b7474e89445091d`. Branch `astra/lhama-visual`. A frente começou em `12f2ee9d` e foi atualizada localmente após a consolidação das outras frentes. Integração em `qa-aldeia`, incluindo limpeza das poses ao trocar de cena.

![Base, comerciante, cuspe e caravana](docs/serra.jpg)

Capturas controladas do renderizador do jogo. O pacote contém poses e contagens por parte, sem a lista de voxels. Reconstruí a forma por amostragem procedural e usei a paleta e as vistas fornecidas como referência. Não há dependência de arquivo local. As contagens diferem do modelo de referência.

### Identificação e comportamento

- `aldeia_zumbi::Lhama` → Lhama. No renderizador Serra, 0 corpo, 1 pescoço, 2 cabeça, 3–4 orelhas, 5–8 pernas FE/FD/TE/TD, 9 rabo, 10 tapete, 11 arreio, 12–13 baús, 14 sino e 15 cuspe.
- Marcha diagonal pela distância percorrida, levantamento dos cascos, balanço da cabeça e do pescoço, orelhas, franja, sino e rabo. A caravana usa o ponto anterior de cada seguidora, desacelera ao parar e evita aproximar ainda mais vizinhos sobrepostos. Sem desvio de obstáculos novo.
- Líder selecionada pela mecânica atual e lhamas não domadas da visita usam visual de comerciante. Baús dependem do equipamento real. A decoração comum respeita o corante do jogo. O save não tem pelagem nem idade. Sem decoração, a força seleciona creme, marrom, cinza ou branca. O filhote aparece apenas na cena de teste, com escala 0,55 e fator relativo 1,32 na cabeça e orelhas, pois faltam escalas individuais no JSON.
- O disparo reage ao contato existente. A cabeça avança e recua, o projétil percorre um arco com três gotas. Dano e bloqueio continuam imediatos. O arco é visual e não faz uma segunda consulta de colisão. Mantidas as sete partículas no início do efeito e a regra do Pacífico.

### Geometria

Malhas compartilhadas por instâncias, agrupadas em células de 1, 2 e 4 voxels por eixo. A cor muda por instância. Entrada inicial abaixo de 6,5 blocos, até 9,5 e acima de 9,5, com histerese de 0,5 bloco. A coluna de cuspe conta um projétil sem as gotas adicionais.

| Grade | Base com tapete | Comerciante com baús | Cuspindo |
|---|---:|---:|---:|
| 1/32 | 16.180 | 16.506 | 16.264 |
| 1/16 | 1.624 | 1.806 | 1.636 |
| 1/8 | 336 | 422 | 348 |

### Medição

Cena controlada com câmera a 23 blocos do centro, 768×480, seed 20261212, Vulkan llvmpipe por CPU, 10 quadros de aquecimento e 20 cronometrados com sincronização. Lhamas em marcha em filas de até dez com uma comerciante por fila. Inclui poses, envio de instâncias e desenho. Todas estão no LOD distante. A posição das filas é programada e não inclui o custo da simulação da aldeia. Falta medir o jogo completo no preset normal e na GTX 1650.

| Lhamas | Rodada 1 FPS / ms | Rodada 2 FPS / ms | Rodada 3 FPS / ms | Mediana FPS / ms |
|---:|---:|---:|---:|---:|
| 1 | 139,25 / 7,182 | 186,89 / 5,351 | 175,59 / 5,695 | 175,59 / 5,695 |
| 10 | 283,23 / 3,531 | 232,13 / 4,308 | 173,96 / 5,748 | 232,13 / 4,308 |
| 50 | 106,41 / 9,398 | 115,38 / 8,667 | 78,84 / 12,684 | 106,41 / 9,398 |

O pior quadro com uma lhama na primeira rodada foi de 46,981 ms. O tamanho curto das amostras e a variação do ambiente limitam comparações. Com 50, nenhuma rodada atingiu 180 FPS. A versão inicial com 494 triângulos por comerciante distante registrou 70,73 FPS com 50 antes da atualização de base. Simplifiquei o corpo, os membros e os baús distantes, preservando o detalhe próximo. Não atribuo toda a diferença ao LOD.

### Testes direcionados

- main-consolidada — 11 passaram, 0 falharam, 1.638 filtrados.
- render + qa-aldeia — 9 passaram, 0 falharam. O teste manual ignorado foi executado separadamente para as quatro capturas e as três medições.
- Verificações de malha e camadas, movimento de caravana, apoio dos cascos e encaixe do pescoço em 60 fases, contato do cuspe, Pacífico, carga e persistência. Sem alterações nos testes existentes. Suíte completa pendente.

~~~sh
cd jogo
cargo test --locked --features render,qa-aldeia --lib -- serra lhama llama spit caravana --nocapture
cargo test --locked --features render,qa-aldeia --lib -- serra_offscreen --ignored --nocapture
cargo test --locked --no-default-features --features main-consolidada --lib -- serra lhama llama spit caravana visual_boundary --nocapture
~~~

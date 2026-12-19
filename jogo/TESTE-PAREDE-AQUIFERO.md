# Bancada: parede natural de água no aquífero

Este cenário reproduz uma **parede de quatro blocos-fonte**, não uma cascata em movimento. É um caso com aparência semelhante ao relato, não a coordenada da captura do David.

```sh
cd jogo
cargo run --locked --release --example dot_qa_queda_aquifero -- <pasta-nova>
```

Use o diretório criado como pasta de trabalho do jogo e abra **QA parede do aquifero**. A câmera já mira a face natural: seed 0, posição X189 Y−22 Z38; a base da água está em X189 Y−21 Z32. O cenário usa a geração normal e não guarda chunks modificados. Não rode em uma pasta de instalação ou de saves existente.

Referência medida: os quatro blocos são fontes, nenhum tem direção de corrente, e o entorno ficou igual após cinco segundos de simulação iniciada como na abertura do mundo. A água parece uma parede porque o terreno foi gerado com essas fontes empilhadas. Não é a fresta horizontal entre chunks que o teste de malha cobre. A forma da queda em tela ainda não foi aprovada.

# Bancada: parede natural de água no aquífero

Este cenário reproduz uma **parede de quatro blocos-fonte**, não uma cascata em movimento. É um caso com aparência semelhante ao relato, não a coordenada da captura do David.

```sh
cd jogo
cargo run --locked --release --example dot_qa_queda_aquifero -- <pasta-nova>
```

Use o diretório criado como pasta de trabalho do jogo e abra **QA parede do aquifero**. A câmera já mira a face natural: seed 0, posição X189 Y−22 Z38; a base da água está em X189 Y−21 Z32. O cenário usa a geração normal e não guarda chunks modificados. Não rode em uma pasta de instalação ou de saves existente.

Referência medida: os quatro blocos são fontes, nenhum tem direção de corrente, e o entorno ficou igual após cinco segundos de simulação iniciada como na abertura do mundo. A água parece uma parede porque o terreno foi gerado com essas fontes empilhadas. Não é a fresta horizontal entre chunks que o teste de malha cobre. A forma da queda em tela ainda não foi aprovada.

Também há um recorte natural na faixa da ardósia:

```sh
cargo run --locked --release --example dot_qa_queda_aquifero -- <outra-pasta-nova> --profundo
```

Abra **QA aquifero profundo**. Na seed 0, a câmera fica em X160 Y−33 Z77, olhando a faixa em X154 Y−33 Z77. São quatro fontes, uma com corrente horizontal e nenhuma com queda. A região junto à câmera não sofreu mudanças em 1.200 ticks simulados com os avisos da abertura do mundo. Este recorte é um diagnóstico separado: não modifica geração, fluido, shaders ou saves existentes e não demonstra que o fluxo da cascata foi corrigido.

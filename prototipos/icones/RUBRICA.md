# Laboratório visual e critérios de revisão

Compare a descrição funcional à esquerda com a solução autoral à direita na tabela abaixo e abra a [folha de contato](resultados/contato.png) para as duas provas, cor e silhueta. As referências são descrições de objetos e materiais. Não usei uma imagem de referência, textura externa ou arte de terceiros.

| # / item | Referência por função/material | Três detalhes de desenho a conferir |
|---|---|---|
| 1 Engrenagem | Aro de aço transmite torque por dentes, mancal de ferro recebe o eixo | Oito dentes; furo central quadrado 2×2; flancos chanfrados com sombras laterais |
| 2 Eixo | Veio diagonal linear, encaixes de ferro e face clara de aço | Pino de ponta; dois ombros; entalhe escuro no veio |
| 3 Correia | Anel flexível oval de borracha desaturada | Abertura contínua; borda de tensão iluminada; parede baixa escurecida |
| 4 Roda d’água | Aro de madeira, oito pás entre cubo ferroso e perímetro | Oito vãos entre pás; cubo frio; aro arredondado de madeira |
| 5 Manivela | Ferro dobrado transfere torque entre montagem e pega de madeira | Joelho em L; ombro largo; pega de madeira na extremidade |
| 6 Placa | Laminação de aço em perspectiva oblíqua | Face planar larga; espessura abaixo; vinco claro-escuro diagonal |
| 7 Bobina | Carretel de ferro sustenta espiras de cobre com ponta livre | Duas flanges; bandas verticais de espira; cauda curva de cobre |
| 8 Conduíte | Dois terminais quadrados de latão, corpo em ombros e canal fino | Dois conectores; energia de 1 px; mudança de direção entre terminais |
| 9 Terminal | Monitor de bancada com tela abaixo da moldura e base de teclas | Tela rebaixada; sinais de leitura; base saliente com teclas |
| 10 Motor | Família de máquinas, variante de torque/cobre | Carcaça chanfrada; rotor em cruz; pés de apoio |
| 11 Gerador | Família de máquinas, variante de indução/latão | Carcaça chanfrada; ferradura aberta; descarga no centro |
| 12 Controlador | Família de máquinas, painel de sinal/energia | Carcaça chanfrada; traço em degrau; terminais de latão |
| 13 Célula de dados | Família de máquinas, bandejas de dados e pino de estado | Carcaça chanfrada; três bandejas; pino de estado |

## Portão técnico e rubrica editorial

Primeiro, um erro técnico reprova independentemente da nota: 16×16, margem transparente nas quatro bordas, dimensão dominante de 12–14 px (15 seria incompatível com margem de um nos dois lados), alfa binário, sete rampas de cinco valores estritamente crescentes e cor de paleta válida. Testes adicionais conferem furos, oito projeções da engrenagem e oito vãos da roda, canal contínuo de um pixel de largura, carcaça idêntica fora de 5×5 e quatro máscaras internas distintas, PNG RGBA decodificado e ampliação nearest exata.

A tabela abaixo é **autoavaliação editorial**, após olhar a prova de contato e a renderização PNG nativa de 16 px na bancada. Não representa teste cego com jogadores ou aprovação independente. Colunas: **S** = silhueta (30), **M** = materiais, contorno de cor e luz superior esquerda (25), **D** = distinção de três detalhes de função (25), **N** = leitura na escala nativa (20). Para máquinas, S avalia reconhecimento de *carcaça de máquina*; o SKU depende do painel 5×5 em cor. O corte de 85 é de revisão editorial, não um certificado de acessibilidade, contraste de todos os fundos ou desempenho.

| ID | S /30 | M /25 | D /25 | N /20 | Total /100 | Risco de leitura que restou |
|---|---:|---:|---:|---:|---:|---|
| engrenagem | 29 | 23 | 24 | 19 | **95** | Furo de 2×2 deve ficar aberto após importação |
| eixo | 26 | 23 | 23 | 18 | **90** | Entalhe pequeno se o fundo for muito escuro |
| correia | 29 | 22 | 22 | 18 | **91** | Baixo contraste da borracha em fundo escuro |
| roda_dagua | 28 | 23 | 23 | 18 | **92** | Vãos pequenos entre as pás; nearest é essencial |
| manivela | 29 | 23 | 24 | 19 | **95** | Lê como manivela pelo cabo e pela montagem juntos |
| placa | 26 | 24 | 22 | 18 | **90** | Pode ler como chapa sem perceber a espessura |
| bobina | 28 | 24 | 24 | 18 | **94** | A cauda usa poucos pixels; confirmar contra fundo do jogo |
| conduite | 28 | 24 | 24 | 18 | **94** | Canal de 1 px perde leitura com mip/filtro |
| terminal | 28 | 24 | 23 | 18 | **93** | Teclas são leitura secundária |
| motor | 26 | 23 | 23 | 18 | **90** | Variante só identificável por mecanismo em cor |
| gerador | 26 | 24 | 22 | 17 | **89** | Ferradura e descarga pequenas em 1× |
| controlador | 26 | 24 | 22 | 18 | **90** | Terminais não devem depender de cor apenas |
| celula_dados | 26 | 24 | 23 | 18 | **91** | Pino é detalhe; leitura principal vem das bandejas |

### Correções e medidas reais

- No primeiro contato, eixo e conduíte tinham contornos pretos de uma barra diagonal parecida; refiz o conduíte com conectores quadrados maiores, ombros e canal contínuo de 1 px. Os mecanismos das máquinas mudam o desenho ativo, não só a cor.
- A primeira roda radial tinha diagonais unidas apenas pelos cantos; o teste de conectividade de quatro vizinhos encontrou os pixels soltos. Eu alarguei as diagonais em um pixel, preservei oito vãos e contornei o aro externo em tons de madeira. O primeiro inventário também sinalizou materiais declarados sem uso, agora removidos.
- **13/13 aprovados no portão técnico, 8/8 testes automatizados**, sete rampas e 35 cores distintas. Larguras 13–14 px, alturas 12–14 px. A CLI reproduziu a folha e as métricas exatamente no ensaio, incluindo os hashes dos 13 PNGs. Arquivos `resultados/testes.txt` e `resultados/metricas.json`.
- **Medição offline, não de frame:** AMD EPYC 9V74 Linux x86-64, Python 3.12.16, 30 medições por operação após três aquecimentos, sem E/S. P50: validação **3,542 ms**; codificação dos 13 PNGs **0,813 ms**; contato 6× **26,199 ms**. P95 e máximos em `resultados/benchmark.txt`. Nenhuma dessas operações precisa rodar no jogo.
- **Estimativa de integração:** os 13 tiles RGBA8 têm **13 KiB** brutos no nível base, sem overhead ou mipmaps. Um atlas dedicado 64×64 RGBA8 teria **16 KiB** brutos. Preferir o atlas já existente: o incremento de chamadas de desenho deve ser **zero** se ficar no mesmo lote de UI; reservar hipótese de até **0,01 ms/frame** para seleção de UV/itens, não medida. Nenhum teste de FPS, CPU ou GPU no Ryzen 5 5600H/GTX 1650; confirmar custo e visual na build de integração sem rebaixar o preset.

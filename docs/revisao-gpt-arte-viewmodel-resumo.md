# Revisão GPT de arte e viewmodel — resumo do Muse (2026-12-13)

Fonte: conversa compartilhada pelo David (Tarefa 3 do pacote-gpt.md).
Resumo em palavras próprias, para a frente pós-v8 de ícones + item na mão.

## Dois problemas separados
Arte (ícones próprios na mesma linguagem vanilla) e técnica (pipeline
do viewmodel). Detalhe a mais não conserta nenhum dos dois.

## Arte dos ícones próprios
- Objeto físico, não logotipo: espessura, superfícies, cavidades, luz
  implícita superior esquerda, rampa de 5 níveis por material.
- Silhueta reconhecível preenchida de preto; 16×16, margem de 1 px,
  dimensão dominante 12–15 px, contorno de 1 px na cor do material
  (nunca preto puro universal; lado inferior/direito mais escuro).
- Biblioteca de materiais compartilhada (aço, ferro, cobre, latão,
  madeira, borracha, energia) com rampas próprias; item simples 4–6
  cores, máquina 10–16; tecnologia pela construção, não por neon.
- Pixel com função: clusters de superfície, três detalhes legíveis
  vencem dez ilegíveis; sem antialiasing, alpha binário, nearest.
- Máquina colocável: inventário mostra miniatura do modelo 3D real,
  não desenho que diverge do bloco. Família de máquinas com carcaça
  comum e mecanismo frontal ~5×5 que muda a geometria, não só a cor.
- Especificações por item (engrenagem 8 dentes + furo, eixo com
  encaixes, correia anel de borracha, roda d'água 6–8 pás, manivela
  dobrada, placa larga e fina, bobina com ponta de fio, conduíte com
  conectores e linha de energia de 1 px, terminal com tela embutida).

## Viewmodel (item na mão)
- Três categorias com geometria e pose próprias: item plano extrudado,
  ferramenta extrudada (pose handheld), bloco como modelo 3D.
- Extrusão pela máscara alpha: frente/verso + paredes laterais seguindo
  a silhueta, inclusive furos internos; espessura ~1/16 de bloco;
  malha em cache, gerada no carregamento, nunca por frame.
- Pass próprio: projeção fixa da mão, depth próprio (não atravessa
  parede), alpha cutout, nearest; mundo → mão → interface.
- Pose por categoria configurável, item no canto inferior direito sem
  invadir a mira; transformações de referência lidas dos JSON do pacote
  do David, não de memória.
- Diagnóstico com textura UV_DEBUG assimétrica antes de mexer em item
  real; tabela sintoma→causa (esticado, espelhado, gigante, papel,
  furo sumindo, escuro = sombreamento duplo etc.).
- Iluminação da mão leve (sprite já tem sombra desenhada), modulada
  pela luz do local; sRGB correto, sem gama dupla.
- Resolução da textura independente da escala física (pacote 32×32
  não dobra o item).

## Controle de qualidade
- Laboratório visual: galeria lado a lado com referências vanilla por
  material/função, modos silhueta/cinza/fundo claro e escuro/rotação.
- Rubrica ponderada (silhueta, coerência vanilla, luz, material,
  legibilidade 16×16, função, integração), mínimo ~85/100, defeito
  técnico reprova independente da nota.
- Matriz: resoluções, proporções, FOV, mãos, movimento, luz, pacotes.
- Capturas determinísticas de regressão com tolerância pequena.

## Ordem sugerida
Pipeline → extrusão/categorias → laboratório → direção de arte →
componentes → máquinas → regressão. (Estimativa dele ignorada:
David pediu sem estimativa de tempo, excelência primeiro.)

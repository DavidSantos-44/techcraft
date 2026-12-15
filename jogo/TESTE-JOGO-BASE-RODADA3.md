# TechCraft: teste integrado, rodada 3

Se for baixar só uma prévia, use esta. Extraia em pasta nova e abra
`Iniciar-teste-cumulativo.cmd`. Use os mundos descartáveis, sem importar
saves pessoais. O atualizador está desligado. Não repita o que já passou.

## 1. Comece pelo que você viu

- **QA rio encosta 1 e 2 / QA corrente na neve**: não deve haver interrupção
  de água na encosta ou na costura. Na neve, confira o fluxo ao longo do leito.
- **QA vila e apoios**: procure espaços entre postes e lanternas e entre
  telhado e parede. Confira o poço e a variedade de casas. O roteiro não
  substitui visitar outras vilas.
- **QA Pinheiro alto / Selva gigante / Floresta escura**: confira se a copa
  cobre o topo e se as alturas diferem. A selva é alta, a floresta escura
  é mais baixa, e as duas últimas têm tronco 2×2.

## 2. Se quiser ver as últimas mecânicas

- **QA 1 - queda com borda de agua / QA 2 - queda seca de controle**:
  segure W da plataforma até pousar. A água tocando só o corpo preserva os
  corações; o piso seco tira vida.
- **QA 1 barco cais diagonal / QA 2 barco cais com teto**: sente no barco
  sem girar a câmera e aperte Control. A primeira saída é no cais seco; na
  segunda, o teto baixo obriga a procurar uma saída livre ao lado.
- **QA Porta de madeira e redstone**: desligue e ligue a alavanca. As
  duas metades abrem e fecham juntas, sem mudar a porta de controle.
  Essa bancada é v29 e não abre em versões antigas.
- **QA Tocha de redstone de chao**: ligue a alavanca e acompanhe a tocha e
  a lâmpada apagando. Desligar acende as duas. Quebrar o apoio derruba
  uma tocha e apaga a lâmpada.

- **QA 1 - folego ao emergir / QA 2 - dano sem ar**: no primeiro, suba
  com Espaço e mergulhe de novo; o ar recupera aos poucos. No segundo,
  o fôlego já começa curto: depois que acaba, o dano vem em intervalos
  sem devolver bolhas. Saia com Espaço antes que a vida acabe.

O arquivo TESTE-FOLEGO.md explica as duas bancadas. O formato não mudou,
mas não alterne versões com um save pessoal sem ar: o executável antigo
pode antecipar um dano ao retomar a fase submersa.

Basta informar o nome da cena e o que falhou. Use o preset Bonito para
comparar a tela; esta prévia não é uma medição de FPS do Acer.

# Eco · Guardião da Cidade Ancestral

![Neutro, escutando e preparação sônica](docs/eco-poses.jpg)

## Abrir a prévia

Extraia o ZIP completo em uma pasta nova e execute `INICIAR.cmd`. Selecione Jogar. O pacote tem o executável Win64 e dois mundos independentes. Para restaurar os cenários, extraia outra cópia em uma pasta vazia.

* **Astra Eco** abre em criativo. Observe a subida de três segundos e a respiração. Circule o Guardião e afaste-se além de 24 e 64 blocos. No último nível, os fios somem e o núcleo passa a acompanhar a câmera. Volte e observe as articulações de perto. Após silêncio prolongado o Guardião volta ao chão.
* **Eco Combate** abre em sobrevivência. Fique no ponto inicial para ver a preparação e o disparo sônico. O Guardião pode matar o jogador. Aproxime-se para testar o golpe com um braço. Use o arco e a espada para conferir os efeitos de dano. O tempo do ataque é decidido pela IA. A primeira reação pode ser imediata.
* O atlas opcional é uma imagem PNG de 512 × 512 ao lado do executável, com o nome `atlas-warden.png`. O canal vermelho modula a luminosidade. Sem esse arquivo o jogo gera o padrão da pele.

## Reprodução em Linux

Use a pasta jogo, um diretório de saída novo e um adaptador Vulkan disponível. O teste gráfico fica fora da suíte automática porque lê o cenário preparado e precisa do adaptador.

```sh
export ASTRA_STAGE="$(mktemp -d)/eco"
cargo run --locked --profile test --features qa-cidade-ancestral --example astra_eco -- "$ASTRA_STAGE"
cargo test --locked --features qa-cidade-ancestral --test cidade_ancestral
cargo test --locked --lib --features render,qa-cidade-ancestral render::eco:: -- --include-ignored --nocapture --test-threads=1
cargo test --locked --lib --features main-consolidada -- 'render::eco::' 'render::umbra::tests' cidade guardiao --test-threads=1
```

Para retratos, rode o teste gráfico com `ASTRA_PORTRAIT=1` e `ASTRA_RGBA=/tmp/eco-front.rgba`. Troque front por listen, sonic ou three para as demais vistas. A saída contém pixels RGBA de 1152 × 1152. As poses são fixas para permitir comparação. O feixe e as partículas aparecem durante o jogo.

## Protocolo de desempenho

O teste abre o mundo Astra Eco com seed 430111 e área gerada de raio um chunk. Desenha uma plataforma e o Guardião a 7, 36 e 76 blocos horizontais do jogador, mirando 2,10 blocos acima do chão. Alterna a sentinela antiga e a nova na mesma posição, com mesma câmera e iluminação. Os quatro pares têm 16 quadros por condição. Descarte o primeiro par de aquecimento e compare a mediana das três médias de tempo por quadro.

A medição inclui composição das partes, envio, desenho e espera pela fila em uma textura de 768 × 480. Exclui geração inicial das malhas, simulação, apresentação, HUD e carregamento do terreno. A taxa equivalente é 1000 dividido pelo tempo em milissegundos. Para validar a meta de 180 FPS, repita também no jogo com a GTX 1650 de 4 GB, mesma resolução, preset, raio e posições nas duas versões.

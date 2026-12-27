# Gel · Slime

Base de main em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/slime-visual`. A opção `visual-slime-astra` integra `main-consolidada`.

![Tamanhos, frente, três quartos, vizinhos, compressão e salto](docs/gel.jpg)

## Modelo e transparência

`MobKind::Slime` mantém o nome Slime. Os tamanhos 1, 2 e 4 correspondem a pequeno, médio e grande, com escalas 0,5, 1 e 2. O cubo de magma continua no desenho anterior. O atlas de 256 × 256 veio do ZIP. O JSON descreve poses e contagens, mas não lista a ocupação voxel a voxel. Recriei a superfície pelas vistas fornecidas e escolhi os tons no atlas. Usei as **28 bolhas** do pedido. O JSON registra 46.

As malhas 0, 1, 2 e 3 correspondem a núcleo com rosto, exterior da casca, parede da cavidade e cubo usado para bolhas e gotas. A grade do projeto funde faces de mesma cor na inicialização. O renderer adapta o desenho instanciado das frentes anteriores do TechCraft. Os núcleos são agrupados por nível em até três chamadas de desenho. A casca tem três células de espessura no trecho plano, aproximadamente 0,094 bloco.

Após os opacos e o céu, o jogo ordena os grupos translúcidos por distância decrescente. Desenha a parede externa traseira, a interna traseira, as bolhas ordenadas e depois as duas superfícies dianteiras. Os dois sentidos usam descarte de faces opostas em passes sem gravação de profundidade. As gotas de cada splash também são ordenadas. A ordenação é por grupo e não resolve todas as interseções físicas entre volumes ou com água e vidro, que seguem a etapa de translucidez do mundo.

## Movimento

A altura de voo vem da simulação. A animação aplica as escalas, inclinações e o deslocamento relativo do núcleo das poses do JSON, sem somar outra trajetória ao salto. Usa o relógio de pulo, a velocidade vertical e a troca de contato com o chão. A recuperação combina mola amortecida e respiração. As bolhas sobem e reaparecem embaixo. Cada evento de splash lança 40 gotas com vida de 0,4 a 0,8 s.

A divisão chama o código existente. O deslocamento para fora nos filhos é visual e retorna à posição física. O efeito de morte acompanha o caminho de drops que recebe o mob. Não alterei IA, posição física, dano, loot, spawn ou save. O rastreamento do salto acontece no desenho e pode perder eventos fora da câmera. Há espaço para 256 slimes e 256 splashes. O desenho anterior atende slimes excedentes.

## Geometria

| Grade | Distância | Triângulos de malha por slime |
|---|---|---:|
| 1/32 | < 24 | 12.570 |
| 1/16 | 24 a 48 | 3.814 |
| 1/8 | > 48 | 220 |

O total inclui as bolhas instanciadas, exceto no nível distante, que usa casca de caixa simples. Cada splash completo acrescenta 480 triângulos. A contagem de malha considera cada parede uma vez. As paredes são submetidas duas vezes com descarte oposto. A referência próxima tem 15.964 triângulos. O agrupamento de 2³ e 4³ células ocorre apenas na preparação.

## Reprodução a partir de jogo/

```bash
cargo test --locked --lib -- --test-threads=2
cargo test --locked --features visual-slime-astra --lib -- gel:: slime --nocapture
cargo test --locked --features main-consolidada --lib -- gel:: slime --nocapture
cargo test --locked --features visual-slime-astra --lib gel_offscreen -- --ignored --nocapture
```

## Desempenho

Vulkan por software no Linux, llvmpipe Mesa 25.0.7, LLVM 19.1.7, perfil de teste, 768 × 480. O mesmo grupo ocupa as mesmas posições e fases de pulo em cada comparação. Uma criatura de tamanho 2 fica a 31 blocos. Os grupos maiores alternam tamanhos 2, 1 e 4. O grupo de dez fica a 18 blocos de profundidade. Com cinquenta, as cinco fileiras ficam a 18, 27, 37, 51 e 60 blocos. Sem LOD, todas usam a malha próxima. O LOD seleciona por distância à câmera.

O ensaio fora da tela inclui preparação das poses, ordenação, envio e espera pela GPU virtual. Uma rodada de aquecimento por configuração e depois 20 quadros medidos após descartar os dez primeiros de cada rodada. Média e pior tempo em ms. Não inclui simulação completa, HUD ou carregamento contínuo de terreno.

| Slimes | LOD | FPS | Média ms | Pior ms |
|---:|---|---:|---:|---:|
| 1 | desligado | 288,76 | 3,463 | 3,920 |
| 1 | ligado | 592,35 | 1,688 | 1,984 |
| 10 | desligado | 31,88 | 31,372 | 50,059 |
| 10 | ligado | 32,46 | 30,807 | 45,790 |
| 50 | desligado | 8,85 | 113,010 | 140,517 |
| 50 | ligado | 19,64 | 50,927 | 64,790 |

Com cinquenta slimes o tempo médio caiu de 113,010 para 50,927 ms. Com dez slimes próximos a diferença foi pequena. A amostra é curta e não permite concluir se o jogo atinge 180 FPS na GTX 1650. Essa placa não estava disponível.

## Testes

A seleção com `visual-slime-astra` teve 10 aprovados, zero falhas e 1 ignorado por padrão. O ignorado é a medição gráfica, executada à parte com sucesso. As capturas cobrem os três tamanhos, frente, três quartos, sobreposição, compressão e subida. Os testes novos exercitam escalas, poses, volume na recuperação, divisão dos três tamanhos, gotas e níveis de detalhe. Os testes existentes incluem divisão por combate, dano, salto, loot e reabertura do save.

A seleção em `main-consolidada` teve 10 aprovados, zero falhas e zero ignorados. As seleções se sobrepõem. A suíte padrão da biblioteca sem filtro passou com 747 aprovados, zero falhas e 12 ignorados em 330,66 s. Ela não ativa o renderizador. Não executei todos os alvos de integração externos da pasta tests.

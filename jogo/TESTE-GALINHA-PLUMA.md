# Pluma · Galinha e pintinho

Branch `astra/galinha-visual`, criada a partir de `main` em `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. O recurso `visual-galinha-astra` integra `main-consolidada`. A ligação ao jogo registra e desenha as instâncias de galinha, acompanha as mortes e limpa os estados visuais nas trocas de mundo. A física, os ovos, os sons, o inventário, os demais mobs, a IA e os dados de save continuam na base.

## Conferência no Windows

Extraia o ZIP inteiro em uma pasta nova, execute `INICIAR.cmd` e escolha Jogar.

1. Em **Astra Pluma**, circule a primeira fileira para ver as três adultas e o pintinho. Confira o serrilhado da crista, os olhos laterais, as penas das asas, os dedos e a cauda em leque. Afaste-se para conferir a mudança de detalhe aos 24 e acima de 48 blocos.
2. A segunda fileira demonstra as bicadas, a marcha no lugar e a batida de asas. A galeria criativa é uma exposição sem colisão.
3. Entre em **QA galinhas e ovos** para testar aves reais. O mundo de sobrevivência traz duas galinhas, 16 ovos e oito sementes. Teste os arremessos e confira as aves depois de salvar e reabrir. Extraia o pacote em outra pasta para reiniciar.

![Plumagens](docs/pluma-variantes.jpg)
![Frente, lado, três quartos, bicada, marcha e queda com asas abertas](docs/pluma-poses.jpg)

## Identificadores

| ID visual | Nome |
|---|---|
| 0 | Galinha branca |
| 1 | Galinha marrom |
| 2 | Galinha preta azulada |
| 3 | Pintinho amarelo |

Todos usam `MobKind::Chicken`. Sem um campo de plumagem, o desenho seleciona a cor pelo ID existente da ave adulta. A cor permanece estável enquanto esse ID for mantido. O indicador juvenil ativa o pintinho e oculta crista e barbela. A cabeça usa escala 0,82, bico 0,78, corpo 0,52, asas e cauda 0,45 e pernas 0,58.

Os dez grupos são corpo, cabeça, bico, crista, barbela, duas asas, leque e duas pernas. O atlas original fornecido está embutido. A escultura foi reconstruída pelas referências visuais e pivôs do JSON, que informa contagens sem a ocupação individual dos voxels. A silhueta e os detalhes podem diferir da referência de 7.906 triângulos.

A marcha usa a fase do jogo, com impulso e recuperação da cabeça. O estado Graze ativa sequências de três bicadas e uma perna raspa o chão. A velocidade vertical negativa abre as asas. A base aplica a gravidade geral e a animação não desacelera a queda. A pose de voo usa a altura real da ave em jogo. A queda lateral de morte usa a última pose próxima quando disponível. Não há ajuste de contato para terreno irregular.

## Triângulos por ave

| Distância em blocos | Grade | Branca, marrom ou preta azulada | Pintinho |
|---|---|---:|---:|
| Menos de 24 | 1/32 | 6.578 | 6.126 |
| 24 a 48 | 1/16 | 1.084 | 1.030 |
| Acima de 48 | 1/8 | 458 | 414 |

A malha de cada parte é calculada uma vez por nível, com agrupamentos de 2×2×2 e 4×4×4 nos níveis reduzidos. As aves compartilham as malhas e os buffers de instâncias. O limite é de 256 aves por nível, com o desenho original para excedentes.

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Astra Pluma e posiciona galinhas adultas com plumagens por ID em filas, com o mesmo ciclo de marcha. A referência chama o desenho antigo de caixas. Pluma inclui a atualização das poses e das instâncias. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho das galinhas e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Galinhas | Distância | Anterior | Pluma |
|---:|---:|---:|---:|
| 1 | 13 | 356,7 (2,80) | 229,3 (4,36) |
| 1 | 36 | 1340,7 (0,75) | 1138,2 (0,88) |
| 1 | 56 | 1368,6 (0,73) | 1334,4 (0,75) |
| 10 | 13 | 247,0 (4,05) | 107,2 (9,33) |
| 10 | 36 | 744,3 (1,34) | 552,2 (1,81) |
| 10 | 56 | 859,2 (1,16) | 875,5 (1,14) |
| 50 | 13 | 127,4 (7,85) | 32,9 (30,41) |
| 50 | 36 | 238,8 (4,19) | 191,1 (5,23) |
| 50 | 56 | 272,1 (3,68) | 398,9 (2,51) |

A maior perda aconteceu com 50 aves próximas. O tempo por quadro passou de 7,85 para 30,41 ms. Com 50 aves distantes, caiu de 3,68 para 2,51 ms. Esses números descrevem apenas o renderizador por software usado no teste.

## Reprodução a partir de jogo/

```bash
cargo test --locked --test dot_galinha
cargo test --locked --features main-consolidada --lib -- render::pluma:: chicken galinha eggs ovo --nocapture --test-threads=1
export ASTRA_STAGE="$(mktemp -d)/Pluma"
cargo run --locked --profile test --example astra_galinha -- "$ASTRA_STAGE"
cargo test --locked --features visual-galinha-astra --lib pluma_offscreen -- --ignored --nocapture
cargo run --locked --profile test --example dot_qa_galinha -- "$(mktemp -d)/Galinhas"
```

## Resultados

- Seleção com `main-consolidada` — 42 passaram, zero falhas. Inclui os quatro novos testes de pose, asas, marcha, pintinho, bicada, âncoras, plumagem e LOD.
- Seleção com `visual-galinha-astra` — 41 passaram, zero falhas. O teste gráfico ignorado por padrão passou separadamente. As seleções se sobrepõem e incluem correspondências parciais dos filtros. A suíte completa não foi executada.
- Integração `dot_galinha` — 4 passaram, zero falhas. Na simulação do mundo QA nasceram três pintinhos em 16 arremessos, o primeiro no sexto ovo. As cinco aves persistiram.
- Compilação release para Windows x64 concluída no Linux. ZIP verificado por descompressão. Execução em Windows e aprovação visual pelo David pendentes.

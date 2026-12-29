# Escarpa • Cabra

Base `c1a911cecaddf2100b9d3c090b7474e89445091d` da main. Branch `astra/cabra-visual`, sem merge.

![Oito vistas no renderizador Escarpa](docs/escarpa.jpg)

Na primeira fila estão frente, perfil, um chifre e filhote. Na segunda estão marcha, salto, investida e gritadora. As capturas são do renderizador fora da tela com piso de teste.

## Modelo e comportamento

- `MobKind::Goat` → cabra, código 10 no curral. `goat_screaming()` distingue a cabra gritadora. Os índices 0 a 21 em `src/render/escarpa/reference.rs` seguem os nomes do JSON. A feature `visual-cabra-astra` faz parte de `main-consolidada`.
- O pacote tem pivôs, paleta, poses, renders e contagens. Não há lista de voxels. Reconstruí os volumes proceduralmente e calibrei a densidade de variação tonal pelo orçamento. As contagens totais coincidem, mas a forma e a divisão por peça são aproximações. Cores da especificação e do atlas original transcritas em código. Sem leitura externa obrigatória.
- Malha comum com chifres e expressão opcionais. O jogo já salva a variante e a contagem de chifres. Com um chifre, o ID persistente par mantém o esquerdo, ímpar o direito. Não há escolha manual do lado. A cabeçada contra sólido passou de queda aleatória para um item por impacto válido de adulta com chifres. A cabra selvagem passa para o registro persistente se houver espaço no curral.
- Marcha diagonal, olhar, ruminação, orelhas, cauda, agachamento, salto, amortecimento, raspagem da pata e recuo. A física dá a altura do salto. O deslocamento global da pose aérea foi descontado para evitar elevação dupla. Filhote em escala 0,5 com escalas relativas 1,18 na cabeça e orelhas, 0,8 na mandíbula e 0,6 nos chifres. Acompanha o adulto mais próximo.
- Mantidas a reprodução com trigo, a raridade nativa, a recarga menor e o empurrão maior da gritadora. Grito por síntese procedural ao preparar o ataque. A ordenha reaproveita a transação do balde. A base não tinha temporizador próprio para cabras. Adotei 0,7 s de reação e bloqueio após sucesso.
- Agrupamento por peça e nível. Cada nível suporta 128 instâncias de cada peça. Distâncias iniciais 10,5 e 20,5 blocos com histerese de 0,5 e corte após 64. O nível distante simplifica olhos e chifres.

| Grade | Normal | Gritadora | Sem chifre direito |
|---|---:|---:|---:|
| 1/32 | 14.040 | 14.304 | 13.728 |
| 1/16 | 868 | 956 | 800 |
| 1/8 | 534 | 582 | 506 |

## Mundo de teste

Copie a pasta `qa/escarpa/astra-cabras` para `mundos/astra-cabras` na instalação desta branch. Preserve o nome da pasta e faça backup se ela já existir. Abra **Astra Cabras**. A plataforma é elevada e sem guarda-corpo.

1. Logo ao abrir, olhe à direita. A cabra de X 13,5 investe na parede de pedra e solta um chifre. A cena inicia a investida automaticamente e usa a colisão e o item do jogo. Para repetir do início use uma cópia limpa do mundo.
2. Mire na cabra adulta à frente com o balde do primeiro espaço e clique com o botão direito. Confirme o leite.
3. Na fileira de Z 9 há filhote, marcha no lugar e salto junto à escada. Na de Z 4 estão normal, gritadora e cabra de um chifre. Essas seis estações são demonstrações controladas pela seed 20261231 e pela pasta acima. O salto da estação usa arco programado.
4. Salve, volte ao título e reabra. O teste automatizado também confere variante, lado do chifre e idade nos registros restaurados.

## Medições

Teste fora da tela em Vulkan por CPU (llvmpipe, Mesa 25.0.7, LLVM 19.1.7), perfil de teste, 768 × 480, seed 20261212, terreno e grupo andando, centro a 23 blocos. Predominam os níveis médio e distante. Cada execução usa 10 quadros de aquecimento e 20 medidos com espera de conclusão. Inclui poses, upload e desenho. Não inclui interface, simulação completa nem apresentação. O ambiente não expõe a GTX 1650.

| Cabras | FPS das três execuções | Mediana FPS | Mediana dos tempos médios | Pior quadro |
|---:|---|---:|---:|---:|
| 1 | 87,89 / 185,78 / 185,34 | 185,34 | 5,395 ms | 17,640 ms |
| 10 | 91,44 / 153,58 / 142,20 | 142,20 | 7,032 ms | 21,357 ms |
| 50 | 54,18 / 55,36 / 41,16 | 54,18 | 18,456 ms | 52,873 ms |

Houve grande variação inclusive com uma cabra. Nenhuma rodada de 10 ou 50 alcançou 180 FPS. A meta no hardware do David segue sem validação.

## Verificação

- `cargo test --locked --features visual-cabra-astra --lib -- goat cabra escarpa milk --nocapture` · 7 passaram, 0 falharam, 1 benchmark ignorado pelo comando. Inclui impacto, ordenha, recarga, diagonais, escalas, apoio, peças opcionais e histerese.
- `cargo test --locked --features visual-cabra-astra --lib escarpa_offscreen -- --ignored --nocapture` · benchmark executado separadamente. Para retratos, use ASTRA_PORTRAIT=1 e ASTRA_RGBA com terminação -front.rgba, -side.rgba, -single.rgba, -baby.rgba, -walk.rgba, -jump.rgba, -ram.rgba ou -scream.rgba.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- --test-threads=3` · 1.555 passaram, 0 falharam, 93 ignorados. Os testes focados também fazem parte da suíte.

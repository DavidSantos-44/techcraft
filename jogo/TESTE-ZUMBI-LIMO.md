# Limo · Família do zumbi

Branch `astra/zumbi-visual`, baseada em `main` no commit `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. A opção `visual-zumbi-astra` integra `main-consolidada`. O desenho é usado também em mundos normais quando o jogo fornece esses mobs ao renderizador.

| ID visual | ID existente | Nome | Camadas |
|---|---|---|---|
| 0 | Zombie | Zumbi | Corpo comum |
| 1 | Husk | Zumbi do deserto | Seis grupos de ataduras |
| 2 | Drowned | Afogado | Algas, cracas e suporte ao tridente existente |
| 3 | ZombieVillager | Aldeão zumbi | Nariz e robe |
| baby | is_juvenile() | Bebê | Escala por segmento |

## Como conferir

Extraia o ZIP em uma pasta nova, abra `INICIAR.cmd`, escolha Jogar e entre em **Astra Limo**. A primeira fileira mostra as quatro variantes e um bebê. O comum repete o ataque e o Afogado demonstra a remada. Na segunda fileira, confira as peças de couro, ferro, ouro, diamante e malha e a camada de espada. Os modelos da galeria são demonstrações sem colisão. Circule a fileira, confira as costas e observe a mudança de detalhe a 24 e 49 blocos.

![Família](docs/limo-variantes.jpg)
![Frente, lado, três quartos, golpe, marcha e armadura](docs/limo-poses.jpg)

## Modelo e animação

A escultura usa o atlas de 256 × 256 fornecido pelo David. A malha foi reconstruída pelas referências v2. O JSON traz nomes, pais, poses e contagens, sem a ocupação individual dos voxels. Há diferenças de forma e contagem em relação aos 10.258 triângulos do comum e 29.552 de todas as peças de referência. Os olhos usam emissão no material, sem luz dinâmica.

O esqueleto articula cabeça, tronco e oito segmentos dos membros. O bebê usa escalas 0,80 na cabeça, 0,55 no torso, 0,60 e 0,58 nos braços, 0,50 e 0,48 nas pernas. A marcha usa velocidade e fase do jogo. A animação inclui respiração, cabeça oscilante, braços estendidos, arrasto dos pés, golpe pelo intervalo de ataque, flash e remada ao detectar água no Afogado.

As 27 peças são compartilhadas por instâncias em lotes. A inicialização agrupa os voxels em células de 1, 2 e 4 por eixo, preservando olhos e suturas, e combina faces por material. Perto fica abaixo de 24 blocos, médio de 24 a 48 inclusive e longe acima de 48. O limite é 256 instâncias por nível. O excedente segue o desenho anterior.

### Triângulos por modelo

| Modelo | 1/32 | 1/16 | 1/8 |
|---|---:|---:|---:|
| Comum e bebê | 8706 | 760 | 398 |
| Husk | 16306 | 2202 | 996 |
| Afogado | 12870 | 1410 | 770 |
| Aldeão zumbi | 10952 | 894 | 482 |
| Comum equipado | 13362 | 952 | 580 |
| Todas as peças | 27372 | 3178 | 1634 |

A última linha soma peças mutuamente exclusivas. As cinco camadas de equipamento são independentes. A galeria usa os materiais 1 a 5 e reserva 0 para ausência. Os mobs desta base não expõem slots genéricos desses equipamentos nem as roupas profissionais do aldeão vivo. O bebê respeita o indicador juvenil disponível. Não foram adicionados spawn de bebês, profissões, inventário, itens, sons ou dados de save. Os golpes acompanham o início do cooldown e não antecipam o evento de dano.

## Reprodução a partir de jogo/

```sh
cargo test --locked --features qa-aldeia --test aldeia_zumbi
cargo test --locked --features main-consolidada --lib -- render::limo:: zombie zumbi drowned husk afogado --nocapture --test-threads=1
export ASTRA_STAGE="$(mktemp -d)/Limo"
cargo run --locked --profile test --example astra_zumbi -- "$ASTRA_STAGE"
cargo test --locked --features visual-zumbi-astra --lib limo_offscreen -- --ignored --nocapture
```

## Desempenho medido

Vulkan via llvmpipe, Mesa 25.0.7, LLVM 19.1.7, CPU Linux. Perfil de teste sem otimizações, 768 × 480, câmera frontal fixa sobre uma plataforma. O teste abre Astra Limo e posiciona os modelos em filas, repetindo comum, Husk, Afogado e aldeão zumbi. Com um modelo aparece somente o comum. A referência chama o desenho antigo de caixas. Limo inclui a atualização das poses e das instâncias. As duas versões usam a mesma câmera e o mesmo piso em cada distância.

Cada célula mostra **FPS (ms por quadro)**. Mediana de três lotes de 16 quadros após descartar o primeiro lote de cada versão, alternando anterior e nova. Inclui preparação, envio e espera da GPU virtual. A cena isola o desenho dos zumbis e do piso, sem HUD, streaming ou simulação completa. A rota oficial em Bonito na GTX 1650 e a meta de 180 FPS continuam sem validação.

| Zumbis | Distância | Anterior | Limo |
|---:|---:|---:|---:|
| 1 | 13 | 392,3 (2,55) | 241,1 (4,15) |
| 1 | 36 | 1326,3 (0,75) | 1108,6 (0,90) |
| 1 | 56 | 1487,7 (0,67) | 1279,6 (0,78) |
| 10 | 13 | 276,5 (3,62) | 58,1 (17,20) |
| 10 | 36 | 847,0 (1,18) | 476,9 (2,10) |
| 10 | 56 | 971,9 (1,03) | 684,7 (1,46) |
| 50 | 13 | 145,7 (6,86) | 16,7 (59,74) |
| 50 | 36 | 331,4 (3,02) | 94,3 (10,61) |
| 50 | 56 | 341,2 (2,93) | 237,8 (4,20) |

O custo subiu nos nove cenários. O pior resultado foi com 50 zumbis a 13 blocos, de 6,86 para 59,74 ms por quadro. A aprovação de desempenho segue pendente.

## Validação

| Recorte | Passaram | Falharam | Ignorados |
|---|---:|---:|---:|
| Biblioteca isolada | 18 | 0 | 1 |
| Biblioteca consolidada | 19 | 0 | 0 |
| Integração aldeia_zumbi | 10 | 0 | 0 |
| Medição gráfica separada | 1 | 0 | 0 |

Os recortes de biblioteca se sobrepõem e incluem três testes novos de malhas, articulações e camadas. O teste gráfico ignorado na configuração isolada foi executado à parte, também para gerar dez capturas. A suíte completa não foi executada. A compilação cruzada Win64 passou, assim como a conferência de integridade do ZIP e a gravação e releitura da galeria. Falta abrir o executável no Windows e avaliar as poses em jogo.

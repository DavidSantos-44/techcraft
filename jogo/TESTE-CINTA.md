## Cinta • Tatu

Base da main `c1a911cecaddf2100b9d3c090b7474e89445091d`. Branch `astra/armadillo-visual`. Mapeamento existente `MobKind::Armadillo` → tatu. Cinta é o renderizador.

![Adulto, frente, perfil, filhote, trote, farejo, meio enrolado e bola](docs/cinta.jpg)

### Modelo e movimento

Reconstrução procedural a partir da paleta, referências visuais e poses do David. O JSON traz totais e pivôs sem grade de ocupação individual. A fidelidade visual ainda depende da revisão do David. Sem recursos externos obrigatórios.

- 24 peças compartilhadas entre idades, filhote a 0,55 com cabeça e orelhas ampliadas em 1,25. Marcha diagonal, farejo, orelhas orientadas para aranhas próximas e cauda articulada.
- As nove faixas se fecham com Rs de 0,08. A pose intermediária do JSON eleva todas as faixas 0,06 bloco acima da fórmula. Apliquei essa elevação progressiva, máxima em t=0,45 e nula nas extremidades. Ajustei o recolhimento da cabeça e das orelhas do filhote. Todas as peças continuam desenhadas.
- Mantive os quatro segundos de defesa sem ameaça, escovação, alimentação com olho de aranha e arquivo ARD. Acrescentei reação a aranhas, acompanhamento do adulto e queda de escama. Adotei intervalo aleatório de 300 a 600 segundos de simulação para adultos. O contador de escama reinicia na recarga. Na defesa, o dano recebido é metade do excesso acima de um ponto, com mínimo zero.

### Geometria e desempenho

| Grade | Triângulos |
|---|---:|
| 1/32 | 13.240 |
| 1/16 | 1.582 |
| 1/8 | 728 |

Instâncias por peça e nível, até 128 por lote. Trocas em 11 e 21 blocos ao afastar, abaixo de 20 e 10 na volta. Descarte após 64.

Vulkan llvmpipe em CPU, cena gráfica fora da tela a 768 × 480, seed 20261212, câmera a 23 blocos do centro. Animais em marcha. Dez quadros de aquecimento e vinte medidos por rodada, com espera pela conclusão de cada quadro. Valores em FPS / ms médios.

| Tatus | Rodada 1 | Rodada 2 | Rodada 3 | Pior quadro em ms |
|---:|---:|---:|---:|---:|
| 1 | 169,98 / 5,883 | 183,16 / 5,460 | 160,42 / 6,233 | 11,837 |
| 10 | 141,56 / 7,064 | 92,53 / 10,808 | 117,13 / 8,538 | 71,093 |
| 50 | 51,51 / 19,413 | 55,27 / 18,094 | 41,15 / 24,299 | 51,074 |

Todas as medianas ficaram abaixo de 180 FPS. Falta medir o jogo completo na GTX 1650.

### Testes

- `cargo test --locked --features visual-cavalo-astra --lib -- cinta tatu armadillo --nocapture` — 12 aprovados, 0 falhas e 2 ignorados. O teste gráfico foi executado separadamente para oito capturas e três medições.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- --test-threads=3` — 1.555 aprovados, 93 ignorados e 1 falha por tempo limite de 180 s no teste de menu de nascentes em shell_ui.rs:2768. Repetido durante a suíte, excedeu novamente. Sozinho, passou em 98,51 s com o mesmo binário. A repetição em série foi interrompida após 1.138 aprovações. Nenhum teste foi afrouxado.
- Verificação de 120 fases de marcha e 101 etapas de fechamento por idade e LOD. Na bola, 2.048 raios por idade e LOD, total de 12.288. Todos encontraram uma faixa ou a barriga como última interseção. Raio máximo adulto de 0,30000004 bloco. A amostragem não comprova todos os ângulos possíveis.
- O teste de save comparou os oito registros após recarga, incluindo idade e defesa.

### Mundo de teste

Copie `jogo/qa/cinta/astra-cinta` para a pasta mundos do jogo compilado desta branch. Preserve o nome para ativar as estações. Abra Astra Cinta. Em Z=10, X=2, 5, 8, 11 e 14 mostram repouso, trote no lugar, farejo, meio enrolado e bola. Use os dois adultos livres e o filhote para observar o comportamento. Corra perto deles e pare. Após a abertura, alimente o casal com olhos de aranha. Salve, volte ao título e abra de novo.

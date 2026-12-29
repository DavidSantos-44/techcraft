## Turfa • Farejador

Branch `astra/sniffer-visual` sobre a main `c1a911cecaddf2100b9d3c090b7474e89445091d`. ID existente `MobKind::Sniffer` → farejador, código 9 no arquivo de animais. Turfa identifica o renderizador.

![Adulto, perfil, passo, farejo, escavação e filhote](docs/turfa.jpg)

### Visual e movimento

Os anexos fornecem poses, paleta, contagens e renders, sem a grade de ocupação individual. Reconstruí a superfície proceduralmente e ajustei a densidade de variação de tom ao orçamento. A aprovação visual pelo David continua pendente. O atlas procedural usa a paleta fornecida sem depender de arquivos externos.

As 26 peças compartilham malhas entre adulto e filhote. O filhote usa 0,45 de escala com fator adicional de 1,22 na cabeça, orelhas e narinas e 1,1 na mandíbula. A marcha combina as referências de apoio e balanço com fases opostas entre lados. Inclui olhar, orelhas, cauda, molduras móveis das narinas, fungadas sintetizadas e raspagem.

| Grade | Triângulos | Ao se afastar |
|---|---:|---|
| 1/32 | 46.842 | abaixo de 11 blocos |
| 1/16 | 3.340 | de 11 a menos de 21 |
| 1/8 | 1.404 | de 21 a 64 |

Na aproximação os limites são 20 e 10. Malhas pré-calculadas e instâncias em lote por peça e nível, até 128 por lote.

### Simulação

Mantive os solos e as sementes da base, inclusive a espera de 18 a 36 segundos entre tentativas. O farejador escolhe uma aproximação curta, confere novamente o terreno e solta a semente junto ao focinho com partículas. A aproximação usa quatro direções locais e pode falhar com obstáculos. O filhote segue o adulto próximo e imita o farejo. A reprodução com sementes de tocha entrega um ovo colocável em vez de criar imediatamente outro animal. A incubação usa o ciclo existente.

### Desempenho

Vulkan llvmpipe em CPU, renderização isolada fora da tela, 768 × 480, seed 20261212, câmera a 23 blocos do centro, mesma cena com marcha. Cada rodada aquece 10 quadros e mede 20 com espera por conclusão. Valores em FPS / ms médios por quadro.

| Animais | Rodada 1 | Rodada 2 | Rodada 3 | Pior quadro (ms) |
|---:|---:|---:|---:|---:|
| 1 | 126,02 / 7,935 | 149,15 / 6,705 | 107,87 / 9,271 | 20,665 |
| 10 | 72,39 / 13,814 | 56,44 / 17,717 | 48,77 / 20,504 | 58,548 |
| 50 | 18,78 / 53,235 | 14,12 / 70,804 | 12,59 / 79,448 | 268,626 |

Todas as rodadas ficaram abaixo de 180 FPS. Falta medir o jogo completo na GTX 1650.

### Verificação

- `cargo test --locked --no-default-features --features main-consolidada --lib -- --test-threads=3` — 1.554 aprovados, 0 falhas, 93 ignorados.
- `cargo test --locked --features visual-cavalo-astra --lib -- turfa farejador --nocapture` — 4 aprovados, 0 falhas, 1 gráfico ignorado, executado separadamente para seis capturas e três rodadas. Essa configuração habilita o render de testes.
- Cobertura de malhas, histerese, apoio e lado das patas em 120 fases por idade, escavação, eclosão, evento de reprodução e recuperação de sete animais, incluindo um filhote, pelo codec do mundo. O teste de recarga não cobre o menu nem o retorno no meio de uma escavação. A fase transitória não é salva.

### Mundo de teste

Copie `jogo/qa/turfa/astra-turfa` para a pasta mundos da versão consolidada desta branch. Abra Astra Turfa. Preserve o nome para ativar as demonstrações. Em Z=10, X=2, 6, 10 e 14 exibem repouso, passo no lugar, farejo e escavação. Os quatro ficam fixos. Use os dois adultos livres e o filhote para testar a simulação. Troque para a mão vazia para observar o farejo. Alimente o casal próximo com sementes de tocha, recolha o ovo e coloque no chão. Salve e reabra para conferir o rebanho.

## Maré • Lula comum e brilhante

Base de main no início da frente `12f2ee9defb3e89b49f7d6f904ba24a2b62c0551`. Branch `astra/lula-visual`. Draft para revisão do David, sem merge.

![Frente, três quartos, abertura, propulsão, nado, brilho, escuro e perfil](docs/mare.jpg)

### Integração

- `mare` identifica o renderizador. `MobKind::Squid` → Lula, `MobKind::GlowSquid` → Lula brilhante. Ativação por `visual-lula-astra`, incluída em `main-consolidada`.
- Atlas original do anexo incorporado. O shader mantém olhos e pontos ciano da brilhante independentes da luz ambiente. A penúltima captura mostra luz ambiente zero.
- Manto em 15 camadas, crista, borda, cabeça, olhos frontais, oito tentáculos em S com ventosas internas. Cada tentáculo usa cinco segmentos encadeados. O JSON descreve pivôs, poses e totais, sem a ocupação voxel a voxel. A escultura e as curvas foram reconstruídas com apoio dos renders. Os encaixes foram ajustados para manter contato. A referência indica 16.972 triângulos na pose base.
- A velocidade e a fase do movimento existente controlam inclinação, contração e abertura. A fuga força o jato inicial. Na deriva, o manto respira e as pontas oscilam defasadas. Bolhas próximas e tinta no evento de dano usam o sistema de partículas. Sem alterações de IA, colisão ou save.

### Malhas por lula

| Distância em blocos | Grade | Comum | Brilhante |
|---|---|---:|---:|
| <16 | 1/32 | 16162 | 16162 |
| 16 a 32 | 1/16 | 2482 | 2482 |
| >32 | 1/8 | 714 | 714 |

Sete malhas por nível, pré-calculadas na inicialização. A contagem inclui as oito instâncias de cada segmento e exclui partículas. A variante troca o material. Longe, os segmentos são prismas voxelizados simples sem ventosas, com espessura compensada após o agrupamento. A fila pré-alocada aceita 64 lulas por nível. O excedente usa a renderização anterior.

### Desempenho

Vulkan offscreen em CPU llvmpipe, Mesa 25.0.7, perfil test, 768 × 480, seed 20261212, câmera a 14 blocos do centro, terreno e poses animadas. Dez quadros de aquecimento e vinte medidos, esperando a conclusão da GPU por quadro.

| Lulas | Brilhantes | FPS | Média em ms | Pior em ms |
|---:|---:|---:|---:|---:|
| 1 | 1 | 554.44 | 1.804 | 2.026 |
| 10 | 5 | 101.30 | 9.871 | 11.544 |
| 50 | 25 | 25.35 | 39.444 | 56.054 |

O ensaio exclui simulação, água, partículas, interface e apresentação da janela. Não havia GTX 1650 disponível. A meta de 180 FPS no jogo permanece sem validação.

### Verificação

- `cargo test --locked --features visual-lula-astra --lib -- mare:: squid --nocapture` — 5 passaram, 0 falharam, 1 ignorados.
- `cargo test --locked --no-default-features --features main-consolidada --lib -- mare:: squid --nocapture` — 5 passaram, 0 falharam, 0 ignorados.
- `cargo test --locked --features visual-lula-astra --lib -- mare_offscreen --ignored --nocapture` — benchmark manual executado separadamente com sucesso.

Os filtros repetem casos nas duas configurações. Cobrem 100 poses e continuidade das juntas, limiares e redução dos LODs, tinta, persistência e reabertura do aquário. O teste do aplicativo sem dispositivo usa o caminho anterior. O benchmark e as capturas exercitam o novo pipeline. A suíte completa não foi executada.

### Revisão no jogo

1. No aquário, observar as duas variantes de frente e de lado. Conferir se as pupilas continuam visíveis e se as pontas se enrolam durante a deriva.
2. Acompanhar a aceleração, atingir uma lula e observar o fechamento dos tentáculos, a nuvem de tinta e a fuga.
3. Reduzir a iluminação e comparar olhos e pintas. Afastar a câmera cruzando 16 e 32 blocos e retornar.

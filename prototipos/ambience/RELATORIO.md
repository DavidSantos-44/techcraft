# TechCraft · campo ambiental compartilhado

## Entrega e decisão

A crate produz vento, temperatura, umidade, nebulosidade, chuva/neve, tempestade, neblina, insolação e exposição sem render nem áudio. Mantém um filtro explícito de câmera/ouvinte e 16 células superficiais por chunk. O consumidor lê os mesmos dados; não inventa chuva para o áudio ou vento para partículas de forma isolada. Frentes são uma função de seed, posição e relógio; somente filtros e superfícies têm histórico carregável.

O protótipo passou **8 testes em release**, incluindo continuação binária exata, e Clippy com avisos tratados como erros. Em uma VM Linux x86-64 AMD EPYC 9V74, o P99 normalizado foi **132 ns por consulta preparada**, **3,46 µs por passo de 16 células** com preparação e **24,8 µs para um lote de 8 chunks/16 sondas**. Nenhum teste mediu wgpu, o Ryzen 5 5600H, a GTX 1650 ou 180 FPS de apresentação.

## Modelo

- **Frentes independentes de chunks.** Macro-regiões de 2.048×2.048 blocos; épocas de 1.200 s. Cada região/época sorteia, por hash local, zero ou uma frente, deslocamento inicial, direção, velocidade e intensidade. Uma frente vive 1.270–1.760 s com início até 230 s depois da borda da época; basta consultar época atual e anterior. Nasce em 180 s e dissipa nos últimos 230 s, via smoothstep. A deformação é uma elipse gaussiana no plano de vento (σ maior 205–325 blocos, menor 110–190), truncada entre 2,25 e 2,85σ com atenuação suave; o núcleo de tempestade é mais estreito. Velocidade de 0,50–0,90 bloco/s. Com desvio de nascimento, deslocamento e raio máximos, a contribuição não alcança além dos vizinhos 3×3. Consulta usa até 18 candidatos e soma em ordem canônica. A cache retém apenas um instante e a região de preparação; fora dela, refaz a mesma consulta canônica. Nenhuma ordem de acesso altera o campo.
- **Temperatura e umidade.** Normal do bioma + oscilação anual (48 dias, mesmas unidades da ecologia) + ciclo solar/diurno (dia de 1.200 s) − gradiente comprimido de 0,083 °C/bloco em torno da cota 64 + resfriamento de frente + água, dossel e inversão em vale. Solar é atenuado por nuvens, não eliminado ao meio-dia. As entradas de abrigo não mudam chuva atmosférica; multiplicam apenas a chegada local de chuva/neve, vento e insolação.
- **Relevo e fase.** Projeta o vento no gradiente de altitude, privilegiando barlavento. Sombra de chuva usa componente descendente e altura da crista a montante, interpolada a partir de quatro direções cardinais do terreno. Chuva e neve dividem a mesma precipitação com transição suave entre −1,25 e +1,25 °C. A chuva é o complemento da neve, sem dupla contagem. Intensidades são adimensionais 0–1, não mm/h.
- **Suavização sem estado oculto.** Filtro exponencial por variável no consumidor (`1−exp(−Δt/τ)`): vento 3 s; precipitação 7 s; fase de neve 10 s; nuvens 18 s; temperatura 22 s; umidade 32 s; abrigo da chuva 0,25 s. Ele aceita o relógio do jogo monotônico e retém o estado no save. Consultas puras, importantes para ecologia e regiões não visitadas, não passam por filtro.
- **Superfície.** Grid 4×4 por chunk 16×16: uma leitura de relevo/exposição no centro de cada tile 4×4. Umidade se aproxima de um equilíbrio entre chuva e evaporação por calor, vento, umidade e insolação; neve acumula, derrete com calor/sol/chuva e parte da água alimenta umidade. São frações de visual/solo, não fluxo hídrico nem altura real da neve. Chunks descarregados não são atualizados: retomam o último valor persistido, sem simular dívida acumulada. Frentes e condições atuais continuam pelo relógio, mesmo com zero chunks ativos. Cada passo superficial recebe duração ativa explícita e recusa reprocessar um intervalo.
- **Persistência.** Arquivo LE `TCAM v1`, seed, relógio, filtro, chaves ordenadas, último passo e 32 floats por chunk. Checksum FNV-1a para corrupção acidental (não autenticação) e limites de registros/tamanho. Não salva cache nem frentes. A versão do algoritmo é parte do contrato: mudar parâmetros requer migração ou estratégia explícita de compatibilidade. Durabilidade por gravação atômica fica no jogo.

## Provas em fixtures

| Caso | Observado |
|---|---|
| Frente em movimento e dissipação | Deslocou **104,5461 blocos em 120 s**; chuva no ponto fixo **0,76728 → 0,03632** em 600 s; maior salto amostrado em 1 s **0,001854**. |
| Orográfico | Precipitação **1,00000** a barlavento vs. **0,28623** a sotavento, mesma frente. Barlavento saturou no limite 1 desta escala. |
| Pico/vale/limite de fase | Vale **15,477 °C**, chuva **0,76728** e zero neve; pico **−4,941 °C**, neve **0,76728** e zero chuva. Cota de 0 °C com proporção de neve **0,50000** no mesmo instante. |
| Estações | Mesmo ponto boreal e mesma hora: **25,0381 °C** no verão e **−2,9483 °C** no inverno. |
| Solo após chuva | Molhado **0,675063**, tile coberto **0,000000**; o exposto caiu para **0,000715** após 240 s de sol sem chuva na fixture desértica. |
| Neve superficial | Acumulou **0,596293**; após pausa sem atualizações até o verão, desceu a **0,022363** em 120 s ativos. |
| Determinismo | 77 consultas comparadas em ordem invertida, com cache em regiões diferentes, negativas, fronteiras, primeiras épocas e coordenadas extremas i32. |
| Save/load e tempo descarregado | Save de 1 chunk + ouvinte, **247 B**. 40 dias de simulação no relógio sem atualizar qualquer tile, seguidos de **40 snapshots de replay idênticos byte a byte**. Rejeição de corrupção testada. |

Temperatura, sazonalidade e secagem são coeficientes artísticos do laboratório. Não houve validação meteorológica, áudio ou inspeção visual no jogo.

## Custo e memória

Rust 1.85.1, Linux x86-64, AMD EPYC 9V74 em VM, build release, `Instant` por lote e `black_box`. Após aquecimento, 100 lotes de 512 operações de consulta ou filtro, 256 passos de superfície ou 64 frames compostos. P50/P95/P99 calculados entre médias de lote (latência unitária **não** cronometrada individualmente); os tempos incluem somente o laboratório. O passo de superfície inclui preparação do campo, acesso ao mapa e 16 células, com entradas de terreno prontas. As chamadas foram sequenciais, sem GPU.

| Operação | P50 µs/op | P95 µs/op | P99 µs/op |
|---|---:|---:|---:|
| Preparar macro/instante | 0,408 | 0,444 | 0,466 |
| Consulta pura | 0,489 | 0,524 | 0,528 |
| Consulta preparada | 0,102 | 0,127 | 0,132 |
| Filtro do ouvinte | 0,074 | 0,098 | 0,158 |
| Passo de 16 células | 2,762 | 3,237 | 3,464 |
| 8 chunks + 16 sondas + 1 filtro | 20,355 | 24,420 | 24,792 |

`Prepared`: **1.328 B** em memória; filtro: **80 B**; estado superficial: **136 B/chunk**, sem overhead da árvore. Save de 8 chunks+filtro: **1.187 B**. Um anel hipotético de 17×17 chunks guardaria ~38,4 KiB de payload de superfícies. Não medimos RSS.

**Estimativa inicial de integração do campo: 0,15 ms CPU por frame, abaixo de 0,20 ms**, reservando 0,035 ms para o lote do campo, 0,045 ms para consultas ao cache/buffers de terreno já amostrados, 0,025 ms para publicação e 0,045 ms de margem. Somente o lote do campo foi medido na VM; adaptadores, publicação e margem são hipóteses. Não inclui custo dos consumidores (partículas, névoa volumétrica, som, superfícies renderizadas), nenhuma GPU é usada por esta crate. O teto da cena completa continua **5,556 ms/frame** no hardware-alvo, sem baixar qualidade: medir percentis, máximos e frames acima desse limite com integração ativa, tempestade, biomas, movimento de câmera e carga de streaming. Não usar esta estimativa como sinal verde para merge/ativação.

## Contrato para o Muse

1. **Entrada por amostra:** `(x,z)` em blocos inteiros e tempo do mundo em ms, não o tempo de parede; altitude no ponto, bioma, água, dossel e fator de vale; gradiente suavizado com amostras de relevo ~64–128 blocos, altura de cristas a montante em direções −X/+X/−Z/+Z; abertura para céu, chuva e vento 0–1. O mundo calcula exposição por teto/rocha/folhas, inclusive ao editar. Não tirar raycasts novos por ponto/frame. Por tile, entregar 16 sondas prontas de altitude e exposição; o protótipo não identifica caverna/cobertura nem fornece topografia. O vento resultante é atmosférico; consumidores usam abertura uma vez, não duplicam.
2. **Relógio e partilha:** agrupar consultas de uma macro no mesmo instante por `Prepared`. Publicar snapshot no worker a ~10 Hz (ou por evento de abrigo), fazer interpolação no render, não reconstruir clima a 180 Hz. `sample_listener` mantém filtro do ouvinte; áudio recebe parâmetros copiados, sem travar a thread de áudio. Encadear vento/umidade/neblina/luz/precipitação ao mesmo ID de revisão.
3. **Superfície:** distribuir ~0,5–1 Hz por chunk próximo, com cota inicial de 8 chunks por ponto de publicação. O passo recebe duração do intervalo que esteve ativo (máx. 60 s; não acúmulo do tempo descarregado). Arquivar via `take_surface`/`restore_surface` com o save do chunk, ou por tabela local limitada. Publicar o grid para render/shader apenas quando necessário; nenhum decaimento em chunks sem jogador. Essa cota é guia de bancada, não limitar qualidade do preset para ocultar picos.
4. **Ecologia:** o núcleo existente consome `World::step(Environment{growth:[f32;4], water:[f32;4]})` uma vez por dia ecológico (1.200 s do relógio do mundo), e já aplica suas estações. Agregar amostras espaciais/temporais por região em anomalias diárias de crescimento e água, sem duplicar a estação, sem usar o snapshot instantâneo/filtrado da câmera e sem depender de chunk carregado. O jogo define a transformação a partir de biomassa/água efetiva; esta crate não recalibra populações.

**Limites conhecidos:** temperatura do ar não inclui umidade em bulbo úmido; a orografia é um proxy local, sem advecção/evaporação de bacias. O campo não instancia relâmpagos, áudio, shaders, rios ou neblina por volume. As células não guardam níveis verticais múltiplos nem simulam chuva acumulada quando descarregadas. O fluxo de superfície e filtro assume entrada constante dentro de cada intervalo; passos diferentes com histórico diferente não têm obrigação de reproduzir o mesmo estado. A reprodutibilidade binária foi verificada na mesma build/arquitetura; diferenças de libm entre alvos não foram verificadas.

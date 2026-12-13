# Revisão GPT de ambience — resumo do Muse (2026-12-13)

Fonte: arquivo TechCraft_Ambience.md enviado pelo David (Tarefa 4 do
pacote-gpt-2.md; o link compartilhado não carregava). Resumo em
palavras próprias, para a frente de ambience/imersão.

## Princípio central
Simular pouco, representar bem, compartilhar o mesmo campo ambiental:
vento, temperatura, umidade, precipitação e exposição alimentam luz,
partículas, superfícies, som e ecologia ao mesmo tempo. Imersão vem da
coerência, não de força bruta. Orçamento: ~0,65 ms GPU e ~0,20 ms CPU
por frame, VRAM incremental até ~32 MiB.

## Clima
- Frentes móveis determinísticas (elipses gaussianas com núcleo de
  tempestade, nascimento e dissipação suaves), geradas por seed +
  macrorregião + época do relógio do mundo: clima existe sem o jogador
  e sobrevive a save/load, sem simular chunk descarregado.
- Temperatura por base + estação + hora do dia − altitude (gradiente
  comprimido para o relevo caber) + frente + microclima; chuva/neve
  misturadas perto de 0 °C. Umidade e precipitação orográfica: encosta
  a barlavento chove mais, sotavento vira sombra de chuva.
- Toda variável suavizada com constante de tempo própria (rajada
  rápida, nuvem lenta), nada vira a chave de repente.

## Precipitação e superfícies
- Chuva/neve instanciadas na GPU com posição analítica, ancoradas no
  mundo (não seguem a câmera), orçamento por anel de distância,
  além de ~64 m vira atmosfera. Overdraw é o risco, não contagem.
- Oclusão por heightmap meteorológico por coluna + ocupação local:
  vidro bloqueia, folha bloqueia em parte, beiral e caverna tratados;
  nunca colisão por gota. Respingos amostrados da superfície exposta.
- Chão molhado e neve em células 4×4 por chunk com equação de
  umidade/acúmulo e secagem/derretimento por sol, vento e temperatura;
  molha só onde exposto, seca depois da chuva, neve primeiro como
  máscara visual nas faces superiores.

## Luz e céu
- Céu procedural por elevação solar, horizonte quente e sombra fria no
  amanhecer/entardecer, nuvem reduzindo luz direta e contraste.
- Neblina de vale com densidade por altura e fórmula analítica ao
  longo do raio: vale enche, pico fica limpo, perto mantém contraste.
- Noite legível: lua com fases, estrelas determinísticas sem cintilar,
  Via Láctea discreta; nuvens em camada 2D com ruído pré-calculado e
  vento em altitude. Nada de volumétrico raymarched.

## Vegetação e partículas
- Vento no vertex shader com raiz fixa, fase espacial para não
  sincronizar a floresta, amplitudes por tipo, mesmo campo do clima.
- Pool fixo ~640 partículas ambientes com teto por tipo (folhas,
  vaga-lumes como sprite emissivo sem luz própria, spray de cachoeira,
  pólen, poeira, respingos), LOD por distância com fade estável.

## Som
- Buses por camada com teto de vozes (~24 ambientes), callback de
  áudio que nunca bloqueia nem consulta o mundo, snapshots e fila.
- Abrigo contínuo, não booleano dentro/fora: sondas acústicas medem
  exposição e a mistura muda entre aberto, árvore, beiral, casa e
  caverna, com chuva no teto substituindo chuva direta e exterior
  abafado por filtro.
- Rio e cachoeira como emissores derivados da hidrologia (vazão,
  desnível), os poucos mais relevantes com crossfade; vazão responde à
  chuva da bacia com atraso. Fauna por taxa probabilística por bioma,
  horário, temperatura, chuva e estação. Trovão com atraso pela
  distância e clarão global, com opção de reduzir flashes.
- Loops sem repetição óbvia: início aleatório, crossfade, variação de
  ganho/pitch, eventos raros. Sons do jogador lidos em runtime com
  fallback procedural, nada embutido.

## Coerência e ordem
- Frente chegando é uma sequência: nuvem e vento, aves somem, luz cai,
  primeiras gotas, pico, afastamento, chão molhado, rio mais forte,
  goteira, fauna volta — cada resposta com seu atraso. IA consome o
  mesmo campo (sombra no calor, abrigo na tempestade).
- Identidade por lugar reconhecível de olhos fechados: pântano, montanha,
  floresta, caverna.
- Ordem por retorno/custo: áudio contextual, luz de amanhecer/
  entardecer, chuva com abrigo, neblina de vale, clima regional,
  vento, superfícies, céu noturno, partículas, neve física por último.
- Aceitação com cenas fixas e percentis, qualidade adaptativa com
  histerese medindo GPU de verdade.

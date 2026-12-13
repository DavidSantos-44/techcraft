# Regressão de hidrografia v14 (#7)

Proposta de teste, sem mudar o jogo. A coluna seed 0, X=-436, Z=-272 é parte do canal. O teste lê os voxels produzidos por `generate_chunk`. Ele exige água acima do leito sem lacuna e sem passar do topo do curso, para não aceitar uma "correção" que simplesmente seque a coluna.

## Reproduzir no código que estiver em revisão

Em um checkout de teste, a partir da raiz:

```sh
cp prototipos/correcoes-v14/rio/rio_v14_regressao.rs jogo/tests/
(cd jogo && cargo +stable test --locked --test rio_v14_regressao -- --nocapture)
```

Rodei localmente em Linux, Rust 1.100.1, sem render: na v12 (código de 4d51b90), a regressão **falhou como esperado** com água em Y=[143, 144, 145, 146, 147]; leito Y=142, referência Y=143. Em cópia local com apenas `(info.level + 4.0).floor()` substituído por `info.level.floor()`, a regressão **passou** com água em Y=[143]. Essa alteração local foi um controle, não a solução proposta para o fluxo: ela também pode apagar a face da queda e não elimina 35 outras subidas da sonda.

## Sonda ampla, sem compilar o jogo

```sh
d=$(mktemp -d)
cp jogo/src/{biome,geography}.rs "$d/"
cp prototipos/correcoes-v14/rio/sonda.rs "$d/"
rustc --edition=2021 -O "$d/sonda.rs" -o "$d/sonda"
"$d/sonda"
```

A sonda mede a fórmula do topo da v12 (explicitamente duplicada nela para separar os efeitos), não os voxels reais de cada região. Rodada com 16 seeds e 382 trajetos com foz no mar: 0 subidas no traçado bruto, 255 em 53.585 pares amostrados após projeção/seleção, das quais 220 aparecem com a regra +4 e 35 já estavam presentes no topo base. 23.407 amostras fora do canal ou em lago excluídas. Exemplo residual seed 4, rio (0,3,0), X/Z (340,813): topo anterior 164, selecionado 166; amostra esperada no traçado de referência 164,922, nível devolvido pela consulta 166,299. Isso isola diferença entre traçado e consulta; ainda não classifica todas as confluências ou bifurcações.

Critérios restantes: conexões laterais nas bordas dos chunks, quedas que saem de uma fonte a montante sem erguer a coluna a jusante, direção e animação visíveis, nenhum curso secado por engano, e iluminação do lago separada. Esses critérios não são certificados por este PR. Só adiciona ferramentas de teste isoladas: nenhuma execução extra por frame nem reserva de memória na build do jogo. Custo da futura integração e GTX 1650 não medidos.

## Alternativa em laboratório: rasterizar um eixo dirigido

`eixo.rs` liga colunas cardinalmente na ordem do rio, em vez de deixar cada coluna decidir por proximidade. `queda` descreve um intervalo vertical distinto da superfície parada: o topo do intervalo toca a água de origem, a base toca a água de destino. Para rodar:

```sh
d=$(mktemp -d)
cp jogo/src/{biome,geography}.rs "$d/"
cp prototipos/correcoes-v14/rio/{eixo,mede_eixo}.rs "$d/"
rustc --edition=2021 -O --test "$d/eixo.rs" -o "$d/testes"
"$d/testes"
rustc --edition=2021 -O "$d/mede_eixo.rs" -o "$d/mede_eixo"
"$d/mede_eixo"
```

4/4 testes unitários passaram. Com os mesmos 382 traçados em 16 seeds: **93.754 elos**, o nível não sobe por construção e o teste contou zero lacunas horizontais no eixo isolado. **15.499 elos com faixa vertical**: são degraus, não 15.499 cachoeiras no mapa. Foram detectadas **166 sobreposições com níveis distintos** entre cursos na malha, contadas contra o primeiro ocupante por coluna; o protótipo não as resolve. A redução de subidas não é comparação pareada com a sonda da v12 (as discretizações diferem), nem prova que o mundo corrigido ficou contínuo.

VM: P50 0,0118 ms e P99 0,1491 ms por eixo, 382 construções, excluindo traçado, resolução de confluências, alargamento, voxels e render. Coluna ocupa 12 B; maior eixo da amostra, 2.158 colunas, equivale a 25.896 B de dados úteis, fora capacidade extra e índice de trabalho. Pré-calcular e guardar fora do frame; sem custo medido na GTX 1650. Limites antes de integrar: combinar eixos com o grafo de confluência, tratar sobreposições, preservar leito real e margem, conferir alinhamento nas bordas e converter só quedas relevantes em faces animadas. O protótipo é uma alternativa para validação mútua, não mudança aprovada.


## Reprodutibilidade entre ambientes (revisão do Muse)

Os totais acima são da VM do dot, **não valores universais**. A revisão do Muse reportou uma divergência de amostra; as duas medições concordaram nas 35 subidas residuais, nas 166 sobreposições e no caso com voxels reais.

| Indicador | Dot, executado novamente do PR | Muse, reprodução independente |
|---|---:|---:|
| Cursos marinhos | 382 | 383 |
| Subidas / pares analisados | 255 / 53.585 | 257 / 53.786 |
| Introduzidas pelo +4 | 220 | 222 |
| Amostras excluídas | 23.407 | 25.266 |
| Elos / elos com faixa vertical | 93.754 / 15.499 | 96.529 / 15.578 |
| Maior eixo (colunas) | 2.158 | 2.776 |

Dot: jogo no commit `4d51b9001a23ae7c86504263d434fc4822dc7f8c`, arquivos do PR no SHA `4b85e1b6195905747d5627bdbb7f6b84ed40ef64`, Linux x86_64-unknown-linux-gnu, glibc 2.41, Rust 1.100.1 (20ddd0171), LLVM 23.1.5. Os totais repetiram em `-O`, `-C opt-level=0` e `-O -C target-cpu=native`. SHA-256: `geography.rs` = `dade913fda69eb2b674cffc03a18f40492b5ab6125a0b9327d2cb5ce867f6c39`; `biome.rs` = `154fc15d0bf532189b2b178d662fe8133f919bbe4cfc5aab9f36cb5ad9bfff18`. O motivo da divergência não foi comprovado; não usar contagens agregadas como um gate fixo até comparar manifestos.

Com o comando anterior de compilação, rode `"$d/mede_eixo" --cursos > cursos.csv`. Ele lista seed, ID, número de pontos, assinatura dos bits e colunas por curso, sem incluir o relógio. No dot foram 382 linhas de dados mais cabeçalho, duas execuções idênticas, SHA-256 `7c49d4f510e51d4dcf96b13ea5af77056fb6748f30e59068df71a6340a783c92`.

## Controle de sobreposição: mínimo por coluna não basta

`sobreposicao.rs` simula **apenas** escolher a menor altitude na coluna compartilhada, sem truncar o afluente nem redirecionar elos. É um controle negativo, não implementação da regra completa em discussão. Rode junto com `eixo.rs`, `geography.rs` e `biome.rs` do roteiro anterior:

```sh
cp prototipos/correcoes-v14/rio/sobreposicao.rs "$d/"
rustc --edition=2021 -O "$d/sobreposicao.rs" -o "$d/sobreposicao"
"$d/sobreposicao"
```

VM do dot, 16 seeds, 382 cursos: 166 colunas compartilhadas com alturas diferentes. Aplicar só o mínimo introduziu **65 subidas em 93.754 elos**, chegando a 28 blocos. Primeiro caso: seed 0, curso (2,0,0), elo X/Z (575,189) → (575,190), Y original 143→143, com mínimo 142→143. O controle não invalida uma confluência explicitamente conectada e truncada. Critério proposto para integrá-la: trocar o sucessor pelo elo real no receptor, terminar o afluente ali e repetir a checagem de subida; cruzamento sem elo no grafo precisa de decisão separada. Nenhum custo por frame: só teste isolado.

# TechCraft — relatório final da consolidação (25/12/2026)

**Resultado:** main consolidada e confirmada no GitHub em 25/12/2026.
O código consolidado foi validado no commit
[`1c316f5a33b9c109877f6aa7f7a80692172d9411`](https://github.com/DavidSantos-44/techcraft/commit/1c316f5a33b9c109877f6aa7f7a80692172d9411),
árvore `099836ac6cf13a71561cc511b8394ffd5b37c06b`. O avanço foi
fast-forward, 88 commits à frente e zero atrás, sem reescrever a main.
Este relatório é uma atualização documental posterior dessa árvore de código.

O documento distingue código integrado, disponibilização em mundo comum,
aceite visual e medição técnica. Não é uma declaração de jogo completo.

## Validação final

- [Execução de validação 51820130110](https://github.com/DavidSantos-44/techcraft/actions/runs/51820130110):
  os três jobs concluíram com sucesso (Linux, Windows, build/boot Windows).
- Linux: 3.414 resultados de testes passando, 0 falhas, 95 ignorados nas
  diversas configurações, inclusive GPU/software Umbra. Windows: 3.412
  resultados passando, 0 falhas, 95 ignorados. São somas de execuções
  sobre perfis que se sobrepõem, não milhares de funcionalidades distintas.
- Build real do executável Windows e primeiro frame apresentado sem recursos
  Java locais, sem tela branca. Preservação do leitor histórico/fixtures
  e suites no perfil sem flags desktop.
- A percepção visual e FPS na GTX 1650 de David continuam dependentes da
  tela/medição no Acer. A validação técnica não foi tratada como novo aceite.
- Main não contém as features de geração Java procedural G47/G48/G49
  (`qa-end-java-runtime`, `qa-end-small-islands`, `qa-end-long-view`,
  `qa-end-chorus-runtime` estão ausentes). Nenhuma prévia reprovada foi
  promovida, nenhum save pessoal manipulado, nenhuma tag/release publicada.

## Base e fronteiras
- Main de partida: `6f4263fa` (15/12). A Geral 46 `0c5bed36` é descendente
  direto (83 commits à frente, zero atrás). Não há perda de commits exclusivos
  da main nessa transição.
- Geral 46: quatro testes aprovados por David; todos os testes anteriormente
  aprovados permanecem regressões internas, não serão reenviados.
- PR #163 lobo (Astra) e PR #164 Enderman (Astra): aprovação visual expressa de
  David em 25/12 às 13:21 BRT. Base antiga G25; portou-se o trabalho para a
  base G46, não se substituiu a renderização e o save posteriores.
- Geral 48 do End: enviada após reprovação da G47, novamente reprovada
  por David às 13:41. R2 também reprovada às 14:21 BRT; não faz parte desta base.
  G49 (coro natural e raio ampliado, solicitado às 14:22) está isolada, em validação.

## Perfil de uso
`cargo build --locked --release --no-default-features --features main-consolidada`

Esta opção usa as flags da Geral 46 normal e as duas visuais; as flags
isoladas exigem a raiz assinada e **não** passam a funcionar em qualquer
mundo só por estarem compiladas. Fonte aprovada na main e ativação normal
são afirmações diferentes. O perfil sem flags permanece disponível para
biblioteca/testes de núcleo.

## Aceites de David já documentados

| Área | Aceites de tela / fonte | Estado no perfil |
|---|---|---|
| Terreno e água | gelo/água, correnteza, rio/cachoeira, água corrigida, visão submersa escura, bordas de terreno/folhas | Base ordinária; regressões internas |
| Vilas | casas por profissão, encaixe de vila | Base ordinária; detalhes de comerciantes ainda exigem cobertura |
| Interface/arte | texturas de mundo, atlas B local, inventário pessoal, equipar armadura, hotbar/scroll, abas criativas, retrato, livro/desbloqueio de receitas | Base ordinária onde já ativa; atlas local; sem redistribuição |
| Pesca | funcionamento, controles e aproximação/anim do arremesso | Mecânica base; extensões de loot/encantamentos não são todas normais |
| Fazendas | curral, procriação, comida seguindo, aproximação/corações, vaca/leite, galinha/ovos, tesoura, bolo, farinha de osso | Base ordinária |
| Combate | espada, esqueleto, creeper, golem | Base ordinária; criação/repair avançados têm port isolado |
| Save | itens no chão; correções de persistência e retorno | Base ordinária; novos tipos têm escopos separados |
| Progressão | pérola, élitros, phantom, dragão no End corrigido, moldura de portal com e sem olho, fortaleza, shulker | Base ordinária + funcionalidades com QA isolado; End procedural não aprovado |
| Estações | forno, defumador, observador, toca-discos (CurseForge), rebolo, cortador de pedra, estante entalhada, compoteira manual/automática | Fonte incluída; parte dos fluxos novos usa perfis assinados separados |
| Estruturas | aldeia zumbi, câmara da pátina, cidade do silêncio, fortaleza | Fonte integrada; Câmaras e Cidade Ancestral promovidas anteriormente; não confundir todas as variantes de estruturas com aprovação |
| Comércio | menu do comerciante | Base/port de comerciante; ciclo completo e variações pendentes |
| G46 | morcego, endermite, trela de lhama, bússola de recuperação | Aprovados em salas focadas; fonte incorporada, ativação comum ainda em port separado |
| PR #163 | lobo visual | Novo desenho para a variante Pale; outras oito peles locais/anteriores preservadas. Se o atlas não tiver margem, mantém arte anterior sem reduzir outros recursos |
| PR #164 | Enderman visual Umbra | Visual pré-calculado, instâncias em lote e LODs aprovados; compactação exata sem alterar triângulos; a demonstração de segurar pedra fica de teste, sem inventar estado de IA |

## Não confundir com aprovação
- Relight e medidor de desempenho foram executados. A meta de 180 FPS na
  GTX 1650 não foi demonstrada pelo CI ou por software Vulkan.
- Caverna profunda em ardósia, alguns refinamentos de copa, dinâmica de
  encantamentos e variantes de biomas/mobs ainda precisam de validação.
- Perfis de QA aprovados precisam de integração e persistência no mundo normal
  (compoteira/funis, bússola/fragmento, estante, cortador, novos mobs/trela e
  outros fluxos privados). Não remover verificações para forçar ativação.
- O End procedural G47 foi reprovado (geração pobre); a G48 corrige as ilhas
  pequenas naturais e foi enviada separadamente. Coro e parte visual de
  cidades continuam em desenvolvimento.
- Multiplayer está fora do escopo por decisão de David.

A ref main e o hash acima foram confirmados remotamente; as pendências abaixo não foram declaradas prontas por estarem presentes num ramo de QA.

A correção da bancada de modelos passou a validar a camada realmente
registrada e o pixel procedural visível, além de proporções das duas
orelhas de camelo/raposa; o mapeamento de áudio cobre os 12 novos mobs
e os eventos condicionais de comerciantes. O arquivo OGG de teste de
decodificação consiste apenas em dois sinais fixos de calibração
originais, 61,25 s, 8 kHz estéreo, não é música de jogo nem integra
pacotes.

## Fila restante por sistema (jogo-base offline)

| Frente | Ainda falta / limite atual |
|---|---|
| End | G47/G48 rejeitadas na tela: distribuição, percepção de vazios, cidades/navios e geração integrada. G48 R2 reprovada; G49 isolada inclui geração de coro natural, geometria, textura madura e raio aumentado de 6 para 12 no preset Bonito. Prova local de campo e save passou; gate cruzado/pacote e aprovação visual pendentes. Crescimento/suporte ainda não completos. Preservar dragão, élitros, shulker e moldura já aprovados. |
| Overworld | Auditoria de cavernas profundas em ardósia, aquíferos, copas de acácia e suporte de árvores na neve em múltiplas seeds; distribuição/variantes de biomas, geografia e estrutura não equivalem a uma reprodução integral do Java. |
| Nether | Geração/loot/registros de fortalezas, bastião, biomas e fauna infernal; completar e validar variantes naturais, portais e progressão cruzada sem recompensas duplicadas. |
| Estruturas / vilas | Mansão/saqueadores/invasão, monumento/guardião e condutor, masmorras/geradores, aldeia zumbi e comerciante: completar comportamento, geração normal quando ainda em QA, loot/profissões, trajetos e estrutura específica. |
| Fauna | Promover morcego, endermite, trela de lhama e novos fluxos aprovados à geração/estado nativo comum com identidade e save corretos. Cobrir papagaio, jaguatirica, burro/mula, cavalos esqueleto/zumbi e outras variantes que ainda não foram portadas; evitar duplicar gato/cavalo já existentes. |
| Arte | Modelos e animações dos demais mobs, variantes de lobo sobre o modelo aprovado sem perder peles, retratos/itens raros, partículas, iluminação e ambience. Texturas locais já aprovadas não serão substituídas por aproximações genéricas. Sem assets de terceiros incluídos. |
| Armazenamento e estações | Port normal dos fluxos privados aprovados (compoteira/funis, estante, cortador, rebolo, bússola, golem, menu comerciante); compoteira manual já em branch independente com nove estados, colisão, comparador e dois reopens nativos em teste local. Ainda precisa da automação normal completa e validação; compatibilidade de inventários e save, ação completa por redstone e continuidade em chunks não carregados. |
| Navegação | Bússola de recuperação aprovada na sala assinada: registrar receita, alvo de morte e fragmentos de eco no mundo normal. Mapa/cartografia real e persistência do map ID/raster, sem mapa de fortaleza inventado. |
| Combate e progressão | Camadas de efeitos/encantamentos, encantamentos de tridente e de pesca, componentes e desgaste, fluxo de XP, livro de receitas, avanços, bosses, relight, redes de redstone e interações com recipientes: completar cobertura, sem tratar testes técnicos como aprovação visual. |
| Performance | Validar 180 FPS e frame times no Acer em cenas comparáveis, mesma resolução, seed, rota, raio 6 e Bonito. Otimizar streaming, meshing, relight, culling, desenho de entidades e alocação sem redução de qualidade. O comparador executado pelo David não forneceu números confirmados. |
| Modularidade e expansão | Estabilizar primeiro o jogo-base; sistemas tech e modlist de expansão ficam numa etapa posterior. Nenhum multiplayer, rede de jogo ou servidor será desenvolvido. |

“Falta” aqui inclui tanto recursos ausentes quanto recursos existentes
que ainda não têm integração normal, equivalência funcional completa
ou aprovação visual. A lista evita declarar como pronto aquilo que
funcionou apenas numa bancada. Não é uma porcentagem medida.

A fixture de fortaleza legada ausente foi recuperada sem inventar um
save moderno: executou-se um preparador mínimo na revisão histórica
`c7060e03e8890ba90afc14c85c8cdd3e08bd93db`, usando o escritor original,
seed 7, nove chunks, um olho e um bloco de ferro colocado. Prova
[51818071550](https://github.com/DavidSantos-44/techcraft/actions/runs/51818071550);
SHA-256 2d9576a2b738ce60bcde66302c00fb004053fb79f762eeb77bf62f6b21a90cbd.
É uma fixture descartável, não um mundo pessoal.

Na validação de integração completa, também foram reconciliados os
contratos anteriores de registro/modelo, nomes locais, novas formas
marinhas, espécies infernais, receitas adicionais e proteção de
armadura. Dois erros materiais foram corrigidos no código: blocos
parciais registrados posteriormente (escadas/lajes, ovos/plantas)
indevidamente tratados como cubos cheios, e resíduo transitório de
luz emissiva durante inserções em ordem inversa. A correção de luz
reavalia apenas fronteiras de luz de bloco inconsistentes, sem
substituir o solver de céu; marca snapshots alterados para remesh.
O replay conserva a igualdade de luz final e de cada snapshot,
meshes e hashes nas duas seeds e três ordens. Nenhuma alegação de
FPS no Acer decorre desse teste.


## Próximas prioridades

1. Fechar a aparência do End conforme as referências de David (campo de
   coro, ilhas maiores e menores em conjunto, horizonte ampliado, torres,
   pontes e navios). O pacote será entregue apenas após validação e manterá
   o End reprovado isolado da main.
2. Promover as funcionalidades aprovadas que ainda exigem salas assinadas
   para mundos normais, preservando os formatos de save e a compatibilidade.
3. Preencher lacunas de fauna, estruturas, cartografia, encantamentos e
   progressão; não duplicar sistemas nativos que já existem.
4. Medir e otimizar no hardware-alvo com a mesma configuração visual,
   incluindo o impacto específico da distância pedida no End.

O desenvolvimento continua em branches separadas sem esperar por novos
testes do David. A main validada serve como referência estável; a próxima
consolidação exigirá validação e os aceites cabíveis.

## End procedural aprovado em 25/12 (Geral 50)
David confirmou a aprovação visual da Geral 50 em 25/12, 15h59 BRT.
O perfil normal novo usa a mesma geração do End, ilhas pequenas,
coro, cidades/navios nativos, portais exteriores, céu local e alcance
aprovado quando a instalação Java original local pode ser validada.
Novos mundos usam o envelope normal EJN1, distinto de EJW4 da sala E.
A referência local é fixada por digest do catálogo e a semente do mundo.
Sem referência válida ou dados locais desativados, a criação permanece
no modo legado. O inicializador não migra mundos existentes, não altera
saves pessoais e a falta de recursos externos não impede abrir o jogo.
O atalho de panorama/teleporte permanece exclusivo da sala de teste.
O desempenho no Acer continua dependendo de medição própria.

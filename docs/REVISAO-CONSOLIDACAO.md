# TechCraft — auditoria da consolidação (25/12)

Este documento distingue código integrado, disponibilização em mundo comum,
aceite visual e medição técnica. Não é uma declaração de jogo completo.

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
  por David às 13:41. R2 separada em validação; não faz parte desta base.
  Coro G49 ainda técnico.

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

A lista final da main e os itens faltantes serão confirmados contra o hash
publicado e resultados dos testes, não inferidos de uma branch local.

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
| End | G47/G48 rejeitadas na tela: distribuição, percepção de vazios, cidades/navios e geração integrada. G48 R2 isolada, névoa/densidade medidas sem assumir aceite; coro G49 ainda sem registro e ciclo normal. Preservar dragão, élitros, shulker e moldura já aprovados. |
| Overworld | Auditoria de cavernas profundas em ardósia, aquíferos, copas de acácia e suporte de árvores na neve em múltiplas seeds; distribuição/variantes de biomas, geografia e estrutura não equivalem a uma reprodução integral do Java. |
| Nether | Geração/loot/registros de fortalezas, bastião, biomas e fauna infernal; completar e validar variantes naturais, portais e progressão cruzada sem recompensas duplicadas. |
| Estruturas / vilas | Mansão/saqueadores/invasão, monumento/guardião e condutor, masmorras/geradores, aldeia zumbi e comerciante: completar comportamento, geração normal quando ainda em QA, loot/profissões, trajetos e estrutura específica. |
| Fauna | Promover morcego, endermite, trela de lhama e novos fluxos aprovados à geração/estado nativo comum com identidade e save corretos. Cobrir papagaio, jaguatirica, burro/mula, cavalos esqueleto/zumbi e outras variantes que ainda não foram portadas; evitar duplicar gato/cavalo já existentes. |
| Arte | Modelos e animações dos demais mobs, variantes de lobo sobre o modelo aprovado sem perder peles, retratos/itens raros, partículas, iluminação e ambience. Texturas locais já aprovadas não serão substituídas por aproximações genéricas. Sem assets de terceiros incluídos. |
| Armazenamento e estações | Port normal dos fluxos privados aprovados (compoteira/funis, estante, cortador, rebolo, bússola, golem, menu comerciante), compatibilidade de inventários e save, ação completa por redstone e continuidade em chunks não carregados. |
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

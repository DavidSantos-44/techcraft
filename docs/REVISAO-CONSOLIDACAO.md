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
- Geral 48 do End: enviada separadamente após a reprovação da distribuição
  da G47. Não faz parte desta base até aceite visual. Coro G49 ainda técnico.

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

# Catálogo local de mapas (QA técnico, não jogável)

Base: MCQ1 test-only. O registro ordinário continua sem mapa físico vazio/preenchido e sem painel de vidro próprio. Não distribuímos arquivos do cliente Java.

## Bloqueios de integração

- `ITEM_TREASURE_MAP=1809` representa o item legado de tesouro de naufrágio (max_stack=1); não pode adquirir identidade de MapStore. O resolvedor de nomes/loot tem aliases `map` e `filled_map` para esse item. A proteção conservadora do importador de receitas é um delta separado; este catálogo não altera a normal.
- IDs 65000–65002 estão **somente** no fixture `cfg(test)`. A inspeção verifica ausência no registro corrente, distinção, namespace de blocos e bandas privadas conhecidas. Não aloca nem certifica IDs de produção em todos os perfis. Não existe scope App/MPC2/MCQ1 sancionado para mapa real; o painel de vidro também não foi registrado.
- O carregador aceita **exatamente** versão local 1.21.1, receita de 8 papéis + bússola ao centro → 1 `minecraft:map`, modelos locais item/map e item/filled_map e o pai gerado. Referências de PNG são lidas pelos layers do modelo. Exige backgrounds locais `textures/map/map_background.png` e `map_background_checkerboard.png`. Um formato desconhecido ou qualquer entrada ausente recusa; nenhuma imagem é substituída por arte procedural. 1.21.8 requer contrato próprio.
- O fixture sintético comprova integridade ZIP/PNG, receita pela grade nativa, layers do ícone preservados pixel a pixel e geometria genérica, prefixo do atlas e limite sem truncamento. Os backgrounds e raster 128×128 ficam separados. Isso **não** é renderer Java do mapa: tint de markings, escala/pose real do item na mão, seleção de background, mãos do jogador, decoração/map markers, item frame, integração GPU e capacidade do perfil completo com recursos locais permanecem pendentes.
- Sem arquivo cliente autorizado acessível no ambiente de QA, a compatibilidade dos modelos/PNG/receita com o JAR original não foi medida. A fixture não prova a presença nem o formato real dessas entradas; não há download.

## Validação de catálogo no cliente local (desenvolvedor)

Em uma máquina autorizada, com JAR Java 1.21.1 já instalado, fornecer o caminho absoluto por `TECHCRAFT_QA_MAP_LOCAL_JAR` e executar:

```
cargo test --locked --no-default-features --features qa-cartography-item-carrier --lib cartography_local_catalog_authorized_jar_if_supplied -- --nocapture
```

Somente lê dados locais. Se não houver JAR, o teste registra `CARTOGRAPHY_LOCAL_REAL_JAR_NOT_CHECKED`, nunca sucesso de compatibilidade. Nenhum ícone/arquivo Java é criado no repositório ou empacotado.

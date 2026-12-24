# Isolamento Astra CAM1/CTS1: dois executáveis no mesmo pacote

Base df91296a1aeaf768a1b968a27e549db405805f6c. Este é um gate técnico,
sem publicar ZIP, sem mudar main, sem alterar o atualizador ou saves pessoais.

## Causa

A feature `qa-camaras` registra 65 itens CAM1 e 12 variantes de livros
(Densidade, Ruptura, Ventania); `qa-cidade-ancestral` registra 6 itens
CTS1 e 3 livros Passo Velado. O catálogo real de busca/abas usa
`hud::creative_tab_offers`, `creative_offers`, `ItemRegistry::ids` e
`ENCHANT_DEFS`, sem filtro de root. Pior: `crafting::recipes` registra
receitas CAM1 incondicionalmente quando compilada. Uma grade comum
com placa de cobre + tijolos de pedra já produz o bloco/item 1000,
sem haver nenhum item QA anteriormente. Esconder a aba, restringir
apenas geração ou bloquear a importação não resolve a progressão.

`game_from_bytes` também aceita os envelopes reais somente com as
features compiladas. O binding anterior separava raízes e flags de
redstone, mas não impedia a disponibilidade de CAM1/CTS1 em N/S/M.
Mudar registries, atlas, receitas e encantamentos por root exigiria
revisar muitos caminhos de consumo, testes e cache e não é necessário.
A separação no processo mantém todos os IDs e código existentes intactos.

## Contrato do launcher (sem alterar o empacotador aqui)

- `TechCraft-Visual-B.exe`: build sem `qa-camaras` e sem
  `qa-cidade-ancestral`, mesmas demais features previstas para N/S/M.
- `TechCraft-QA.exe`: build com ambas, mesmas demais features;
  nunca iniciar sem o binding autenticado T. A entrada main recusa
  normal/N/S/M e qualquer manifesto single antes de cwd/log/save.
- Um único pacote/launcher. Manifesto `previa-manifesto.json` conserva
  `sha256` normal e acrescenta `sha256_qa` (64 hex, diferente do primeiro).
  T escolhe o segundo; N/S/M o primeiro. O launcher valida ambos os
  hashes em T. Rust valida o hash do processo selecionado, feature set,
  cwd, raiz, marcador e flags. Um root de versão anterior não é sobrescrito.
- A raiz T continua `qa-end-nativo`. Somente ela contém
  `qa-astra-root.txt` (`TECHCRAFT QA ASTRA ROOT 1\n`),
  `qa-end-procedural.txt` (`TECHCRAFT QA END PROCEDURAL 1\n`) e
  `mundos/{qa-camara-da-patina,qa-cidade-do-silencio,qa-end-procedural}`
  com `meta.cfg`/`mundo.dvxl` reais. Marcadores UTF-8 sem BOM e LF final.
  Os hashes dos saves *fontes* pertencem ao preflight do preparador;
  não se revalidam hashes de saves jogados/mutáveis. O binding não
  constitui assinatura remota, e é proteção contra troca acidental.
- O `techcraft-geral-root.txt` grava o hash realmente escolhido; o
  manifesto single legado continua funcionando para builds sem CAM/CTS.
  Nenhum novo modo ou variável de ambiente, updater continua off.

O gate `gate-astra-runtime-isolation.yml` compila ambos os processos
headless de verdade no Windows; prova catálogo, craft, cinco modos,
executável errado, direto, markers, cena ausente e manifesto adulterado,
controles e logs intactos. Não é teste visual, não cria package jogável.
Empacotamento/integração posterior deve copiar ambos os binários e
incluir os dois no inventário/hashes exatos do ZIP e nos preflights.

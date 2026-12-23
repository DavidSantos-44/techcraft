# V113 candidato G25: coabitação autenticada com V111 e relight

Base exata Geral25 b4837e39e80e8b5fa798c248580432cc5fa9da7b,
tree 4c439b8cafe7a3e6ef3b12708eca92b5ba35714b. Parent funcional V113
App 8059578 / gate 51281309740 (verde); mapas de lava e codec conservados.

## Escopo
- Capability booleana `lava_qa` no manifesto e par
  TECHCRAFT_QA_LAVA_V113 / TECHCRAFT_QA_LAVA_V113_ROOT são obrigatórios
  no T. Binding valida assinatura/identidade do executável existente,
  arquivos reais, marcadores de raiz/mundo e header 113 antes de fixar
  o escopo. Par incompleto, manifesto ausente/inválido ou cena
  incompleta recusam o processo. N/S/M e normal continuam sem V113.
- V111 (bloco946/item970) mantém seu próprio binding redstone.
  Relight mantém o par closure/direct_sky original; lava não adiciona camada ao atlas, ninguém liga
  outro perfil ao ativar lava. T combinado tem registry982 e
  emissão da lava15; T somente V111 registry947; off registry941.
  Lookup lava precoce congela somente lava off, **não** inicializa
  ClassTable antes de instalar binding redstone.
- V113 pode envolver V111 apenas se ambos escopos estão ativos.
  V111 standalone permanece certificado exatamente, V111→V113
  recusado. Header V113 e Session dedicada bloqueiam downgrade e
  release/loader comum; CRC não é uma assinatura criptográfica contra
  alguém que deliberadamente reconstrua outro arquivo.
- A cena V113 é separada de V111, magia e relight. Stages test-only
  ignorados geram 4 arquivos em raiz nova; sem preparador de V113 no
  executável distribuível. O montador só incorpora `-LavaStage`
  quando explicitamente solicitado para o grupo Geral26+, verifica a lista e
  hashes das duas cópias, recusa colisão de pasta/marker. Manifesto
  recebe lava_qa=true somente nessa futura montagem. PrepararSemAbrir
  verifica a cena, mas não concede flags. Lista de cenas exata aceita
  o slug somente mediante TECHCRAFT_TEST_GENERAL26_ROOT.
- O App T abre e grava somente pelo Session dedicado, não usa AVN1,
  troca V113→V111→V113 e controle comum sem vazar marca; fixture V111
  original permanece intacta.

## Prova local
Matriz real headless G25: T/N/S/M-A/M-B/normal, escopos independentes,
V111 standalone real e V113→V111 misto com lava981 e redstone946/item970,
persist/reopen byte-exato, nesting inverso e ambos escopos ausentes
recusados, pares relight on/off, hashes das sete entradas dos stages
mantidos. Ciclo completo volta ao V113 puro, legado V16 SHA igual.
Gate Windows inclui binário render com features G25+V113, App real e
cópia PowerShell. Não é pacote/publicação, nem teste visual do Acer.

Os sete IDs estendidos atravessam a tabela de cubos (COMMON=1024):
fora do T não são reconhecidos como fluidos; dentro, nenhum é cubo
cheio e cada caixa usa a altura 7/9..1/9. O processo real trava ambos
os escopos antes da montagem. Não equivale à validação visual.

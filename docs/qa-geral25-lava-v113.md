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
  verifica a cena, mas não concede flags. Esta rodada independente não
  altera a lista de testes de navio/cidade do End da base c7060e03;
  qualquer futura montagem precisa integrar a lista exata de cenas.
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


## Correção de pilha (base G25 c7060e03)
O gate 51285767190 falhou no processo T de debug com stack overflow
0xC00000FD imediatamente após RAW_RLE_REFUSED, enquanto os controles
N/S/M/normal e T precoce passaram. Reprodução Linux com a mesma matriz,
mesmas fixtures e limite explícito de 1024 KiB: build headless minimal
passou; build com as features de codec do executável completo
(`experimental-jukebox-loot,experimental-hidden-effects`) abortou
no mesmo ponto; exatamente o mesmo baseline passa com 2048 KiB.
Sem GPU, áudio, textura ou mudança de stack de produção.

Frame x86-64 Linux medido por `nm -C` + prólogo `objdump -d`,
build dev debug=0 (valores ilustram pressão de stack, não memória heap
nem a ABI Windows):

| Função | Antes | Depois |
| --- | ---: | ---: |
| process_probe | 190536 B | 23864 B |
| Session::persist | 45720 B | 472 B |
| Session::open | 34296 B | 34296 B |
| game_from_bytes | 51000 B (duas entradas V113) | 51000 B (uma) |
| NLV1 open | 30536 B + segunda entrada comum | 45704 B, sem segunda entrada comum; split 1608 B / restore 776 B |
| game_from_bytes_body | 333464 B | 333464 B |
| game_from_bytes_inner | 118712 B | 118712 B |

Removemos a recursão V113 somente no módulo NLV1: parse do descritor
versão/CRC/linhas e despacho direto ao inner permitido (V111/outer),
repetindo exatamente as verificações terminais de claims e voos, antes
de restaurar. O arquivo compartilhado save.rs permanece byte-idêntico
ao candidato V113 anterior 11c1c66; não há novo blob dele. A sessão
real de persistência valida
cada arquivo separadamente, com o mesmo número de verificações.
O diagnóstico preserva todas as ações e negativas, em fases separadas
legacy/pour/mixed/collect/dry; cada fase usa a pilha padrão da main,
assim como o App real. Nenhuma alteração a tamanho de stack, linker,
perfil de otimização ou formato de save. O gate Windows imprime a
reserva/commit do PE real e exige o App completo, não aceita só core.
O mesmo teste full-codec Linux em 1024 KiB passa com esta correção
restrita a V113, sem transferir novos arquivos de código compartilhado.
Os limites de código legado e paridade visual permanecem os mesmos.

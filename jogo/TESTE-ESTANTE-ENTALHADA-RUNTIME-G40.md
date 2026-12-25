# Estante entalhada: modo L dedicado G40
Base exata G40 f0538513847283e40017dd0471f7be0c56ad73d9.
DELTA QA separado, sem release, atualizador, pacote ou alteração da main.
Estante pré-colocada, seis centros da face norte; prova App real insere
e remove, comparador 1–6 e dois salvamentos/reaberturas privados CSQ1.
Sem item da estante, aquisição, colocação, quebra, Creative/hopper,
drop no inventário cheio ou fronteiras de clique não verificadas.

Futuro preparador do pacote: compilar **exe separado** com
`render,qa-chiseled-bookshelf-runtime,qa-local-log-ends`, sem Astra,
companheiro perf, cortador ou outras identidades. Manifesto G40
declara `sha256_shelf` próprio, diferente de N/QA/perf/C e quaisquer
outros `sha256_*`. Não usar `sha256_qa` nem capacidade T antiga.
Modo **L** com raiz exclusiva `qa-estante-entalhada`, marcas
`TECHCRAFT_QA_SHELF=1` e `TECHCRAFT_QA_SHELF_ROOT`, atualizador off,
`TECHCRAFT_JAVA_REF` local validado. O preparador
`qa_shelf_runtime_stage` cria exatamente uma nova sala em raiz L
descartável vazia; nunca sobrescreve. O exe L recusa standalone,
N/T/S/M/C/K, outras flags, hash/marker/raiz incorretos e outros mundos.
N/T/C e G39 normal não recebem IDs, camadas ou autorização L.

A fonte local indicada é a única fonte da estante. Java 1.21.1 e 1.21.8
são candidatos **somente** se receita, 256 estados, cadeias de modelos,
PNGs 16×16 e geometria estiverem completos. Não se afirma ter validado
o arquivo real do David; a prova executável usa JARs sintéticos (não
distribuídos). Sem fallback visual. Blocos 3800–4055 só existem no
processo L; Item3800 continua não registrado. CSQ1 não abre no leitor
comum. No máximo 17 camadas adicionais, mínimo real medido do atlas
da mão + mundo e limite efetivo da GPU. Prefixo é preservado. Falta
de arquivo, colisão, modelo/receita incompatível ou orçamento
insuficiente recusam o início da bancada, sem afetar o boot normal.

Para a interface unificada futura, o arquivo aditivo
`qa/visual-b/Liga-Estante-Geral40.ps1` oferece
`Set-GeralShelfLaunchRoot(package, normal, javaLocal)` depois de carregar
o helper comum. Retorna Exe/Root/Mode L, limpa flags de outras bancadas,
valida hash/marker/raiz e não grava mundo. O chamador usa seu resolvedor
Java local existente e o preflight Rust, e chama
`Clear-GeralShelfLaunchRoot` no finally. Nenhum helper comum foi editado.

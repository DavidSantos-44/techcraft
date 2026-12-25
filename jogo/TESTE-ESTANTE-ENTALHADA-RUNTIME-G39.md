# Estante entalhada: sala QA opcional G39
Base agregada G39 b461ca936b4be66334b97feff569ab7cac5fc66b.
Branch separada, sem release, atualizador ou pacote. A sala tem estante
pré-colocada, seis posições centrais da face norte; a prova App real
insere e remove, compara 1–6 e salva/reabre o estado privado CSQ1.
Sem receitas de aquisição, item da estante, colocação, quebra,
Creative/hopper, drop com inventário cheio ou fronteiras não verificadas.

Para o *preparador de pacote* somente: compilar com
`qa-chiseled-bookshelf-runtime` além do perfil G39. O manifest G39
precisa de `qa_shelf_room:true`, flags explícitas `TECHCRAFT_QA_SHELF=1`
e `TECHCRAFT_QA_SHELF_ROOT` apontando a raiz T autenticada. O preparador
`qa_shelf_runtime_stage` cria exatamente uma nova sala em uma raiz T
descartável, não sobrescreve mundos/markers. Sem as flags nada é
ativado; N/S/M recusam a autorização. Com as flags, somente a sala
assinada abre, sem criar outros mundos.

O arquivo local indicado em TECHCRAFT_JAVA_REF é a única fonte da
estante; Java 1.21.1 e 1.21.8 passam apenas se receita, 256 estados,
cadeias de modelos, texturas 16×16 e geometria estiverem completos.
Não se afirma que a instalação real do David foi validada. A prova
de processo usa um JAR **sintético**, jamais incluído num pacote.
Não há fallback visual para a estante. Registro 3800–4055 só existe
no processo T específico; Item3800 continua não registrado. CSQ1
não pode abrir no leitor comum.

Orçamento: no máximo 17 novas camadas (2031/2048 observadas no Acer)
e pelo menos a margem calculada pelo atlas do mundo + sprites da mão;
limite efetivo do adaptador também é verificado antes de alocar GPU.
O prefixo do atlas é preservado; os modelos 256 são anexados somente
depois de validar toda a fonte local. Se faltar arquivo, houver
colisão, modelo/receita incompatível, ou orçamento insuficiente,
o início dessa bancada recusa; o boot normal não é afetado.

# Mapa vazio — receita local no App de QA

Base exata raster surface `f1b18cb8227b44b9d998840c1d7f63761f9aec09`.
Somente `cfg(test)` no App MCQ1 marcado, sem alteração no mundo normal.
O catálogo lê e valida recipe/map.json em referência local Java1.21.1,
o teste usa apenas JAR sintético original. A receita confirmada pelo
parser é 8 papéis + bússola no centro, formando um mapa vazio.
A receita do fixture entra apenas no App headless autorizado, após hash,
path, witness e scope, e antes da abertura. Receita/padrão conflitante
recusa toda autorização; App normal e Test antigo sem persistência não
recebem receita. O uso à bancada existente ocorre por raycast no bloco
e posição esperados, não por UI fabricada. A ação de clique verifica a
scope também; marker/source inválido enquanto aberta recusa o débito.

Testa 16 papéis e duas bússolas por cliques reais de inventário/grade
3×3; preview não debita; cursor incompatível e marker alterado não
consomem; dois cliques de saída produzem 2 mapas vazios, terceiro não
duplica. Fecha UI, salva e reabre via MCQ1, usa um mapa, salva/reabre
outra vez, usa o restante, preservando dois IDs distintos no MapStore.
O estoque não é injetado nem transformado em treasure_map. A origem
dos ingredientes no teste é fixture em save descartável. Sem receita
de mesa cartográfica, GUI cartográfica, leitura de JAR real comprovada,
renderizador especial, novos IDs ou pacote jogável.

# Triagem precoce de direção da água anterior — bancada isolada

Base `d6c6250`: provider experimental encontrou 3 pares Ready com apenas
um tile de plano e sete Veto; nos três pares com dois planos, cinco
bocas/planos falharam mesmo isoladamente em `Current`. Nenhuma prova de
interação entre dois planos individualmente seguros. Este ramo investiga
seleção da boca, **não muda fluxo, nem geografia superficial, nem ativa
produção ou perfil global**. Piloto/provider existentes continuam
chamando o caminho histórico (guard=false); guard=true só é usado nos
testes explícitos desta bancada.

## Critério fixado antes da medida

- Mesma lista e ordenação de bocas naturais, mesma janela de no máximo
  12 candidatas por tile (24 por par), halo 5×5 imutável, nenhuma boca
  inventada, nenhum novo teto ou barragem. Testar o vetor da água
  preexistente fora do footprint, na vizinhança de raio1, exatamente como
  o veto final. Guarda reprova alteração e segue para outra candidata
  dentro da mesma janela; não aceita mudança por tolerância. O solver
  completo, repetição de ordens, queda, contenção, seam e seis provas de
  chegada reais em 169 chunks permanecem obrigatórios para par Ready.
  No piloto de referência preserva sua prova 4×49+2×169.
- Negativo sintético unitário: água anterior muda direção com vizinho
  novo, guarda veta; boca isolada não altera direção, guarda permite
  **somente prosseguir à prova**, não concede admissão.
- Preservar rigorosamente seed0 do piloto (93 writes, 25 chunks, 2 fontes,
  6 provas), e três Ready conhecidas do provider (seed0 59 writes,
  seed7 21, seed−1 24), comparação original/guardada de todos IDs, canais
  de luz, marcas de água e footprint. Se qualquer referência mudar,
  não promover a escolha nova.
- Mesmos cinco vetos individuais conhecidos: seed5 tile2/3,z0, seed23
  tile0/1,z1, seed123456789 tile5,z−2. Executar original (deve continuar
  Veto Current), guardado e guardado inverso, medir tempo de worker e
  número de candidatas geométricas/consideradas/solves iniciais/repetições/
  vetos antecipados. Resultados e 50 volumes exatos nas duas ordens.
  Controles DVXL scratch/edição intactos. Ready somente se passar as
  6 provas finais de 169 chunks. Pelo menos um novo caso Ready é requisito
  para considerar a triagem útil; se zero, registrar não promovível.
- Tentar os mesmos três pares reais com guarda, ambas ordens, relatar
  quantos Ready e ambos planos Ready. Não requerer artificialmente
  dois planos e não afirmar distribuição entre pares/Z/diagonal.
- Compilar padrão sem feature e rodar referência antiga de cascata;
  dados/fluxo normal não mudam. Tempo release de worker não é FPS Acer.

A guarda é aplicada depois do primeiro solve completo de uma combinação
proposta e antes dos dois re-solves de determinismo: compara o mundo
original do halo imutável com o resultado, sem ler estado vivo. Isso pode
poupar re-solves de uma proposta que já altera água anterior; também pode
considerar mais candidatas, custo de obter uma alternativa segura. O
resultado final mantém o veto Current real; a guarda local não é prova
de chegada nem pode substituí-la. Caso a guarda local rejeite primeira
fonte cuja combinação posterior seria válida (ou qualquer referência
mude), a solução não satisfaz a meta e não se promove.

## Primeiro resultado (Windows 50997711936, HEAD7c456503)

Negativo unitário verde; piloto seed0 93 writes e par seed0 59 writes
iguais, zero veto antecipado nessas referências. Seed7 antigo Ready21
contra novo Veto(Light) na sexta chegada (save frio, inversa), testemunho
(159,173,-17) no Y interno, muito acima/fora do núcleo. A referência
falhou: **não promover**. A prova de luz é orçada por tempo de parede
(`process_light`) em ambas versões, e não se pode inferir sem medir se a
escolha mudou ou a simulação de luz variou. Diagnóstico complementar
compara a própria escolha de plano em seis tiles de referência, separada
da chegada. Cinco vetos e três pares continuam medidos mesmo se a prova
de referência falhar; não reduzir critério nem trocar orçamento de luz
para esconder diferença. Qualquer promoção futura exige estabilidade da
referência, não apenas uma execução favorável. A guarda mantém um World
original puro adicional de 25 volumes por tile em execução, descartado
ao fim; nenhum acesso ao World vivo.

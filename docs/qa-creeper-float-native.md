# Creeper: FloatGoal, contato e controle JUMP
Referência factual Java 1.21.1: servidor SHA-1
59353fb40c36d304f2035d51e7d6e6baa98dc05c, mapeamentos
03f8985492bda0afc0898465341eb0acef35f570, ZIPs externo/interno sem
áudio, temporários removidos. FloatGoal prioridade 1 usa exclusivamente
JUMP, permitindo Swell MOVE simultâneo. Ativação quando está na água e
profundidade > limiar (0 se altura do olho <0,4; senão 0,4), ou na lava.
Atualiza a cada tick enquanto ativo; seleção alternada não faz limpeza
de elegibilidade, mas sorteia chance <0,8 f32 para preparar JumpControl.
Este núcleo produz a intenção JUMP; não define velocidade nem substitui
física de líquidos, veículo, primeiro tick ou estado de contato real.

Consulta real de células simples do motor deflaciona caixa em 0,001;
para água, altura amount/9 f32 (fonte/queda amount 8, fluxo 8-level),
ou 1 quando o mesmo fluido existe acima. Para lava fonte/queda idem,
mas nível corrente comprimido não prova amount Java e retorna ausência
de evidência. Chunks ausentes e caixa inválida também recusam, sem ler
ou editar trecho ausente nem presumir bloco waterlogged. Sem ativar
controlador normal. Testes de contato real fonte, fluxo raso, coluna,
lava fonte e desconhecido; prova controles MOVE e JUMP independentes.

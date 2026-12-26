# Creeper — recibo virtual de efeito em entidades e cobertura

Contrato isolado de jogo voxel, sem ativação em mundo comum. Referência factual da distribuição oficial Java 1.21.1 (servidor SHA-1 59353fb40c36d304f2035d51e7d6e6baa98dc05c, mapeamentos 03f8985492bda0afc0898465341eb0acef35f570; ZIP externo/interno sem áudio, temporários removidos).

A inspeção de Explosion e ExplosionDamageCalculator confirmou:
* A consulta de cobertura usa uma grade de amostras sobre a caixa real da entidade, com passo por eixo 1/(2×extensão+1) e recentralização horizontal. Raios de colisão ignoram fluido; fração retorna em f32.
* A distância relativa é medida nos pés da entidade, enquanto a direção da reação usa o olho (TNT primada é exceção fora deste escopo).
* O valor bruto dos pontos de vida é fracionário em f32, não inteiro truncado. Cobertura totalmente bloqueada ainda produz o termo 1 quando a entidade passa pela admissão; o vetor de movimento é nulo. Resistência de knockback reduz somente reação, não o cálculo bruto de HP.
* Fora do limite da potência virtual, ou direção nula, a consulta da entidade não gera recibo.

O módulo calcula a grade em f64 original, usa as caixas e raios reais do motor em f32, rejeita chunk ausente em vez de inventar cobertura. Os testes distinguem ar livre, laje e parede inteira, além de valores fracionários e limites. Isso não prova identidade de raios na fronteira numérica Java, dano efetivamente admitido, encantamentos, dificuldade, aplicação de movimento, destruição de blocos, itens, nuvem ou cabeças. Nenhum desses efeitos foi habilitado ou alterado. A rotina legada continua intacta.

## Admissão separada da cobertura
Entidade comprovadamente fora do limite ou com vetor de direção nulo não
é o mesmo que colisão desconhecida. O código diferencia esses estados,
preservando o antigo retorno opcional por compatibilidade. Na fronteira
inclusiva a cobertura é consultada; um alvo fora não exige carregar chunk.
Origem/entrada inválida continua desconhecida. Não altera o caminho
normal; prepara o futuro commit de terreno mesmo sem jogador no alcance.

# Comparar a fila de malhas com água

1. Extraia a prévia numa pasta só dela. Abra **Iniciar-comparacao-A.cmd**,
   entre em **QA encosta e fluxo**, coloque água no bloco dourado, siga o
   canal cruzando dois chunks e volte para recolher a água.
2. Faça a mesma rota em **Iniciar-comparacao-B.cmd**, com o mesmo preset,
   distância e estado da tela F3. O escoamento e a luz devem parecer iguais.
3. Cada modo guarda `medicao-snapshot.txt` na própria pasta. Compare os
   lotes de 600 quadros: malhas enviadas, avisos de luz, tempo de frame
   P95/P99 e quantidade acima de 5,56 ms. O arquivo fica local.

Os dois atalhos usam o mesmo executável, a mesma captura otimizada e
mundos separados. Só os avisos de luz mudam. O atualizador fica desligado
e não é necessário copiar saves reais.

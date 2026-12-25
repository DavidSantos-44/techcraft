# Correção do End: alcance visual e censo regional (25/12)

A distribuição de ilhas da Geral 48 foi reprovada pelo David. Não foi
alterada a densidade por um multiplicador aleatório. O perfil E tinha
névoa aplicada muito cedo, diferente da dimensão original: no preset
Bonito, raio de seis chunks, visibilidade limpa até 31,1 blocos e névoa
opaca a 77,9; a distância esférica piorava a vista do alto.

A inspeção factual do cliente oficial Java 1.21.1 (mappings SHA-1
2244b6f072256667bcd9a73df124d6c58de77992) foi feita por requisições
HTTP Range apenas aos registros das classes do renderer e efeitos End,
e ao include de fog para conferência da curva. End não pede névoa densa.
A distância de terreno é cilíndrica e a faixa de transição usa
D - clamp(D/10,4,64) até D. No raio seis: 86,4–96 blocos. Foi
implementada a curva equivalente, sem expandir o raio nem modificar
geração, mipmaps, sombras, física, iluminação ou água. Dimensões e
mundos normais permanecem inalterados. Arquivos da referência removidos.

Censo em quatro regiões da seed da sala (42), cada uma com área 32 × 32
chunks, total 4.096 chunks e 1.048.576 colunas. Foram examinados os
máscaras reais da geração de base e os carimbos de pequenas ilhas. O
servidor oficial Java 1.21.1 (SHA1 59353fb40c36d304f2035d51e7d6e6baa98dc05c,
JARs sem áudio) foi consultado separadamente para 4.096 colunas centrais
desses mesmos chunks, com digest de ocupação 128 níveis; a comparação é
contra as máscaras nativas antes do carimbo de ilhas pequenas. Não é
teste visual e não é medição de FPS em Acer. Nenhuma classe, shader ou
arquivo de referência distribuído.

Na amostra, 2.335 chunks não vazios, 428.679 colunas com terreno.
A antiga curva deixava 876 colunas amostradas na faixa completamente
livre de névoa com as alturas das quatro câmeras; a correção aumenta essa
contagem para 53.815, mantendo exatamente o mesmo raio e terreno. A
cobertura teórica limpa em raio 12 é 172.129, mas não aumentamos o raio
por configuração ou sem medição no PC do David. Esses números são
censo de terreno, não contagem de pixels visíveis (frustum e oclusão
ainda se aplicam). A vegetação do coro e feedback visual continuam
pendentes.

# Luz inicial, duas alternativas do mesmo laboratório
Ambos os patches partem da #151 5448bf8c. Aplique somente um, com git apply --directory=jogo na raiz.
- luz-geracao-sem-registro.patch elimina o registro dinâmico que a função de luz nunca consultava, sem reservar memória nova em repouso.
- luz-geracao-reuso-experimento.patch inclui a remoção acima e duas pilhas reutilizáveis por worker, até 384 KiB de capacidade total retida. Não usar junto com a opção mínima.
- A bancada dot_generation_alloc_light mede em Linux 192 chunks por dimensão por execução (16 casos repetidos). A opção mínima elimina 8 alocações/realocações e 89.760 bytes solicitados ao alocador por chunk, sem baixar preset. A opção com pilhas elimina mais eventos/bytes, mas o P95 do tempo não demonstrou ganho confiável no Overworld; a sobrecarga de memória a torna experimento, não recomendação.
- Hashes dos blocos e dos dois canais de luz no Overworld, Infernal e Final coincidiram. O teste de dois workers compara os bytes dos canais com o caminho anterior.
- É trabalho de geração de CPU, não medição de FPS nem resultado no Acer. Não incluído na prévia de água.

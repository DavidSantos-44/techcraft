# Piloto de nascente natural na criação de mundo novo

Este ramo experimental não habilita nascentes no gerador comum. Não
muda a física, o shader, a textura, a cadência de água, a geografia,
a escolha de spawn ou o formato do save. Não importa recursos de
terceiros. Não há arquivo de cena nem câmera predefinida.

O piloto exige simultaneamente:

- compilação com a feature `experimental-natural-springs`;
- `TECHCRAFT_NASCENTES_NOVO_MUNDO=1`;
- pasta descartável **mundo-nascentes-piloto/mundos**, preexistente,
  ao lado do executável no diretório de trabalho;
- criação de um mundo novo pelo menu comum, em uma seed com uma
  nascente comprovada na região normal de 5×5 chunks do spawn.

Se o worker não encontrar configuração estável no orçamento de
12 candidatas, ou discordar da geração/streaming de controle,
nenhum mundo é criado. O mapa anterior não é alterado. Uma
falha não habilita água artificial nem tenta outro ponto de spawn.

A preparação usa os mesmos arquivos de solver das sondas históricas.
A região é centrada no chunk do spawn seco normal: só o miolo de
3×3 pode ganhar uma ou duas fontes naturais inferiores a Y interno
60; oitavas, bordas, água anterior e superfícies ficam intactas.
Conserva a identidade dos 25 chunks-base e verifica o anel real
7×7, ambos os sentidos de chegada, tanto no mundo fresco quanto
após o codec real de save. O histórico observado por tick, o
footprint e a iluminação acima de Y interno 112 devem coincidir
com o controle (fora dos novos blocos de água). O worker retorna
apenas os 25 chunks do prime, ainda antes da criação de arquivo.
A inserção de cada chunk segue a ordem normal, recalculando luz.

Os chunks modificados são gravados pelo save existente do jogo.
Não há novo perfil de gerador ou atualização retroativa de saves.
Os chunks frios retêm o conteúdo gravado normalmente; ao retornar
não se reaplica o plano, nem o worker atua em mapas reabertos.
As provas do gate incluem o App com gravação e reabertura normal,
descarga via streamer, retorno ao mesmo spawn e controle intocado,
e a comparação com toda a região de nascente inicialmente fria.

As medições de spawn, geração-base (25 chunks), geração do anel
(24 chunks), solver e provas de admissão são tempos de preparação
do worker, **não FPS do Acer**. Os testes headless não autorizam
afirmar aprovação visual, frequência vanilla nem segurança universal
em todo o streaming. A distribuição global de fontes e a integração
em regiões descobertas depois do spawn exigiriam outro perfil de
geração determinístico e persistente; continuam fora deste piloto.

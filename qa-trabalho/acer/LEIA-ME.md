# Restauração do diagnóstico Acer (trabalho, não publicar)

Base: #150, a9ba15d68bea58d2c46dec8abbc5293589104777. Este arquivo é uma reconstrução funcional
a partir dos comandos-fonte recuperados, não o blob original.
Original histórico: `11ef083e25ba8ab23be91421bbf362939db9edd71004aa9c69487ddada4e518d`.
Reconstruído: `885a51508c33e712193d29706a878895dc1bf4629cbec7c611fffd8919ded4f8`.
Sonda e empacotamento foram reescritos de forma mais curta; também mudaram
comentários, formatação, lançadores e precisão decimal das amostras. A função
de invalidação de copas reaplica a pré-filtragem e o teste de equivalência.
Sem ativos externos, binários, decompilações ou saves do usuário.

Aplicar de dentro de `jogo` com
`git apply ../qa-trabalho/acer/acer-consolidado-reconstruido.patch`.
Foram verificados `git apply --check`, check Linux render/audio e geração de
dois saves idênticos reabertos (767 B, seis chunks de percurso livres).
Rota: X336,5→416,5, Y162 exibido, Z−246,5, 10 s de aquecimento,
7 s parados e 13 s de deslocamento. Bonito 6/1280. Atualizador desligado.
`cargo run --locked --example dot_qa_apresentacao_acer -- <pasta-nova>`
e `qa/apresentacao/Preparar-Prev-Acer.ps1` preparam a próxima rodada.

Não foi executado no Windows/Acer neste replay. A aquisição e o submit/present
são tempos na CPU/parede; a cadência de redraw não é o FPS realmente exibido.
Somente restauração local, sem workflow, release ou PR.

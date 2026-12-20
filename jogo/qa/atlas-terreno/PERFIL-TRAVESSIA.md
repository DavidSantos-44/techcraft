# CPU de streaming durante uma travessia

Na raiz do repositório:

    cargo run --locked --release --manifest-path jogo/Cargo.toml --example dot_perfil_travessia -- 20261217 6

O ensaio parte do spawn seco da seed, aquece o raio, cruza onze pontos em
chunks e volta ao início. O perfil usa o planejador, a geração, a
inserção iluminada e os snapshots do jogo. Cronometra por unidade:
planejamento, geração, inserção com relight, snapshot, malha e conectividade. O resumo inclui pedidos, descarregamentos e uma
impressão do terreno/luz residente no final para comparar o mesmo trabalho.

A chegada dos pedidos tem atraso lógico fixo. A geração e o mesher são
executados inline só para medir cada etapa separadamente. O perfil não
inclui callbacks do App, threads concorrentes, GPU, texturas externas ou
gravação. Não some percentis nem converta tempos em FPS. A sonda A/B do
Acer é a que mede os quadros de verdade.

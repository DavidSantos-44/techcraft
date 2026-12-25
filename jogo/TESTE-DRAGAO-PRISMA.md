# Prisma — validação visual do chefe

Base `1c316f5a`. A especificação textual orientou a escultura. Os scripts e os JSON do pacote aprovado não estavam disponíveis. A hierarquia em `src/render/prisma/mod.rs` define as âncoras locais em blocos. O shader não precisa de um pacote instalado.

## Reprodução

A partir de `jogo`, use diretórios novos. O primeiro mundo usa o exemplo de combate já existente. O segundo coloca o observador em criativo, mais afastado da boca.

```sh
cargo run --locked --example dot_qa_pouso_dragao -- /tmp/prisma-qa
cargo run --locked --example astra_prisma -- /tmp/prisma-vista
export ASTRA_STAGE=/tmp/prisma-qa
cargo test --locked --lib --features render,visual-enderman-astra render::prisma:: -- --include-ignored --nocapture --test-threads=1
cargo test --locked --test final --test telas_chefes
cargo test --locked --lib --features main-consolidada -- render::prisma::tests render::umbra::tests dragao cristal endgame:: breath:: --test-threads=1
```

Os retratos usam o pipeline wgpu do modelo com câmera de inspeção. São arquivos RGBA8 sRGB de 1536 × 960. Os nomes selecionam as poses.

```sh
for pose in side flight perch-front perch; do
    ASTRA_PORTRAIT=1 ASTRA_RGBA="/tmp/$pose.rgba" cargo test --locked --lib --features render,visual-enderman-astra prisma_offscreen -- --ignored --nocapture
done
```

## Medição

O ensaio sem janela usa o adaptador padrão do wgpu, os samplers do preset Bonito e o pipeline anterior como controle. Carrega a cena de pouso da seed 91, fixa o chefe no centro, congela a simulação e compara a mesma câmera e piso com as duas representações. São 768 × 480 pixels, com 16 quadros por lote. Descarte o primeiro par de aquecimento e use a mediana de três lotes por versão. FPS equivalente é 1000 dividido pelo tempo médio do lote selecionado em ms. Inclui montagem dos dados de desenho, envio e sincronização. Exclui a janela, a ilha completa, IA, HUD, carregamento e apresentação.

Para repetir o ensaio no Windows com a GTX 1650 e Rust instalado, abra o PowerShell na pasta `jogo` e execute os comandos abaixo.

```powershell
$env:ASTRA_STAGE = Join-Path $env:TEMP ("prisma-" + [guid]::NewGuid())
cargo run --locked --example dot_qa_pouso_dragao -- $env:ASTRA_STAGE
cargo test --locked --lib --features render,visual-enderman-astra prisma_offscreen -- --ignored --nocapture
```

Confira o nome do adaptador no log. Valide separadamente o jogo completo com o mesmo preset Bonito, resolução, posição e distância de visão nas duas revisões. O orçamento para 180 FPS é 5,56 ms por quadro.

## Inspeção no jogo

1. Coloque as duas subpastas de mundos ao lado do executável sob `mundos`. Abra Astra Prisma e observe a aproximação, o contato das quatro patas e a dobra das asas.
2. Acompanhe a mandíbula, o brilho e a nuvem. Contorne a cabeça. Observe a decolagem e o atraso das pontas das asas.
3. Afaste-se e volte a cruzar 24 e 64 blocos. Verifique a silhueta, o pulso e os olhos.
4. Em QA Pouso do dragão, teste a flecha e a espada durante o pouso. Confira a queda visual, XP e ativação da saída ao vencer.
5. As duas cenas preparadas não têm cristais ativos. Confira a ligação e a cura numa luta normal com cristais presentes.

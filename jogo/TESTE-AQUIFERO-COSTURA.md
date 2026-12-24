# TechCraft: água subterrânea
Extraia em pasta nova, sem copiar saves do jogo. Abra
`Iniciar-teste-aquifero-costura.cmd`; o atualizador fica desligado.

1. **QA caverna com ar** (seed 0, X204 Y−44 Z58): avance pela caverna
   e aguarde alguns segundos enquanto o terreno carrega. A passagem seca
   não deve começar a encher sem intervenção. A galeria desce pela ardósia.
2. **QA agua subterranea** (seed 0, X172 Y−43 Z55): confira a separação
   entre água natural e trecho seco. Não precisa repetir o teste dos rios,
   da espada, dos itens ou das vacas.

A correção impede que o simples carregamento ative fontes profundas
marcadas na geração. Quebrar um bloco que segura a água continua podendo
abrir uma passagem. A prévia não migra chunks editados de saves antigos.

# Adaptação QA da Câmara da Pátina (Astra #153)

Base Muse eee57325105e9a8f5b79e029160d28bb7861a460. Preserva a estrutura, o combate, os IDs e o codec CAM1 do Astra; não cria cobre paralelo, não habilita a estrutura em geração comum. O preparador explícito grava o único chunk alterado como editado para reabrir sem depender do gerador normal.

Fonte de comportamento: [notas oficiais Java 1.21](https://feedback.minecraft.net/hc/en-us/articles/27547857163917-Minecraft-Java-Edition-1-21-Tricky-Trials), seção Trial Omen. Duração: 15 minutos por nível, a 20 ticks/s. CAM1 só representa o frasco de nível I, então a conversão ativa agora 18.000 ticks (não 12.000). Saves anteriores mantêm o restante original. Níveis II–V, duração do Bad Omen, leite e transição Raid Omen dependem do estado único em revisão no #156; não acrescentamos um segundo relógio nem alteramos o formato. A detecção por arena e regras de cooldown do Astra são mantidas e ainda não equivalem ao spawner completo da Java.

CAM1 não envolve mundos comuns sem claims conhecidos. Mantém envelope quando há estado da câmara, blocos editados, pilhas/encantamentos QA ou portador externo não certificado (shulker, hopper extra, órfão de máquina). O leitor QA recusa claims de bloco/pilha conhecidos sem envelope. O leitor comum recusa CAM1. A eliminação de CAM1 em qualquer mundo que tenha arquivos/portadores externos não certificados continua bloqueada até traversal completo; não migramos esses dados.

Testes:
- `cargo test --locked --features qa-camaras --test camaras -- --nocapture`
- Definir `TECHCRAFT_CAMARA_QA_TEST_FIXTURE` para caminho **novo** no primeiro teste; ele grava dois arquivos descartáveis (CAM1 e a variante comum).
- Com o mesmo caminho, `cargo test --locked --test camaras_normal_recusa -- --nocapture` verifica recusa no executável sem feature e reabertura byte a byte do mundo comum.
- `cargo run --locked --features qa-camaras --example astra_camaras -- <pasta-nova> eclipse` prepara e reabre o mundo QA.

Sem release, pacote, updater ou save pessoal. Não é aprovação visual/medição Acer.

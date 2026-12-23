# Câmara da Pátina

Perfil experimental `qa-camaras`. Use uma pasta nova e saves descartáveis. O executável com essa feature habilita a geração e o perfil de gravação para todos os mundos com Overworld que ele salvar. A versão comum não abre o envelope CAM1. O perfil não faz parte do pacote Geral 25.

## Reproduzir em jogo/

```sh
cargo test --locked --features qa-camaras --test camaras -- --nocapture --test-threads=1
cargo check --locked --features render,qa-camaras --bin jogo-voxel-david
cargo run --locked --features qa-camaras --example astra_camaras -- /tmp/patina-normal
cargo run --locked --features qa-camaras --example astra_camaras -- /tmp/patina-eclipse eclipse
cargo build --locked --features render,qa-camaras --bin jogo-voxel-david
```

Copie o executável compilado para cada pasta criada, ao lado de `mundos`, e inicie essa cópia com as configurações locais do dono. O jogo usa a pasta do executável como raiz. Selecione **QA Camara da Patina**. O preparador usa a seed 7, o gerador real, uma placa de duas faces e itens de prova. Os slots 5 e 6 já trazem chaves para testar os cofres sem concluir o combate.

## Roteiro de cinco minutos

1. No mundo normal, leia a placa, desça ao salão e confira o caminho de volta. Procure a criatura giratória com três pás e o arqueiro de junco.
2. Desvie dos disparos. Confira o empurrão, o veneno e o salto do disco. Ataque com espada e compare a maça no chão e caindo de uma plataforma.
3. Salve durante o combate e reabra. Inimigos ainda vivos voltam à fila. Termine as ondas e confira a entrega de pão e chave. O teste automatizado avança os 36.000 ticks de recarga.
4. Use uma chave incompatível, depois a correta. Salve e reabra. Tente o segundo saque com a chave extra e confira se ela permanece no inventário.
5. No mundo Eclipse, procure ombreiras, chuva de lentidão e o núcleo do cofre azul. Use os slots 7 a 9 para experimentar porta, lâmpada e cera.

## Contratos e limites

- Uma posição candidata por região de 16 × 16 chunks, deslocada pelo hash de estruturas. A obra cabe em um chunk. A geração antecede a luz inicial. O desenho compacto varia com posição, cota, espelhamento, pilares e pátina.
- A matriz reconhece o jogador local pelo volume da câmara. A API aceita IDs distintos para testar escala e saque. A partida offline usa ID 1. Só mortes confirmadas dão crédito. O save registra pendências, participantes, presságio, recarga e saques por jogador, sem gravar projéteis ou a pose de cada inimigo. A recarga avança pelo relógio de jogo do Overworld em sobrevivência.
- A arma usa o registro de ferramentas e o sistema de encantamentos. Os seis campos antigos mantêm seus 24 bits. Densidade, Ruptura e Ventania usam 3, 3 e 2 bits superiores. Ruptura atua sobre a armadura física que o jogo modela.
- O cobre usa quatro estágios e um bit de cera. As lâmpadas alternam na subida de sinal. As portas e os alçapões usam folhas simples, de orientação fixa. A oxidação automática cobre os quatro pilares do salão. Não há simulação de envelhecimento universal.
- Os modelos são originais e usam o atlas procedural. A locomoção e os sons ainda vêm dos perfis de aranha e zumbi. Os projéteis de sala usam partículas, trajetória linear e colisão local. O Eclipse reforça vida e aparência e lança lentidão, sem um inventário de equipamentos.
- Ainda faltam múltiplas plantas interligadas, integração no menu assinado de prévias, áudio próprio, vínculo dos recursos externos, tabelas ponderadas de recompensa e os quatro efeitos novos de alquimia. O registro atual de efeitos não possui os gatilhos necessários de dano e morte para esses efeitos. Testar em hardware real antes de promover.

## Vigília • cavalos mortos-vivos

Base da main em `c1a911cecaddf2100b9d3c090b7474e89445091d`. Branch `astra/cavalo-esqueleto-zumbi-visual`. Revisão visual pendente do David.

![Esqueleto acima e zumbi abaixo. Base, sem sela, passo, galope e empinada](docs/vigilia.jpg)

### Implementação

- Renderização em `src/render/vigilia` com 20 partes por modelo, cascos compartilhados, sela removível, instâncias por parte e nível, mandíbula, orelhas, cauda, passo, trote, suspensão estendida e empinada. O cavalo existente usa outra divisão de juntas. Adaptei o movimento aos pivôs dos anexos.
- Os JSONs descrevem poses, paletas e orçamentos sem listar a ocupação voxel a voxel. Reconstruí as superfícies proceduralmente e ajustei a densidade da variação de tom para os totais de perto. A igualdade das contagens não garante identidade visual. Sem dependência de arquivos externos em execução.
- Montaria, equipamento e salto usam a frota do jogo. Sem alimento, reprodução ou armadura de cavalo. Em HOR1/HOR2, 32 (Bone), 34 (Trap) e 35 (Guard) → Cavalo-esqueleto. 33 (Rot) → Cavalo-zumbi. O registro comum mantém os bits anteriores.
- Em tempestades, adotei um limiar de 5% por raio e verificações de terreno. Aproximar-se a menos de 10 blocos ativa a armadilha uma vez, com até três acompanhantes se houver espaço. Os esqueletos de capacete usam a IA de arco existente. As montarias ficam paradas durante a guarda e são liberadas já domadas após a morte do cavaleiro. A recarga restaura a guarda, sem preservar vida parcial ou intervalo de tiro do arqueiro. O zumbi está disponível no mundo de teste, sem novo spawn natural.

### Triângulos por instância

| Modelo | 1/32 | 1/16 | 1/8 |
|---|---:|---:|---:|
| Esqueleto selado | 15.964 | 2.174 | 770 |
| Esqueleto sem sela | 12.836 | 2.032 | 656 |
| Zumbi selado | 22.676 | 2.428 | 1.032 |
| Zumbi sem sela | 19.496 | 2.256 | 898 |

Ao afastar, as trocas ocorrem em 11 e 21 blocos. Ao voltar, abaixo de 20 e 10. Descarte após 64.

### Medição gráfica

Vulkan llvmpipe em CPU, 768 × 480, terreno de seed 20261212, câmera a 23 blocos do centro. Um esqueleto no cenário individual e divisão igual nos demais, com e sem sela. Cada célula traz FPS / ms médios por quadro. Três execuções com 10 quadros de aquecimento e 20 medidos cada, aguardando a conclusão do render por quadro.

| Cavalos | Rodada 1 | Rodada 2 | Rodada 3 | Pior quadro (ms) |
|---:|---:|---:|---:|---:|
| 1 | 263,31 / 3,798 | 225,15 / 4,442 | 196,98 / 5,077 | 7,550 |
| 10 | 136,49 / 7,326 | 118,58 / 8,433 | 126,79 / 7,887 | 15,246 |
| 50 | 48,47 / 20,633 | 39,88 / 25,074 | 49,76 / 20,096 | 36,893 |

Com 10 e 50, todas as rodadas ficaram abaixo de 180 FPS. O ensaio fora da tela mede a cena gráfica isolada. Falta medir o jogo completo na GTX 1650.

### Validação

- `cargo test --locked --no-default-features --features main-consolidada --lib -- --test-threads=3` — 1.554 aprovados, 0 falhas, 93 ignorados. Inclui contagens, histerese, cascos, suspensão, sela, ativação e recarga sem segundo raio. O teste simula a notificação de morte para verificar a liberação.
- `cargo test --locked --features visual-cavalo-astra --lib -- vigilia --nocapture` — 2 aprovados, 1 ignorado. Executei o teste gráfico ignorado separadamente para dez capturas e três medições.

### Roteiro manual

Copie `jogo/qa/vigilia/astra-vigilia` para a pasta mundos da versão consolidada desta branch. Preserve o nome para ativar as poses de demonstração. Abra Astra Vigilia em sobrevivência e evite a borda da plataforma.

1. Compare as colunas em X=2 e X=6. De Z=13 até Z=4 ficam base selada, passo sem sela, suspensão estendida e empinada.
2. Equipe a sela do inventário na segunda fileira. Monte com a mão vazia, dirija, carregue o salto, desmonte e confira a sela após salvar e reabrir.
3. Aproxime-se de X=11,5 e Z=4,5. Confira o raio e os quatro cavaleiros. Salve e reabra para confirmar que a armadilha não se repete. Derrote um arqueiro e monte. Use uma cópia limpa para repetir.

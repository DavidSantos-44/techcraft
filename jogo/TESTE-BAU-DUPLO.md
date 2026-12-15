# Baú duplo: teste em Sobrevivência

Abra **QA Baú duplo** no menu Jogar.

1. Abra os dois lados do baú grande, um por vez. Ambos mostram os mesmos
   **54 slots**, em seis linhas. A pedra e as tábuas ficam nas mesmas
   posições da tela. O baú à direita é separado e tem **27 slots**.
2. Na dupla, use Shift + clique para mover a pedra do inventário. Ela
   deve completar a pilha de pedra já guardada, sem duplicar. Teste
   também retirar uma pilha usando Shift + clique.
3. Deixe uma pilha em cada metade, feche o menu e quebre só um dos
   lados. Só os itens da metade quebrada caem. Abra o que sobrou: deve
   ter 27 slots e conservar a outra pilha. Salve, reabra e confira.
4. Reponha o lado quebrado com o baú da barra. Se estiver com a mesma
   face e junto à lateral, a dupla volta. Colocar um terceiro junto de
   uma dupla intacta não aumenta a capacidade.

Use só o mundo descartável. Baús antigos já encostados continuam
simples. A prévia grava novas poses com IDs 305–316 do mesmo baú;
não tente abrir o mundo editado por ela em uma build anterior.

Com a proteção de compatibilidade, o jogo grava **v23** apenas enquanto
algum chunk editado contém as poses dos IDs 305–316. Leitores anteriores
recusam esse arquivo em vez de esconder o baú. A primeira troca de
versão guarda a cópia anterior em `mundo.dvxl.vNN.bak` (sem sobrescrever
backup existente). Remover a última pose faz a próxima gravação voltar
à versão indicada pelas demais mecânicas e salvar um backup v23.

# QA: pulso do botão de pedra
Abra `Iniciar-teste-do-botao.cmd`. O atualizador está desligado.

Abra **QA Pulso do botao** no pacote isolado. Você nasce mirando o botão; a lâmpada está à direita, depois do pó.

1. Dê um clique direito. A lâmpada acende e apaga após cerca de 1 segundo.
2. Clique de novo e, antes desse segundo terminar, dê **só** mais um clique rápido. A lâmpada apaga no prazo do primeiro clique, sem reiniciar a contagem.
3. Quando apagar, clique outra vez. Começa um novo pulso normal.

O ensaio automatizado reabre o circuito e comprova que 20 tentativas a cada 50 ms não estendem o pulso; outro teste salva com 250 ms restantes e confirma que as tentativas não mudam o prazo restaurado. A medição é do TechCraft; a comparação visual na sua tela ainda é necessária.

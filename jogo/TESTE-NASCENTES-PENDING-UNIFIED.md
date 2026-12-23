# QA: fronteira regional Pending/Veto/Ready unificada

Somente `experimental-natural-springs`, App descartável sem updater. Base
certificada: produtor, cancelamento cooperativo, restauração SPR3 e cache RAM
de certificado (um slot, identidade e bytes íntegros). Não inclui otimização
worker-fast reprovada. Nenhuma instalação do canal no mundo comum.

A fixture usa piso e árvores controlados, não mede geração natural nem FPS.
O App começa com uma região residente e oito decisões Pending. Interação,
random tick e movimento empregam os três guardas no mesmo App. Revisão 1
resolve o norte como Veto irrevogável (não reclassificar Veto como Ready);
revisão 2 entrega leste e sul, anteriormente Pending. As duas recusas não
consomem pilha nem criam chunk; árvore permanece muda sem edição parcial;
movimento não invade a região ausente. Ao chegar, árvore produz 57 alterações
com blocos e luz idênticos ao controle residente, caminhada tem 10 passos
exatos e clique consome um item. Veto continua ausente.

O gate executa também os três guardas isolados, o cache de certificado,
cancelamento, restauração e controles normais. Isto não cobre todos os
escritores de mundo: veículos, teleporte, migração, conduítes e outras
mecânicas ainda exigem auditoria. Não habilitar geração comum.

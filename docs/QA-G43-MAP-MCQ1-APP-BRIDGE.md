# G43 MCQ1 App: carrier técnico atomizado

Base exata App `b33ba97dc589a6e3c76039b43ed30eea2df542e3` (dual verde). Otimização agrupada aplicada somente da delta palette `96bf1e4b` → `768805ef3ac514bbd256870c6313f2d4d70ec87b`; mesmos testes 14.322 pixels e 4 cohorts, sem alterar normal nem alegar FPS real.

## Scope e persistência

A sala headless anterior `qa-map-app` permanece incapaz de salvar. A sala distinta `qa-map-persist`, seed 434302, três blocos testemunhas, um único mundo, root e paths canônicos, é autorizada apenas no teste. Marcadores de root/mundo e hash do JAR sintético local são verificados antes do uso, abertura e gravação. O SHA do arquivo anterior é capturado e checado antes da gravação e imediatamente antes da substituição. App sem gfx; IDs 65000–65002 continuam test-only; 4200–4202 não são reservados/registrados.

O App real usa sua sequência normal de save (weather, recipe progress, outros extras nativos). A projeção separa somente os componentes de mapa em inventário, offhand, baús e drops. Nenhuma pilha original é trocada por placeholder; os drops comuns são arquivados e o jogador/baús projetados entram no escritor DVXL existente. As claims ficam juntas com MPC2 no MCQ1, com SHA/CRC, lista de chaves e rows canônicos. A escrita do envelope substitui o único arquivo atomizado; nenhum DVXL intermediário é publicado. O snapshot vivo é comparado antes do write, inclusive bits físicos de drops. A abertura via menu/hook autorizado restaura SaveGame nativo e o MapStore/drop vector em conjunto. Não há mudança no leitor ordinário.

Teste: mapa criado na mão principal, secundária, transferido por clique real em baú, outro dropado por Q; drop comum também salvo. Dois App novos reabrem, movem o mapa do baú sem clone e preservam todas as identidades/raster/itens. Nova alocação após reopen usa ID distinto. Arquivo marcado, source/hash, stale/temp, item vazio sem componente e componente em armadura não suportados recusam sem alterar bytes anteriores.

## Limites intencionais

MCQ1 continua somente `cfg(test)`, envelope de integridade, não assinatura criptográfica/anti-cheat. O filtro conservador de bytes dos IDs de fixture pode recusar colisão incidental e serve apenas a estes testes. Não existe JAR real validado, registry de produção, launcher/hash dedicado, renderer especial, associação dos IDs reais, mapa vazio persistido como item de produção, claims em outros contêineres/dimensões, nem pacote. A sala headless certifica apenas o fluxo especificado; produção exige validação estrutural de todos os portadores, catálogo e arte local do perfil completo antes de qualquer entrega jogável.

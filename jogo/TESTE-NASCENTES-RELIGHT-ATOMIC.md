# S8 — candidatos descartados, não integrar

Duas variantes test-only, default0 intacto. Modo1 calcula phase2 em rascunhos e publica o grupo apenas ao completar (descarta pending em invalidação). Modo2 também revoga rascunhos quando o próprio fluido muda classe luminosa. Nenhum altera ações, ticks ou solver da água. Teste compara luz total de 361 chunks agendas fixas 1/32 após backlog vazio, mesma história e superfície, canonical full relight, P50/P95 por chamada e payload de drafts. Controle glowstone/areia com invalidação de rascunho antigo passa.

**Resultado CPU VM: nenhum candidato aceito.**
- Baseline: 319 células divergentes entre agendas, P95 462,806/4415,145 us (1/32), bytes pico 17.432.576/3.932.160.
- Atomic1: 319 divergências persistem, P95 235,969/4461,425 us, 19.005.440/4.194.304 B.
- Atomic+invalidação2: 403 divergências, P95 351,211/4392,212 us, 19.267.584/4.194.304 B; 597 invalidações em units1 (baseline 180), ticks 2205 vs1946.
- Glowstone/areia sem ressurreição e resultado igual ao relight síncrono em todos os 3 modos. História e blocos iguais.

SPRING_LIGHT_CANDIDATE_DIAGNOSTIC_OK accepted=0. Não promover, não relaxar prova S6, não ativar App/normal, não confundir medidas CPU com FPS. Próxima hipótese independente: rascunhos intrínsecos por chunk e finalização canônica local sem depender de agrupamento.

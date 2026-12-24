# QA Fio sem relight

Abra somente **QA Fio sem relight**. No extremo norte (alavanca X4/Z3), o repetidor liga o pó e a lâmpada através da pedra. Ligue e desligue algumas vezes: o pó precisa manter a mudança de cor, e a lâmpada deve alternar sem permanecer acesa. Ao desligar, a luz âmbar da glowstone ao lado (X7/Z2, mesmo chunk) deve permanecer até você quebrá-la.

Para o cenário de recuo, ligue o circuito, desligue e quebre a glowstone enquanto o sinal cai (o teste automatizado agenda a quebra no tick seguinte). Depois da quebra não deve sobrar luz fantasma. Se for difícil coincidir o tempo manualmente, verificar separadamente que a lâmpada e a glowstone apagam normalmente já ajuda; o teste binário cobre a sobreposição exata. A iluminação do céu não vai desaparecer.

A cena também contém os controles fraco, vidro e duas pedras nas alavancas seguintes (Z6/9/12). Não usa saves pessoais nem mede FPS.

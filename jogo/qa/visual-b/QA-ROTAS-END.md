# Verificação da chegada ao navio do End

Com um catálogo sintético gerado localmente, na raiz do repositório:

```sh
python jogo/qa/visual-b/cria-catalogo-navio-sintetico.py /tmp/techcraft-navio.jar
cargo test --locked --manifest-path jogo/Cargo.toml --example dot_verifica_navio_normal
cargo run --locked --release --manifest-path jogo/Cargo.toml --example dot_verifica_navio_normal -- /tmp/techcraft-navio.jar 81 24
```

A execução só passa quando **cada seed solicitada** tem plano válido e
chegada segura nos dois sentidos do portal. `END_PLAN_OK` isolado não
comprova a chegada. `END_AUDIT_INCOMPLETE` mostra quantos planos e chegadas
foram confirmados e faz o processo falhar; confira a seed em
`END_GATEWAY_UNSAFE` ou `END_KEEP_LEGACY`. A primeira seed planejada
também testa reabertura, compatibilidade com saves legados e retirada
única do élitro num save descartável.

A distância registrada é horizontal até a moldura. Ela não comprova
que existe um caminho a pé entre ilhas. O catálogo sintético não valida
a aparência com os recursos da instalação local. Este teste não ativa a
geração experimental em mundos comuns.

# Verificação da chegada ao navio do End

Com um catálogo sintético gerado localmente, na raiz do repositório:

```sh
python jogo/qa/visual-b/cria-catalogo-navio-sintetico.py /tmp/techcraft-navio.jar
cargo test --locked --manifest-path jogo/Cargo.toml --example dot_verifica_navio_normal
cargo run --locked --release --manifest-path jogo/Cargo.toml --example dot_verifica_navio_normal -- /tmp/techcraft-navio.jar 81 24 --menu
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

A opção `--menu` executa a seleção usada ao criar um mundo experimental:
se um candidato não passa nos portais, tenta as outras ilhas antes de
manter o mundo legado. A execução confere novamente a distância usando
o plano escolhido. Sem essa opção, a seleção da bancada testa a rota
interna antes de auditar o portal separadamente.

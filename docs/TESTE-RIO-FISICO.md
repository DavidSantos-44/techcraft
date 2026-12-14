# Ensaio isolado de mecânica do rio (#12)

Esta frente compara o escoamento do rio gerado e sua reação a edições.
Não altera shader, malha ou arquivos de terceiros. Não atesta paridade
com Minecraft Java nem 180 FPS.

## Executar localmente

Em uma pasta separada da instalação e usando apenas um mundo descartável:

```powershell
cd jogo
$env:TECHCRAFT_RIO_LAB = '1'
cargo run --locked --release --features render,river-lab
```

As duas chaves são necessárias: uma build com `river-lab` e
`TECHCRAFT_RIO_LAB=1`. Sem qualquer uma delas, o gerador de rios padrão
continua ativo. O modo usa `mundos-rio-lab/` (fallback:
`mundo-rio-lab.dvxl`), ignora a migração do mundo antigo e não dispara
o atualizador. Configurações de vídeo/áudio ainda pertencem à pasta do
executável; por isso use uma pasta separada. Não copie um save normal
para essa pasta. Para desligar no terminal: `Remove-Item Env:TECHCRAFT_RIO_LAB`.

## Checagens

```sh
cd jogo
cargo test --offline --locked --release --features river-lab --lib \
  --test dot_agua_geracao --test dot_agua_rio_edicao \
  --test dot_agua_rio_fronteira --test dot_agua_rio_modo \
  -- --nocapture --test-threads=1
```

- O teste de modo compara a geração direta, síncrona e pelo worker
  com e sem a chave. A superfície do rio deve distinguir os dois modos.
- O teste de fronteira força um vizinho a descarregar enquanto a água
  está ativa. Não escrever no chunk ausente; conservar a corrente junto
  da fronteira enquanto seu aporte está desconhecido; reavaliar ao
  carregar. Se o aporte foi mesmo removido, a corrente seca.
- No caso real, reproduzir na seed `15519864123447623592`, perto de
  X=-359/Z=-333, usando o preset Bonito. Comparar a mesma câmera e o mesmo
  movimento com e sem edição, registrando custo de frame, pior frame,
  chuva/horário, raio e estado do F3. O gerador e a física do fluido não
  dispensam medição do render e do streaming.

Limites conhecidos: orla de mar, lago e delta não é substituída pelo
solver. A água pode molhar terreno fora do canal em reação a uma edição,
se houver caminho físico. Enquanto o vizinho não carregar, a fronteira
pode adiar uma alteração; tem orçamento de 16 consultas por tick e limite
de 1.024 fronteiras pendentes. Teste de saturação desse limite e paridade
Java permanecem fora da comprovação aqui.

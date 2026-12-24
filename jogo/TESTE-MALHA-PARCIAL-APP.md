# Malha parcial no App — candidato independente

Base Geral12. Compilar com `--features render,audio,experimental-mesh-sections-app`
e habilitar explicitamente `TECHCRAFT_MALHA_PARCIAL=1`. Sem os dois
controles, permanece o worker/upload antigo. Não é lançamento, alteração
de visual, de preset, de mundo salvo ou de atualizador.

## Identidade e limites

- Reusa `OwnedSectionBase`, `MeshPublicationProbe` e o mesmo pool real.
  O resultado antigo mantém seu formato; o parcial usa a mesma fila
  de resultados, o mesmo teto de trabalhos e orçamento. A espera de
  upload conta também no teto para não acumular snapshots retidos.
- A época e sequência são as do App. A residência é a primeira
  sequência do chunk após entrada; a remoção apaga base. A troca
  de dimensão limpa identidades. Reconstruir dispositivo invalida
  todos os pendentes e pede Full, sem misturar versões.
- Igualdade de IDs/luz/resumos, metadados, registro e modelos sem
  hash aproximado; a conectividade sempre é recalculada. Sombras
  e listas de desenho são invalidadas exatamente como no Full.
- Staging GPU transacional: validar índices, enviar somente seções
  alteradas, fechar escopos Validation/OOM antes de substituir qualquer
  buffer. Seção alterada vazia remove o buffer antigo. Falha de delta
  invalida a base e pede Full. Falha persistente do Full (ex.: VRAM
  insuficiente) conserva o conjunto anterior e não gira retry em loop;
  nova edição ou recriação volta a pedir Full. O callback de perda
  de dispositivo impede confirmação; a aplicação não ganha aqui um
  sistema novo de reconstrução automática de dispositivo.
- Cache confirmado de até 16 snapshots (16 × 18×18×256 × 4 bytes
  de IDs e luz = 5.0625 MiB brutos, mais metadados; trabalhos/ready
  limitados pelo preset). Não guarda malhas CPU antigas. Registro e
  modelos compartilhados por Arc, sem duplicar por pedido.

## Gates

1. App real: edição esparsa apaga opaco e água; cancelamento em voo,
   falha transacional, retry Full, recriação e ida/volta de residência
   e dimensão. Oráculo completo de bytes CPU + conectividade. A fila
   ready+voo para ao atingir o teto; 21 chunks demonstram evicção do
   cache de 16 bases e retorno obrigatório ao Full mesmo com GPU antiga.
2. GPU offscreen: mesmas funções de App e staging do renderer, com
   leitura de buffers reais; identidade de uma seção não tocada,
   erro real de validação e rollback. WGPU software não é GPU Acer.
3. A/B release no mesmo terreno, 13 rodadas (12 edições esparsas),
   ordem alternada. Compara bytes e conexões em cada rodada. Tempo CPU
   de captura/submissão, worker com conectividade e guard/packing de
   upload; mede o conjunto, inclusive a primeira malha fria. O proxy
   não mede criação de buffer/driver GPU, render de frame ou FPS.
   Não ativar por padrão só porque o microbenchmark melhorou: terreno
   amplo/streaming frio pode não se beneficiar. Sem qualidade reduzida.

## Roteiro para o Acer (uma opção no próximo pacote geral, não nova prévia)

O auxiliar `qa/visual-b/Jogar-Malha-AB.ps1` recebe a mesma exe do pacote,
o preparador `dot_qa_malha_ab` e o JAR local já resolvido pelo lançador.
Ele prepara **uma** cena seed 7, copia o save byte a byte antes de abrir
e cria duas raízes novas A/B dentro de `malha-ab-<GUID>`. Recusa exe
fora do pacote, caminhos não reais, arquivos divergentes e resultados
parciais. Atualizador off, não abre nem altera QA/pessoal existentes.
Apenas A desliga a malha e B liga; mesmo binário e hash local Java.
A ordem pode ser invertida com `-PrimeiroB` para repetir depois.

No jogo: **aguarde o F3 aberto e as 12 edições automáticas sem mover
a câmera, mudar resolução ou mexer no inventário**. A cena é pacífica,
dia e céu limpo fixos, Bonito raio 6/sombra 1280. O alvo é vidro sobre
o bloco dourado, a mesma coordenada F3 indicada no relatório: 6 coloca/
retira (12 edições), posição/câmera idênticas, entre elas só depois de
streaming, luz, fila e uploads assentarem. Usa `set_block`/relight e
`queue_affected` reais sem som/drop/entrada humana variável.

Quando o título disser "Medição malha pronta", capture F3 se quiser
comparar visual; feche A e o auxiliar abre B. Após B, ele informa uma
única pasta com `identidade.txt`, `A/resultado-malha.txt` e
`B/resultado-malha.txt`. A/B só é comparável se as duas amostras têm
12 edições, bloco final ar, mesmo modo de apresentação, resolução e
contadores iniciais da cena.

Os relatórios guardam cada seq confirmada no GPU: captura, worker,
tempo CPU/driver da criação/guarda e bytes/seções enviadas do chunk
alvo; tempo desde edição/relight, filas e desenho até um quadro após
assentar, picos e intervalos >5,556 ms nessa janela. O F3 é visual,
não use só o FPS médio do F3 para avaliar remesh. Apresentação pode
limitar o FPS; nenhum campo é timestamp de GPU. Se o teste abortar
(movimento, UI/foco, raiz errada, fila não assenta), não se inventa
medida: use o modo do lançador novamente, que cria novo par.

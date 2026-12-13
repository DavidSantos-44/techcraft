# Revisão GPT da hidrografia — resumo do Muse (2026-12-13)

Fonte: conversa compartilhada pelo David (Tarefa 1 do pacote-gpt.md).
Resumo em palavras próprias, para uso na v8.

## Crítica central
Traçar rio sobre terreno pronto com regras locais gera rio bonito mas
incoerente em escala regional. Drenagem tem que nascer primeiro e
condicionar o relevo; voxelizar por último.

## Aproveitar na v8
- Arquitetura hierárquica: macrogeografia (bacias e destinos conhecidos
  por construção) → rede hidrográfica regional em grade de 16 m
  (Priority-Flood com saídas prescritas, depressões com cota de
  extravasamento, acumulação de área contribuinte) → geometria do canal
  em 1–4 m → chunk voxel. Dependência só de cima para baixo; geração
  regional assíncrona e antecipada, nunca no caminho do frame.
- Aciclicidade por chave de drenagem lexicográfica inteira (potencial
  estritamente decrescente), não por float.
- Vazão vem de área contribuinte × precipitação efetiva; largura e
  profundidade por relações empíricas (W≈4,5·√Q; D≈0,45·Q^0,35) com
  Manning como validação aproximada.
- Perfil longitudinal contínuo/ponto fixo separado do leito voxel;
  superfície da água fracionária (rio de planície desce 1 m a cada km —
  bloco inteiro gera degrau artificial). Direção da corrente como
  metadado.
- Meandro com curvatura controlada: comprimento de onda 8–14× largura,
  raio 2–4× largura, amplitude limitada ao corredor do vale, margem
  externa erode / interna deposita.
- Orçamento de escavação no roteamento (rio não corta montanha inteira;
  cânion é processo próprio). Delta só com planície costeira baixa,
  plataforma rasa e aporte sedimentar. Foz ancorada no nível do mar.
- Cachoeira só com ruptura de perfil + vertedouro + corredor de queda +
  poço receptor; classes por altura (<2 m corredeira, 2–5 cascata,
  >5 queda); lâmina própria animada afinando na queda, poço
  ≈clamp(0,15H,1,8), spray com orçamento global de partículas.
- Litologia simples (resistência por tipo de rocha) explicando cânion,
  cachoeira e vale largo; erosão stream-power simplificada em baixa
  resolução; sedimento em 3 classes (finos/areia/cascalho).
- Testes de propriedade: zero ciclo, zero órfão, água nunca sobe,
  independência de ordem de geração/paralelismo/descarte de cache,
  conservação de vazão, terrenos sintéticos problemáticos (plano,
  depressão fechada, falésia no oceano, confluência na fronteira).

## Adaptar / adiar
- Escala vertical: aceitar geografia comprimida em 256 de altura nesta
  etapa (seções esparsas 16³ é o caminho se um dia aumentar).
- Lapso térmico real é fraco demais na nossa altura: comprimir o
  gradiente artificialmente para ter neve em pico.
- Rios gigantes exigem bacias gigantes: calibrar vazões ao tamanho real
  das nossas bacias, sem prometer rio amazônico.
- Sazonalidade, água subterrânea 2D, rios intermitentes: camada
  posterior, depois da topologia provada.

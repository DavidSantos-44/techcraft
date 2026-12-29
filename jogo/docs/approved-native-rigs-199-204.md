# Candidata isolada de apresentação #199/#201/#203/#204
Base exata: `c1a911cecaddf2100b9d3c090b7474e89445091d`. Sem alteração em main, pacote, save, mundo, arquivos de textura, áudio, colisão, IA, formato de arquivo ou opções padrão. A feature opt-in `visual-approved-native-rigs` só depende de `render`; o caminho da lhama é compilado apenas junto da feature **já existente** `qa-aldeia`. Nenhuma dependência faz a feature ativar gameplay. `main-consolidada` e `default` permanecem idênticos.

Rig (geometria, shader, GPU, paletas privadas procedurais e benchmark) vem dos commits aprovados por David em 29/12: Serra 760cd4e7; Felpa 5cb8022c; Bambu c2214d64; Duna 60cb04b3. As quatro cascas `mod.rs` são **adaptações**, não os originais de tela.

- Lhama: corpo real de aldeia, força, cor, baú, posição, orientação; animação a partir do deslocamento observado, contato de cuspe real existente sem alterar dano/partículas. Sem idade ou dono inventado. A lista não tem ID persistente; histórico visual descartado em cada mutação real da lista e diante de continuidade ambígua (troca de assinatura/aparência, distância, ou dois corpos indistinguíveis próximos). Teste remove+adiciona antes do próximo desenho, troca de ordem e vizinhos indistinguíveis.
- Gato: corpo preto nativo existente (não todas as pelagens/estados da galeria do draft). A arena assinada separada e seu requisito de atlas Java local ficam exatamente intactos.
- Panda: fenótipo, idade, sentar, rolar e bambu segurado reais. Sem pose dormindo/espirro sintéticos, sem forçar estação, sem nova fuga de tempestade.
- Camelo: idade, sela, sentar, dash e movimento existentes. Sem passageiro extra, sem novo campo, sem tag ALG1.
- Sem galeria, corpos por alias, novas simulações ou arquivos binários de demonstração. O modelo anterior fica disponível quando a GPU ou o rig específico não admite o corpo. Nenhuma revisão visual dos adapters foi ainda feita no Acer.

Provas: fonte e conjunto de caminhos estritos; modo feature desligada e ligada; teste de admissão de corpos nativos, limite de rig inteiro, distância, identidade u64, snapshot; App com Gfx real, leitura de pixels da attachment da GPU, sem duplicação de malha/fallback no mesmo App; save nativo/cold real e menu; leitor desligado reproduz a carga sem escrever. Primeiro frame do binário com assets Java desligados. Nenhum número de CI representa FPS do Acer.

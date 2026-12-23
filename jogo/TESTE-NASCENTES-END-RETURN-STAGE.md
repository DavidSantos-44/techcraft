# QA: estágio transacional antes do retorno do End

Segundo recorte, sem instalar rota de eventos no App. A admissão inclui um
halo horizontal de uma célula, pois `World::own_collision_boxes` consulta
os vizinhos para a caixa de cerca e muro. Continua limitada a quatro
chunks. Teste adicional: corpo na borda interna de chunk, mas halo ausente,
permanece Pending.

Fixture em `cfg(test)`: estágio com identidade completa (world, seed,
perfil, receita), epoch e spawn bitwise, revisão contígua, Arc dos Ready
já certificados e somente do footprint+halo. Rejeita identidade de outro
mundo com mesma seed, epoch antigo, spawn alterado, duplicata, salto de
revisão, snapshot estrangeiro e substituição de chunk Ready. Veto de região
ainda ausente torna o estágio terminal e descarta a coorte. Nenhum chunk é
inserido até toda a região estar disponível; arquivo/codec anterior
permanece idêntico ao abortar ou encontrar destino bloqueado.

O overlay usa a colisão real de World com chunks residentes prioritários
e cópias da coorte. Não usa nem copia luz do overlay. Commit da bancada
é uma operação síncrona sem concorrência; insere somente os ausentes via
insert_generated_chunk, em ordem estável. Edição residente vence, blocos
e luz finais são idênticos ao controle. Não prova geração natural nem
performance de frame; não instala produtor no mundo inativo.

Restam: roteamento dos tickets Spring da dimensão End para sessão inativa
correta, cancelamento conectado à entrada/saída do portal e save/reopen,
persistência de associação do perfil, publicação/certificação do destino
fora do frame e orçamento de relight sem commit parcial. Um save não
serializa este estágio efêmero. Não ativar mundos comuns.

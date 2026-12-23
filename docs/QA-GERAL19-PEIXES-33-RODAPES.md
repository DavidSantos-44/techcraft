# Geral19 + V94/V96: integração isolada

Base imutável da bancada: `801f7f0d6b8b7787c8b1e0ff7d763f954b49e8c8`. Aplica só os deltas de V94 (`4c613daa2b4b7344f21758d98acfbd15234c4c57`) e V96 (`eeadc31dd4e433e83449baf6dd8ce82f717e6dfc`). Nenhum V83/V92/Geral20, nota, bruxa ou outro ramo foi integrado. Não altera base publicada, atualizador, solver de água ou saves pessoais. Nenhum pacote.

As duas camadas novas ficam **após** o último tile do cacau/biscoito, sem renumerar as camadas da Geral19: 744/745 sem jukebox experimental, 765/766 com jukebox. O teste compara todos os bytes do atlas procedural antigo de checkout independente à prefixação do candidato, nas duas configurações, sem carregar recursos originais do usuário.

O teste que já exercitava 31 rodapés recebe a mesma V94 e V96 por fora: AVN69 fica acima de V96→V94→V84→V80→V78→V70→V67→BAR1→cadeia nativa. Guarda dois peixes com espécie/nome/saúde, balde de bacalhau em inventário e barril, balde de salmão em máquina, e preserva os estados vivos de barril, jukebox, projétil e aldeões. Duas reaberturas reconstroem os bytes com AVN assinado; remover o envelope sem limpar os marcadores é recusado; retirar o estado V96 de verdade reproduz V94 e retirar V94 reproduz a Geral19 byte a byte.

Critérios anteriores de escudo mantêm o índice 15, captura de balde mantém índice 14 com o ID real. Geração natural de salmão continua desligada. Veja os limites de identidade/arte em QA-BALDE-PEIXE-V94.md e QA-SALMAO-V96.md. Resultado de teste automatizado não é aprovação visual nem FPS no Acer.

Comparação independente Linux na bancada:
- 744 layers / 12.189.696 bytes, SHA-256 base e prefixo `7eff0fc64b956913af7b37dfb17e0b02bef836ddbe6e8be0f7a4fc03e9e36e47`.
- 765 layers / 12.533.760 bytes, SHA-256 base e prefixo `f8e8a497cdd3e6a554a7a0aa176b3e00586525b70398cd686b10323417023c30`.
- `cmp` sem diferenças em ambas; o CI recalcula original/prefixo no próprio Windows, sem assumir identidade de ponto flutuante entre plataformas.
- Teste integrado Linux: `GENERAL_FISH_33_FOOTERS_OK advancement=69 species=96 bucket=94 breed=84 farm=80 flight=78 machine=70 jukebox=67 barrel=77 native=76 reopens=2 corrupt=1 stripped=2 removal=2 barrel_fish=1 exact=1`.

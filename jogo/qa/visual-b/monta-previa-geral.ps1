param(
    [Parameter(Mandatory=$true)][string]$OutputRoot,
    [Parameter(Mandatory=$true)][string]$EndFixture,
    [switch]$IncluirTravessia,
    [switch]$IncluirDuasNascentes,
    [switch]$IncluirGato,
    [switch]$IncluirCaverna,
    [switch]$IncluirEstacoes,
    [switch]$PreparadoresDebug,
    [string]$RedstoneStage,
    [string]$LavaStage
)
$ErrorActionPreference = 'Stop'
$geral11 = $IncluirEstacoes -and $IncluirCaverna -and $IncluirGato -and $IncluirDuasNascentes -and $IncluirTravessia -and $env:GITHUB_REF_NAME -ceq 'dot/previa-geral-11'
# A numerical preview revision opts into all previously certified scenes.
# Helper code receives booleans rather than duplicating branch lists.
$previewVersion=0
if($env:GITHUB_REF_NAME -cmatch '^dot/previa-geral-([0-9]+)$'){$previewVersion=[int]$Matches[1]}
$geral15 = $IncluirEstacoes -and $IncluirCaverna -and $IncluirGato -and $IncluirDuasNascentes -and $IncluirTravessia -and ($previewVersion -ge 15 -or $env:GITHUB_REF_NAME -cin @('dot/qa-geral15-malha-ab','dot/qa-geral16-pacote'))
$geral16 = $geral15 -and ($previewVersion -ge 16 -or $env:GITHUB_REF_NAME -ceq 'dot/qa-geral16-pacote')
$candidata16 = $geral16 -and $env:GITHUB_REF_NAME -ceq 'dot/qa-geral16-pacote'
$geral17 = $geral16 -and ($previewVersion -ge 17)
$geral18 = $geral17 -and ($previewVersion -ge 18)
$geral19 = $geral18 -and ($previewVersion -ge 19)
$geral20 = $geral19 -and ($previewVersion -ge 20)
$geral21 = $geral20 -and ($previewVersion -ge 21)
$geral22 = $geral21 -and ($previewVersion -ge 22)
$geral23 = $geral22 -and ($previewVersion -ge 23)
$geral24 = $geral23 -and ($previewVersion -ge 24)
$geral25 = $geral24 -and ($previewVersion -ge 25)
$geral26 = $geral25 -and ($previewVersion -ge 26)
if($LavaStage -and -not $geral26){throw "V113 exige Geral26+ explícita."}
if($geral26 -and -not $LavaStage){throw "Falta o stage V113 do grupo Geral26."}
$candidataMalha = $geral15 -and $env:GITHUB_REF_NAME -ceq 'dot/qa-geral15-malha-ab'
$candidataMundoNovo = $env:GITHUB_REF_NAME -cin @('dot/qa-geral-mundo-novo','dot/qa-geral-mundo-novo-estrito') -or $geral15
$candidataLivro = $env:GITHUB_REF_NAME -ceq 'dot/qa-geral-livro-bigorna' -or $candidataMundoNovo
if ((git rev-parse HEAD).Trim() -cne $env:GITHUB_SHA) { throw 'Fonte diferente do CI.' }
$build = 'jogo/target/release'
# Somente os preparadores gerados pelo mesmo checkout; o .exe final
# continua release. Ativar depois de provar hashes exatos dos mundos.
$examples = if ($PreparadoresDebug) { 'jogo/target/debug/examples' } else { "$build/examples" }
New-Item -ItemType Directory -Path $OutputRoot | Out-Null
$qa = Join-Path $OutputRoot 'qa-end-nativo'
& "$examples/dot_qa_quatro_texturas.exe" $qa --neve
if ($LASTEXITCODE -ne 0) { throw 'Mundos de texturas nao foram preparados.' }
$phantomStage = Join-Path $env:RUNNER_TEMP 'techcraft-phantom-montagem'
& "$build/examples/dot_qa_phantom.exe" '--natural' $phantomStage
if ($LASTEXITCODE -ne 0) { throw 'O mundo do phantom nao foi preparado.' }
Move-Item -LiteralPath (Join-Path $phantomStage 'mundos/qa-phantom-relogio') -Destination (Join-Path $qa 'mundos')
Remove-Item -LiteralPath $phantomStage -Recurse
$springStage = Join-Path $env:RUNNER_TEMP 'techcraft-nascente-montagem'
& "$examples/dot_sonda_nascente_subterranea.exe" '--world' $springStage
if ($LASTEXITCODE -ne 0) { throw 'O mundo da nascente nao foi preparado.' }
Move-Item -LiteralPath (Join-Path $springStage 'mundos/qa-nascente-subterranea') -Destination (Join-Path $qa 'mundos')
Remove-Item -LiteralPath $springStage -Recurse
$pairRel = 'qa-end-nativo/mundos/qa-duas-nascentes/mundo.dvxl'
if ($IncluirDuasNascentes) {
    $pairStage = Join-Path $env:RUNNER_TEMP 'techcraft-duas-nascentes-montagem'
    $built = @(& "$examples/dot_sonda_nascente_subterranea.exe" '--world-pair' $pairStage)
    $status = $LASTEXITCODE
    $built | Write-Output
    if ($status -ne 0 -or $built -cnotcontains 'SPRING_PAIR_VIEW_SCENE_OK seed=23 visible=8,7 writes=71 chunks=4 walk_ticks=23 reopen_ticks=1200') {
        throw 'A cena das duas nascentes nao foi preparada.'
    }
    Move-Item -LiteralPath (Join-Path $pairStage 'mundos/qa-duas-nascentes') -Destination (Join-Path $qa 'mundos')
    $pairHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot $pairRel)).Hash
}
$catRel = 'qa-end-nativo/mundos/qa-gato/mundo.dvxl'
if ($IncluirGato) {
    $catStage = Join-Path $env:RUNNER_TEMP 'techcraft-gato-montagem'
    $built = @(& "$examples/dot_qa_gato_arena.exe" $catStage)
    $status = $LASTEXITCODE
    $built | Write-Output
    if ($status -ne 0 -or $built -cnotcontains 'CAT_ARENA_BASIN_OK fishing_basin=1 rod=1') {
        throw 'A arena de pesca e gato nao foi preparada.'
    }
    Move-Item -LiteralPath (Join-Path $catStage 'mundos/qa-gato') -Destination (Join-Path $qa 'mundos')
    $catHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot $catRel)).Hash
    Remove-Item -LiteralPath $catStage -Recurse
}
$caveRel = 'qa-end-nativo/mundos/qa-caverna-profunda/mundo.dvxl'
if ($IncluirCaverna) {
    $caveStage = Join-Path $env:RUNNER_TEMP 'techcraft-caverna-montagem'
    $built = @(& "$examples/dot_qa_caverna_profunda.exe" $caveStage 7 '--survival')
    $status = $LASTEXITCODE
    $built | Write-Output
    if ($status -ne 0 -or $built -cnotcontains 'DEEP_CAVE_WALK_OK seed=7 x=-46 y=-38 z=18 cells=10 ticks=42 edited=0') {
        throw 'A caverna profunda não ficou pronta.'
    }
    Move-Item -LiteralPath (Join-Path $caveStage 'mundos/qa-caverna-profunda') -Destination (Join-Path $qa 'mundos')
    $caveHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot $caveRel)).Hash
    Remove-Item -LiteralPath $caveStage -Recurse
}
$stationsRel = 'qa-end-nativo/mundos/qa-recipientes-e-bigorna/mundo.dvxl'
$stationsMeta = 'qa-end-nativo/mundos/qa-recipientes-e-bigorna/meta.cfg'
if ($IncluirEstacoes) {
    $stationsStage = Join-Path $env:RUNNER_TEMP 'techcraft-estacoes-montagem'
    $built = @(& "$examples/dot_qa_estacoes.exe" $stationsStage)
    $status = $LASTEXITCODE
    $built | Write-Output
    $prepared = $built -cmatch '^CONTAINER_ROOM_OK seed=42081 stations=5 chunks=1 steps=[1-9][0-9]*$'
    if ($status -ne 0 -or -not $prepared) {
        throw 'A sala de estações não ficou pronta.'
    }
    Move-Item -LiteralPath (Join-Path $stationsStage 'mundos/qa-recipientes-e-bigorna') -Destination (Join-Path $qa 'mundos')
    $stationsHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot $stationsRel)).Hash
    $stationsMetaHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot $stationsMeta)).Hash
    Remove-Item -LiteralPath $stationsStage -Recurse
}
$newScenes = @('qa-lulas-e-tinta','qa-placas-escreviveis')
if ($geral16) { $newScenes += @('qa-abelhas-coleta-e-cria','qa-ovelhas-e-cores') }
if ($geral17) { $newScenes += @('qa-observador','qa-reposicao-diaria','qa-quadros-decorativos') }
$newSceneHashes = @{}
if ($geral15) {
    $preparers = @(
        @('dot_qa_lulas','qa-lulas-e-tinta','SQUID_PREPARE_OK ordinary=1 glowing=1 reopened=1 new_folder=1'),
        @('dot_qa_placas','qa-placas-escreviveis','SIGN_PREPARE_OK standing=1 wall=1 both_sides=1 reopened=1')
    )
    if ($geral16) {
        $preparers += ,@('dot_qa_abelhas_geral','qa-abelhas-coleta-e-cria','GENERAL_BEES_PREPARE_OK full=2 empty=1 adults=2 flowers=8 reopened=1')
        $preparers += ,@('dot_qa_ovelhas_cores','qa-ovelhas-e-cores','GENERAL_SHEEP_PREPARE_OK adults=3 colors=3 dyes=16 gate_pass=1 reopened=1 source_unchanged=1')
    }
    if ($geral17) {
        $preparers += ,@('dot_qa_observador','qa-observador','OBSERVER_PREPARE_OK horizontal=1 vertical=1 brewing=1 unloaded=0 reopened=1')
        $preparers += ,@('dot_qa_restock_dia','qa-reposicao-diaria','RESTOCK_PREPARE_OK villagers=2 counts=1,2 bed=1 reopened=1')
        $preparers += ,@('dot_qa_quadros','qa-quadros-decorativos','PAINTING_QA_PREPARE_OK walls=3 item=8 local_art=runtime reopened=1')
    }
    foreach ($prep in $preparers) {
        $stage = Join-Path $env:RUNNER_TEMP ("techcraft-" + $prep[1] + "-montagem")
        $built = @(& "$examples/$($prep[0]).exe" $stage)
        $status = $LASTEXITCODE
        $built | Write-Output
        if ($status -ne 0 -or $built -cnotcontains $prep[2]) {throw "Cena faltando: $($prep[1])"}
        Move-Item -LiteralPath (Join-Path $stage ("mundos/" + $prep[1])) -Destination (Join-Path $qa 'mundos')
        foreach ($f in @('mundo.dvxl','meta.cfg')) {
            $rel = "qa-end-nativo/mundos/$($prep[1])/$f"
            $newSceneHashes[$rel] = (Get-FileHash -LiteralPath (Join-Path $OutputRoot $rel)).Hash
        }
        Remove-Item -LiteralPath $stage -Recurse
    }
}
if ($geral18) {
    . (Join-Path $PSScriptRoot 'prepare-geral18-scenes.ps1')
    $g18 = Add-Geral18Scenes $qa $examples $env:RUNNER_TEMP -Ampliada:$geral19
    if($g18.Worlds.Count -ne 16 -or $g18.Hashes.Count -ne 34){throw 'Lista Geral18 inesperada'}
    $newScenes += $g18.Worlds
    foreach($r in $g18.Hashes.Keys){$newSceneHashes["qa-end-nativo/$r"]=$g18.Hashes[$r]}
}
if ($geral19) {
    if(-not $g18.MachineScene19 -or -not $g18.Arena19){throw 'Cenas ampliadas não certificadas no preparo.'}
    Write-Output 'GENERAL19_MACHINE_PREPARE_OK stations=6 wheat=1 water=1 sheep=1 paper=1 helmet=1 elytra=1 reopened=1'
    Write-Output 'ADVANCEMENT_ARENA_PREPARE_OK worlds=1 cows=2 wolf=1 cod=1 chest=3 potion=1 walk=1 portal_unchanged=1 reopened=1 source_unchanged=1'
    . (Join-Path $PSScriptRoot 'prepare-geral19-scenes.ps1')
    $g19 = Add-Geral19Scenes $qa $examples $env:RUNNER_TEMP
    if ($g19.Worlds.Count -ne 2 -or $g19.Hashes.Count -ne 4) { throw 'Lista Geral19 inesperada' }
    $newScenes += $g19.Worlds
    foreach ($r in $g19.Hashes.Keys) { $newSceneHashes["qa-end-nativo/$r"]=$g19.Hashes[$r] }
}
if ($geral20) {
    . (Join-Path $PSScriptRoot 'prepare-geral20-scenes.ps1')
    $g20 = Add-Geral20Scenes $qa $examples $env:RUNNER_TEMP
    if ($g20.Worlds.Count -ne 7 -or $g20.Hashes.Count -ne 14) { throw 'Lista Geral20 inesperada' }
    $newScenes += $g20.Worlds
    foreach ($r in $g20.Hashes.Keys) { $newSceneHashes["qa-end-nativo/$r"]=$g20.Hashes[$r] }
}
if ($geral21) {
    . (Join-Path $PSScriptRoot 'prepare-geral21-scenes.ps1')
    $g21 = Add-Geral21Scenes $qa $examples $env:RUNNER_TEMP
    if ($g21.Worlds.Count -ne 6 -or $g21.Hashes.Count -ne 12) { throw 'Lista Geral21 inesperada' }
    $newScenes += $g21.Worlds
    foreach ($r in $g21.Hashes.Keys) { $newSceneHashes["qa-end-nativo/$r"]=$g21.Hashes[$r] }
}
if ($geral22) {
    . (Join-Path $PSScriptRoot 'prepare-geral22-scenes.ps1')
    $g22 = Add-Geral22Scenes $qa $examples $env:RUNNER_TEMP
    if ($g22.Worlds.Count -ne 3 -or $g22.Hashes.Count -ne 6) { throw 'Lista Geral22 inesperada' }
    $newScenes += $g22.Worlds
    foreach ($r in $g22.Hashes.Keys) { $newSceneHashes["qa-end-nativo/$r"]=$g22.Hashes[$r] }
}
if ($geral23) {
    . (Join-Path $PSScriptRoot 'prepare-geral23-scenes.ps1')
    $g23=Add-Geral23Scenes $qa $examples $env:RUNNER_TEMP
    if($g23.Worlds.Count -ne 2 -or $g23.Hashes.Count -ne 6){throw 'Lista Geral23 inesperada'}
    $newScenes += $g23.Worlds
    foreach($r in $g23.Hashes.Keys){$newSceneHashes["qa-end-nativo/$r"]=$g23.Hashes[$r]}
}
if($geral25){
    if(-not $RedstoneStage){throw 'Falta cena V111 certificada por teste.'}
    . (Join-Path $PSScriptRoot 'prepare-geral25-scenes.ps1')
    $g25=Add-Geral25Scenes $qa $examples $env:RUNNER_TEMP $RedstoneStage
    if($g25.Worlds.Count -ne 2 -or $g25.Hashes.Count -ne 7){throw 'Lista Geral25 inesperada'}
    $newScenes += $g25.Worlds
    foreach($r in $g25.Hashes.Keys){$newSceneHashes["qa-end-nativo/$r"]=$g25.Hashes[$r]}
}
if($geral26){
    . (Join-Path $PSScriptRoot 'prepare-geral26-scenes.ps1')
    $g26=Add-Geral26Scenes $qa $LavaStage
    if($g26.Worlds.Count -ne 1 -or $g26.Hashes.Count -ne 4){throw 'Lista Geral26/V113 inesperada'}
    $newScenes += $g26.Worlds
    foreach($r in $g26.Hashes.Keys){$newSceneHashes["qa-end-nativo/$r"]=$g26.Hashes[$r]}
}
foreach ($file in @('Jogar-Geral.cmd','Jogar-Geral.ps1','Liga-Raiz-Geral.ps1')) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot $file) -Destination $OutputRoot
}
if ($geral15) {
    Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'Jogar-Malha-AB.ps1') -Destination $OutputRoot
    Copy-Item -LiteralPath "$build/examples/dot_qa_malha_ab.exe" -Destination (Join-Path $OutputRoot 'Preparar-Malha-AB.exe')
}
Copy-Item -LiteralPath "$build/jogo-voxel-david.exe" -Destination (Join-Path $OutputRoot 'TechCraft-Visual-B.exe')
Copy-Item -LiteralPath "$build/examples/dot_qa_navio_geral.exe" -Destination (Join-Path $OutputRoot 'Preparar-Navio.exe')
Copy-Item -LiteralPath "$build/examples/dot_qa_phantom.exe" -Destination $OutputRoot
if ($IncluirTravessia) {
    Copy-Item -LiteralPath "$build/examples/dot_qa_travessia_end.exe" -Destination (Join-Path $OutputRoot 'Preparar-Travessia.exe')
}
'off' | Set-Content -Encoding ascii -LiteralPath (Join-Path $qa 'atualizador.txt')

# JAR sintético exclusivamente fora do pacote. Texturas genéricas
# mínimas atendem os seletores; o arquivo não é distribuído.
@'
import struct, sys, zipfile, zlib
def png(color, height=16, width=16):
    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))
    scanline = bytes([0]) + bytes(color) * width
    return (b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", struct.pack(">2I5B", width, height, 8, 6, 0, 0, 0))
        + chunk(b"IDAT", zlib.compress(scanline * height)) + chunk(b"IEND", b""))
with zipfile.ZipFile(sys.argv[1], "a") as z:
    for name, color in {
        "stone": (111, 117, 126, 255), "dirt": (109, 67, 41, 255),
        "grass_block_top": (59, 161, 38, 255), "grass_block_side": (90, 118, 36, 255),
        "sand": (225, 208, 139, 255), "gravel": (106, 99, 93, 255),
        "oak_log": (78, 49, 22, 255), "oak_leaves": (26, 108, 19, 255),
        "water_still": (20, 75, 221, 150)
    }.items():
        z.writestr(f"assets/minecraft/textures/block/{name}.png", png(color, 512 if name == "water_still" else 16))
    z.writestr("assets/minecraft/textures/entity/phantom.png", png((126, 134, 184, 255), height=64, width=64))
    z.writestr("assets/minecraft/textures/entity/cat/tabby.png", png((147, 100, 62, 255), height=32, width=64))
'@ | python - $EndFixture
if ($LASTEXITCODE -ne 0) { throw 'Falhou o JAR sintético.' }
$copy = Join-Path $env:RUNNER_TEMP 'techcraft-geral-verificacao'
Copy-Item -LiteralPath $OutputRoot -Destination $copy -Recurse
$launcher = Join-Path $copy 'Jogar-Geral.ps1'
$env:TECHCRAFT_JAVA_REF = Join-Path $copy 'ausente.jar'
& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly
if ($LASTEXITCODE -eq 0) { throw 'Previa aceitou JAR inexistente.' }
$env:TECHCRAFT_JAVA_REF = $EndFixture
$check = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CheckOnly)
if ($LASTEXITCODE -ne 0 -or $check -cnotcontains 'GENERAL_PREFLIGHT_OK') { throw ('Falhou o unico lancador: ' + ($check -join '; ')) }
if ($geral15) {
    $env:TECHCRAFT_MALHA_PARCIAL='1'
    $env:TECHCRAFT_ENTITY_FACE_ARRAY='1'
    $env:TECHCRAFT_PERF_HUD_EXATO='1'
    if ($geral19) {$env:TECHCRAFT_PERF_VISIBLE_QUEUE='1'}
    if ($geral23) {$env:TECHCRAFT_PERF_FRUSTUM_MASK='1'}
    $env:TECHCRAFT_QA_MALHA_AB_ROOT='controle-herdado'
    $env:TECHCRAFT_QA_MALHA_AB_MODE='B'
}
if ($geral22) { $env:TECHCRAFT_QA_SHULKER_ROOT='controle-herdado' }
$prepared = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -PrepararSemAbrir)
if ($LASTEXITCODE -ne 0 -or -not ($prepared -cmatch '^END_GENERAL_READY seed=')) { throw ('Falhou o preparo local do navio: ' + ($prepared -join '; ')) }
if($geral25 -and $prepared -cnotcontains 'GENERAL_REDSTONE_ROOT_MODE enabled=1'){throw 'Cena V111 não autorizada em T.'}
if($geral26 -and $prepared -cnotcontains 'GENERAL_LAVA_ROOT_MODE candidate=1 enabled=0'){throw 'Cena V113 não validada para futura autenticação.'}
if ($geral15 -and $prepared -cnotcontains 'GENERAL_MESH_OPTIN_CLEAN_OK') { throw 'T aceitou malha herdada.' }
$path = Join-Path $copy 'qa-end-nativo/mundos/qa-navio-do-end/mundo.dvxl'
$hash = (Get-FileHash -LiteralPath $path).Hash
$again = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -PrepararSemAbrir)
if ($LASTEXITCODE -ne 0 -or -not ($again -cmatch '^END_GENERAL_READY seed=') -or
    (Get-FileHash -LiteralPath $path).Hash -cne $hash) {
    throw 'O lancador mexeu no save anterior do navio.'
}
if ($candidataMundoNovo) {
    $normal = Join-Path $copy 'mundo-livre'
    $env:TECHCRAFT_QA_END_NATIVO_ROOT = 'controle-herdado'
    $env:TECHCRAFT_QA_PHANTOM_ROOT = 'controle-herdado'
    $normalCheck = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MundoNovo -CheckOnly)
    if ($LASTEXITCODE -ne 0 -or $normalCheck -cnotcontains 'GENERAL_NEW_WORLD_PREFLIGHT_OK' -or (Test-Path -LiteralPath $normal)) {
        throw 'Preflight do mundo livre criou dados ou falhou.'
    }
    $normalPrep = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MundoNovo -PrepararSemAbrir)
    if ($LASTEXITCODE -ne 0 -or $normalPrep -cnotcontains 'GENERAL_NEW_WORLD_MODE_OK qa=0 native=1 strict=1 updater=off') {
        throw 'Modo livre nao isolou o ambiente.'
    }
    if ($geral15 -and $normalPrep -cnotcontains 'GENERAL_MESH_OPTIN_CLEAN_OK') { throw 'N aceitou malha herdada.' }
    $env:TECHCRAFT_QA_END_NATIVO_ROOT = $null
    $env:TECHCRAFT_QA_PHANTOM_ROOT = $null
    $sentinel = Join-Path $normal 'mundos/controle.txt'
    'preservado' | Set-Content -Encoding ascii -LiteralPath $sentinel
    $sentinelHash = (Get-FileHash -LiteralPath $sentinel).Hash
    $againNormal = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MundoNovo -PrepararSemAbrir)
    if ($LASTEXITCODE -ne 0 -or $againNormal -cnotcontains 'GENERAL_NEW_WORLD_MODE_OK qa=0 native=1 strict=1 updater=off' -or
        (Get-FileHash -LiteralPath $sentinel).Hash -cne $sentinelHash -or (Get-FileHash -LiteralPath $path).Hash -cne $hash) {
        throw 'Modo livre alterou dados existentes.'
    }
    $normalUpdater = Join-Path $normal 'atualizador.txt'
    'on' | Set-Content -Encoding ascii -LiteralPath $normalUpdater
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MundoNovo -PrepararSemAbrir
    if ($LASTEXITCODE -eq 0 -or (Get-Content -LiteralPath $normalUpdater -Raw).Trim() -cne 'on') {
        throw 'Modo livre aceitou ou sobrescreveu atualizador ativo.'
    }
    'off' | Set-Content -Encoding ascii -LiteralPath $normalUpdater
    Write-Output 'GENERAL_NEW_WORLD_ISOLATION_OK launches=2 qa_save_unchanged=1 existing_save_unchanged=1 updater_rejected=1'
    if ($geral15) {
        $pilot = Join-Path $copy 'mundo-nascentes-piloto'
        $env:TECHCRAFT_QA_END_NATIVO_ROOT = 'controle-herdado'
        $env:TECHCRAFT_END_NAVIO_EXIGIR = '1'
        $pilotCheck = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -NascentesPiloto -CheckOnly)
        if ($LASTEXITCODE -ne 0 -or $pilotCheck -cnotcontains 'GENERAL_SPRING_PILOT_PREFLIGHT_OK' -or (Test-Path -LiteralPath $pilot)) {
            throw 'Preflight do piloto criou dados ou falhou.'
        }
        $pilotPrep = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -NascentesPiloto -PrepararSemAbrir)
        if ($LASTEXITCODE -ne 0 -or $pilotPrep -cnotcontains 'GENERAL_SPRING_PILOT_MODE_OK qa=0 pilot=1 native=0 updater=off') {
            throw 'Modo piloto não isolou o ambiente.'
        }
        if ($pilotPrep -cnotcontains 'GENERAL_MESH_OPTIN_CLEAN_OK') { throw 'S aceitou malha herdada.' }
        $env:TECHCRAFT_QA_END_NATIVO_ROOT = $null
        $env:TECHCRAFT_END_NAVIO_EXIGIR = $null
        $pilotSentinel = Join-Path $pilot 'mundos/controle.txt'
        'piloto preservado' | Set-Content -Encoding ascii -LiteralPath $pilotSentinel
        $pilotHash = (Get-FileHash -LiteralPath $pilotSentinel).Hash
        $env:TECHCRAFT_NASCENTES_NOVO_MUNDO = '1'
        $normalAgain = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MundoNovo -PrepararSemAbrir)
        $env:TECHCRAFT_NASCENTES_NOVO_MUNDO = $null
        if ($LASTEXITCODE -ne 0 -or $normalAgain -cnotcontains 'GENERAL_NEW_WORLD_MODE_OK qa=0 native=1 strict=1 updater=off' -or
            (Get-FileHash -LiteralPath $pilotSentinel).Hash -cne $pilotHash -or (Get-FileHash -LiteralPath $sentinel).Hash -cne $sentinelHash) {
            throw 'Mundo livre contaminado pelo piloto.'
        }
        $pilotAgain = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -NascentesPiloto -PrepararSemAbrir)
        if ($LASTEXITCODE -ne 0 -or $pilotAgain -cnotcontains 'GENERAL_SPRING_PILOT_MODE_OK qa=0 pilot=1 native=0 updater=off' -or
            (Get-FileHash -LiteralPath $pilotSentinel).Hash -cne $pilotHash -or (Get-FileHash -LiteralPath $path).Hash -cne $hash) {
            throw 'Modo piloto alterou dados existentes.'
        }
        $pilotUpdater = Join-Path $pilot 'atualizador.txt'
        'on' | Set-Content -Encoding ascii -LiteralPath $pilotUpdater
        & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -NascentesPiloto -PrepararSemAbrir
        if ($LASTEXITCODE -eq 0 -or (Get-Content -LiteralPath $pilotUpdater -Raw).Trim() -cne 'on') {
            throw 'Modo piloto aceitou ou sobrescreveu atualizador ativo.'
        }
        'off' | Set-Content -Encoding ascii -LiteralPath $pilotUpdater
        Write-Output 'GENERAL_SPRING_PILOT_ISOLATION_OK launches=2 qa_save_unchanged=1 normal_unchanged=1 pilot_unchanged=1 updater_rejected=1'
        $mCheck = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MalhaAB -CheckOnly)
        if ($LASTEXITCODE -ne 0 -or $mCheck -cnotcontains 'GENERAL_MESH_AB_PREFLIGHT_OK' -or
            @(Get-ChildItem -LiteralPath $copy -Directory -Filter 'malha-ab-*').Count -ne 0) {
            throw 'Preflight M criou dados ou falhou.'
        }
        $mPrep = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -MalhaAB -PrepararSemAbrir)
        if ($LASTEXITCODE -ne 0 -or $mPrep -cnotcontains 'MESH_AB_COPY_OK identical=1 fresh=2 updater=off') {
            throw 'Modo M nao preparou A/B isolados.'
        }
        if ($geral22 -and $mPrep -cnotcontains 'MESH_AB_SCOPE_CLEAN_OK qa=0 shulker=0') { throw 'M aceitou raiz shulker herdada.' }
        $mPair = @(Get-ChildItem -LiteralPath $copy -Directory -Filter 'malha-ab-*')
        if ($mPair.Count -ne 1) { throw 'Quantidade de pares M inesperada.' }
        $ma = @(Get-ChildItem -LiteralPath (Join-Path $mPair[0].FullName 'A') -Recurse -Filter 'mundo.dvxl')
        $mb = @(Get-ChildItem -LiteralPath (Join-Path $mPair[0].FullName 'B') -Recurse -Filter 'mundo.dvxl')
        if ($ma.Count -ne 1 -or $mb.Count -ne 1 -or
            (Get-FileHash -LiteralPath $ma[0].FullName).Hash -cne (Get-FileHash -LiteralPath $mb[0].FullName).Hash -or
            @(Get-ChildItem -LiteralPath $mPair[0].FullName -Recurse -Filter 'resultado-malha.txt').Count -ne 0 -or
            (Get-FileHash -LiteralPath $sentinel).Hash -cne $sentinelHash -or
            (Get-FileHash -LiteralPath $pilotSentinel).Hash -cne $pilotHash -or
            (Get-FileHash -LiteralPath $path).Hash -cne $hash) {
            throw 'Modo M alterou dados existentes, abriu o jogo ou divergiu a copia inicial.'
        }
        foreach ($mode in @('A','B')) {
            $up = Join-Path (Join-Path $mPair[0].FullName $mode) 'atualizador.txt'
            if ((Get-Content -LiteralPath $up -Raw).Trim() -cne 'off') { throw 'Atualizador M ativo.' }
        }
        $env:TECHCRAFT_MALHA_PARCIAL=$null
        $env:TECHCRAFT_ENTITY_FACE_ARRAY=$null
        $env:TECHCRAFT_PERF_HUD_EXATO=$null
        $env:TECHCRAFT_PERF_VISIBLE_QUEUE=$null
        $env:TECHCRAFT_PERF_FRUSTUM_MASK=$null
        $env:TECHCRAFT_QA_MALHA_AB_ROOT=$null
        $env:TECHCRAFT_QA_MALHA_AB_MODE=$null
        Write-Output 'GENERAL_MESH_AB_PACKAGE_OK copies=2 identical=1 qa_unchanged=1 normal_unchanged=1 pilot_unchanged=1 updater=off'
    }
}
@("TECHCRAFT_TEST_GENERAL_ROOT=$(Join-Path $copy 'qa-end-nativo')",
  "TECHCRAFT_TEST_GENERAL_JAVA=$EndFixture",
  "TECHCRAFT_TEST_SPRING_ROOT=$(Join-Path $copy 'qa-end-nativo')") | Out-File -LiteralPath $env:GITHUB_ENV -Append
if ($geral22 -and ($prepared -cnotcontains 'GENERAL_SHULKER_ROOT_MODE enabled=1' -or $again -cnotcontains 'GENERAL_SHULKER_ROOT_MODE enabled=1')) {
    throw 'O lançador T não validou a raiz shulker.'
}
if ($geral22) { $env:TECHCRAFT_QA_SHULKER_ROOT=$null; Write-Output 'GENERAL22_SHULKER_SCOPE_PACKAGE_OK T=1 N=0 S=0 M=0' }
if ($IncluirTravessia) {
    if ($prepared -cnotcontains 'END_TRAIL_QA_READY seed=6 fresh=true' -or $again -cnotcontains 'END_TRAIL_QA_READY seed=6 fresh=false' -or
        $prepared -cnotcontains 'GENERAL_TRAIL_MENU_MODE deferred=0' -or $again -cnotcontains 'GENERAL_TRAIL_MENU_MODE deferred=0') {
        throw 'O lancador nao preparou e reabriu a travessia.'
    }
    $trail = Join-Path $copy 'qa-end-nativo/mundos/qa-travessia-do-end/mundo.dvxl'
    $healthy = [IO.File]::ReadAllBytes($trail)
    try {
        # Prova o caminho de falha com o binário real, só na cópia de CI.
        [IO.File]::WriteAllBytes($trail, [byte[]](0,1,2,3))
        $badHash = (Get-FileHash -LiteralPath $trail).Hash
        $fallback = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -PrepararSemAbrir)
        $status = $LASTEXITCODE
        if ($status -ne 0 -or $fallback -cnotcontains 'END_TRAIL_QA_DEFERRED' -or
            $fallback -cnotcontains 'GENERAL_TRAIL_MENU_MODE deferred=1' -or
            -not ($fallback -cmatch '^END_GENERAL_READY seed=') -or
            (Get-FileHash -LiteralPath $trail).Hash -cne $badHash -or
            (Get-FileHash -LiteralPath $path).Hash -cne $hash) {
            throw 'Falha da travessia impediu o navio ou alterou um save.'
        }
    } finally {
        [IO.File]::WriteAllBytes($trail, $healthy)
    }
    if ($IncluirEstacoes) {
        $shipBytes = [IO.File]::ReadAllBytes($path)
        $shipMeta = Join-Path (Split-Path -Parent $path) 'meta.cfg'
        $shipMetaHash = (Get-FileHash -LiteralPath $shipMeta).Hash
        $trailHash = (Get-FileHash -LiteralPath $trail).Hash
        try {
            [IO.File]::WriteAllBytes($path, [byte[]](0,1,2,3))
            $refusedHash = (Get-FileHash -LiteralPath $path).Hash
            $fallback = @(powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -PrepararSemAbrir)
            $status = $LASTEXITCODE
            if ($status -ne 0 -or $fallback -cnotcontains 'END_SHIP_QA_DEFERRED' -or
                $fallback -cnotcontains 'GENERAL_SHIP_MENU_MODE deferred=1' -or
                $fallback -cnotcontains 'GENERAL_TRAIL_MENU_MODE deferred=0' -or
                (Get-FileHash -LiteralPath $path).Hash -cne $refusedHash -or
                (Get-FileHash -LiteralPath $shipMeta).Hash -cne $shipMetaHash -or
                (Get-FileHash -LiteralPath $trail).Hash -cne $trailHash) {
                throw 'A recusa do navio bloqueou a travessia ou alterou um save.'
            }
        } finally {
            [IO.File]::WriteAllBytes($path, $shipBytes)
        }
        if ((Get-FileHash -LiteralPath $path).Hash -cne $hash) {
            throw 'O controle do navio nao foi restaurado.'
        }
        "TECHCRAFT_TEST_SHIP_REFUSAL_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
        Write-Output 'GENERAL_SHIP_FALLBACK_OK'
    }
    "TECHCRAFT_TEST_END_TRAIL_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    Write-Output 'GENERAL_TRAIL_FALLBACK_OK'
}
if ($IncluirDuasNascentes) {
    if ((Get-FileHash -LiteralPath (Join-Path $copy $pairRel)).Hash -cne $pairHash) {
        throw 'O lancador alterou o save das duas nascentes.'
    }
    "TECHCRAFT_TEST_SPRING_PAIR_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    Write-Output 'GENERAL_PAIR_PACKAGE_OK'
}
if ($IncluirGato) {
    if ((Get-FileHash -LiteralPath (Join-Path $copy $catRel)).Hash -cne $catHash) {
        throw 'O lancador alterou o save da arena do gato.'
    }
    "TECHCRAFT_TEST_GENERAL_CAT_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    Write-Output 'GENERAL_CAT_PACKAGE_OK'
}
if ($IncluirCaverna) {
    if ((Get-FileHash -LiteralPath (Join-Path $copy $caveRel)).Hash -cne $caveHash) {
        throw 'O lançador alterou o save da caverna profunda.'
    }
    "TECHCRAFT_TEST_DEEP_CAVE_WORLD=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    Write-Output 'GENERAL_DEEP_CAVE_PACKAGE_OK'
}
if ($IncluirEstacoes) {
    if ((Get-FileHash -LiteralPath (Join-Path $copy $stationsRel)).Hash -cne $stationsHash -or
        (Get-FileHash -LiteralPath (Join-Path $copy $stationsMeta)).Hash -cne $stationsMetaHash) {
        throw 'O lançador alterou a sala de estações.'
    }
    "TECHCRAFT_TEST_STATION_ROOM=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    Write-Output 'GENERAL_STATIONS_PACKAGE_OK'
}
if ($geral15) {
    foreach ($rel in $newSceneHashes.Keys) {
        if ((Get-FileHash -LiteralPath (Join-Path $copy $rel)).Hash -cne $newSceneHashes[$rel]) {
            throw "O lancador alterou a nova cena: $rel"
        }
    }
    "TECHCRAFT_TEST_GENERAL_SQUID_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    "TECHCRAFT_TEST_GENERAL_SIGN_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
    if ($geral16) {
        "TECHCRAFT_TEST_GENERAL_BEES_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
        "TECHCRAFT_TEST_GENERAL_SHEEP_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
        Write-Output 'GENERAL_NEW_SCENES_PACKAGE_OK worlds=4 files=8 unchanged=1'
        if ($geral17) {
            "TECHCRAFT_TEST_GENERAL17_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
            Write-Output 'GENERAL17_NEW_SCENES_PACKAGE_OK worlds=3 files=6 unchanged=1'
            if($geral18){
                foreach($name in @('PIG','WOLF','FARM_FOOD')){
                    "TECHCRAFT_TEST_GENERAL_${name}_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                }
                "TECHCRAFT_TEST_GENERAL18_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                Write-Output 'GENERAL18_NEW_SCENES_PACKAGE_OK worlds=16 files=34 unchanged=1'
                if($geral19){
                    "TECHCRAFT_TEST_GENERAL19_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                    Write-Output 'GENERAL19_NEW_SCENES_PACKAGE_OK worlds=2 files=4 unchanged=1'
                    if ($geral20) {
                        foreach ($name in @('BEACON_EFFECTS','WOLF_VARIANTS','ARMADILLO_BREED','FISH')) {
                            "TECHCRAFT_TEST_GENERAL_${name}_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                        }
                        "TECHCRAFT_TEST_GENERAL20_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                        Write-Output 'GENERAL20_NEW_SCENES_PACKAGE_OK worlds=7 files=14 unchanged=1'
                        if ($geral21) {
                            foreach ($name in @('KITCHEN','EXOTIC_FISH','ADV_MACHINE')) {
                                "TECHCRAFT_TEST_GENERAL_${name}_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                            }
                            "TECHCRAFT_TEST_GENERAL21_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                            Write-Output 'GENERAL21_NEW_SCENES_PACKAGE_OK worlds=6 files=12 unchanged=1'
                            if ($geral22) {
                                "TECHCRAFT_TEST_GENERAL22_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                "TECHCRAFT_TEST_GENERAL_SHULKER_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                "TECHCRAFT_TEST_GENERAL_LINGERING_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                Write-Output 'GENERAL22_NEW_SCENES_PACKAGE_OK worlds=3 files=6 unchanged=1'
                                if($geral23){
                                    foreach($name in @('SCHOOL','CAKE_COMPARATOR')){
                                        "TECHCRAFT_TEST_GENERAL_${name}_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                    }
                                    "TECHCRAFT_TEST_GENERAL23_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                    Write-Output 'GENERAL23_NEW_SCENES_PACKAGE_OK worlds=2 files=6 unchanged=1'
                                    if($geral25){
                                        "TECHCRAFT_TEST_GENERAL25_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                        Write-Output 'GENERAL25_NEW_SCENES_PACKAGE_OK worlds=2 files=7 unchanged=1'
                                        if($geral26){
                                            "TECHCRAFT_TEST_GENERAL26_ROOT=$(Join-Path $copy 'qa-end-nativo')" | Out-File -LiteralPath $env:GITHUB_ENV -Append
                                            Write-Output 'GENERAL26_LAVA_SCENE_PACKAGE_OK worlds=1 files=4 unchanged=1'
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    } else { Write-Output 'GENERAL_NEW_SCENES_PACKAGE_OK worlds=2 files=4 unchanged=1' }
}
Write-Output 'GENERAL_LAUNCHER_OK'

$geral8 = $IncluirGato -and $env:GITHUB_REF_NAME -ceq 'dot/previa-geral-8'
$geral9 = $IncluirCaverna -and $IncluirGato -and $IncluirDuasNascentes -and $IncluirTravessia -and $env:GITHUB_REF_NAME -ceq 'dot/previa-geral-9'
$geral10 = $IncluirEstacoes -and $IncluirCaverna -and $IncluirGato -and $IncluirDuasNascentes -and $IncluirTravessia -and $env:GITHUB_REF_NAME -ceq 'dot/previa-geral-10'
$candidataNavio = $IncluirEstacoes -and $IncluirCaverna -and $IncluirGato -and $IncluirDuasNascentes -and $IncluirTravessia -and $env:GITHUB_REF_NAME -ceq 'dot/qa-geral-navio-opcional'
if ($IncluirEstacoes -and -not ($geral10 -or $candidataNavio -or $candidataLivro -or $geral11)) { throw 'A sala de estações exige o pacote geral completo.' }
$title = if ($geral25) { 'PREVIA GERAL 25 TECHCRAFT - COMBATE, REDSTONE E SOBREVIVENCIA' } elseif ($geral24) { 'PREVIA GERAL 24 TECHCRAFT - MUNDOS ISOLADOS, MECANICAS E DESEMPENHO' } elseif ($geral23) { 'PREVIA GERAL 23 TECHCRAFT - CARDUMES, SINAIS ANALOGICOS E DESEMPENHO' } elseif ($geral22) { 'PREVIA GERAL 22 TECHCRAFT - FLECHAS, POCOES E CAIXAS SHULKER' } elseif ($geral21) { 'PREVIA GERAL 21 TECHCRAFT - ALIMENTOS, PEIXES E CRIATURAS' } elseif ($geral20) { 'PREVIA GERAL 20 TECHCRAFT - EFEITOS, ANIMAIS, BRUXA, BAGAS E SOM' } elseif ($geral19) { 'PREVIA GERAL 19 TECHCRAFT - AVANCOS, BARRIS, CACAU E MECANISMOS' } elseif ($geral18) { 'PREVIA GERAL 18 TECHCRAFT - PROGRESSO, ANIMAIS, MECANISMOS E DESEMPENHO' } elseif ($geral17) { 'PREVIA GERAL 17 TECHCRAFT - COMERCIO, OBSERVADOR E QUADROS' } elseif ($candidata16) { 'CANDIDATA GERAL 16 TECHCRAFT - ABELHAS' } elseif ($geral16) { 'PREVIA GERAL 16 TECHCRAFT - ABELHAS, OVELHAS E DESEMPENHO' } elseif ($candidataMalha) { 'CANDIDATA GERAL 15 TECHCRAFT - MALHA A/B' } elseif ($geral15) { 'PREVIA GERAL 15 TECHCRAFT - LULAS, MOLDURAS LUMINOSAS E PLACAS' } elseif ($candidataMundoNovo) { 'CANDIDATA TECHCRAFT - MUNDO NOVO E DESEMPENHO' } elseif ($geral11) { 'PREVIA GERAL 11 TECHCRAFT - MESA E BIGORNA' } elseif ($candidataLivro) { 'CANDIDATA TECHCRAFT - MESA E BIGORNA' } elseif ($geral10) { 'PREVIA GERAL 10 TECHCRAFT - RECIPIENTES E BIGORNA' } elseif ($candidataNavio) { 'CANDIDATA TECHCRAFT - NAVIO OPCIONAL' } elseif ($geral9) { 'PREVIA GERAL 9 TECHCRAFT - CAVERNA PROFUNDA E SOBREVIVENCIA' } elseif ($geral8) { 'PREVIA GERAL 8 TECHCRAFT - NASCENTES, END E GATO' } elseif ($IncluirGato) { 'CANDIDATA TECHCRAFT - NASCENTES, END E GATO' } elseif ($IncluirTravessia) { 'CANDIDATA TECHCRAFT - END E TERRENO' } else { 'PREVIA GERAL 7 TECHCRAFT - NASCENTE SUBTERRANEA' }
$guide = @($title,
  'Extraia o ZIP em pasta nova e abra somente Jogar-Geral.cmd.',
  'Para trocar de teste: Esc > Salvar e sair para o menu > Jogar. Nao feche o jogo.',
  '',
  'QA Nascente Subterranea: olhe a queda em frente. A agua deve descer da parede sem alagar o piso seco.',
  'Salve e reabra pelo menu. A queda deve continuar no mesmo lugar, sem espalhar agua nova.',
  'Se ainda nao testou QA Phantom Relogio: mate so um, salve e reabra. Confira o bando e o saque sem duplicar.',
  'O Criativo aprovado e os outros mundos seguem no mesmo menu, sem precisar repetir os testes.',
  '',
  'Usa o Java da sua instalacao. Os mundos de teste nao mexem nos seus saves. O atualizador esta desligado.',
  'Esta nascente e um cenario isolado, nao foi ligada a geracao de mundos normais.')
if ($IncluirTravessia) {
    $guide += @('', 'QA Travessia do End: se aparecer no menu, caminhe da saida ate o navio sem F7.',
        'Se nao aparecer, os demais testes continuam disponiveis.')
}
if ($IncluirDuasNascentes) {
    $guide += @('', 'QA Duas Nascentes: veja a primeira queda. Pule para o sul e olhe para noroeste para ver a segunda.',
        'Salve na segunda queda e reabra: posicao, angulo e agua precisam estar iguais.')
}
if ($IncluirGato) {
    $guide += @('', 'QA Gato: pegue a vara no slot 3 e pesque na bacia a direita.',
        'Mire no gato segurando salmao ou bacalhau cru; clique com o botao direito. Salve e reabra.',
        'A arena precisa da textura do gato da instalacao local. Se nao abrir, os outros mundos continuam acessiveis.')
}
if ($IncluirCaverna) {
    $guide += @('', 'QA Caverna Profunda: em Sobrevivencia, coloque uma tocha do slot 1 e caminhe em frente.',
        'Salve e reabra. Voce deve continuar em Y -38, com vida intacta e a tocha acesa.')
}
if ($geral9) {
    $guide = @(
        $title,
        'Extraia o ZIP em pasta nova e abra somente Jogar-Geral.cmd.',
        '1. QA Caverna Profunda: coloque uma tocha do slot 1 e caminhe. Em Esc, salve e saia.',
        '   Reabra pelo menu: sua vida, posicao e tocha acesa devem persistir.',
        '2. Se ainda nao testou: QA Duas Nascentes, confira a agua nas duas quedas antes e depois de reabrir.',
        '3. Se ainda nao testou: QA Travessia do End, caminhe do portal ao navio e retire a elitra da moldura sem F7.',
        '   Se a Travessia nao aparecer no menu, siga com os outros testes.',
        'As nascentes continuam isoladas aos cenarios QA. Os mundos pessoais nao sao usados; o atualizador esta desligado.',
        'Outras mudancas: Shift + clique na bigorna, fornalha e defumador; correcao de efeitos e pesca em agua corrente.'
    )
}
if ($geral10 -or $candidataNavio) {
    $guide = @(
        $title,
        'Extraia o ZIP em pasta nova e abra somente Jogar-Geral.cmd.',
        'Entre em QA Recipientes e Bigorna. As quatro estacoes estao na mesma fileira.',
        '1. Fornalha e defumador: aponte para o resultado e pressione Q. Cai um item e sai XP so na primeira retirada.',
        '2. Suporte de pocoes: aponte para o acucar e pressione Ctrl+Q. Os quatro acucares saem juntos.',
        '3. Bigorna: renomeie a espada do primeiro slot para Aço do Açude e recolha com Shift+clique.',
        '   Salve e reabra: o nome, os itens deixados no chao e o estado das estacoes devem persistir.',
        'Se ainda nao testou a caverna profunda ou as duas nascentes, continuam disponiveis no mesmo menu.',
        'Sem alterar mundos pessoais. Atualizador desligado. Recursos do Java lidos da instalacao local.'
    )
}
if ($candidataLivro -or $geral11) {
    $guide = @(
        $title,
        'Extraia o ZIP em pasta nova e abra somente Jogar-Geral.cmd.',
        'Entre em QA Recipientes e Bigorna. Va ate a mesa de encantamento, ao lado da bigorna.',
        '1. Use o livro e o lapis-lazuli da barra rapida. Escolha a primeira linha para obter Afiação.',
        '2. Na bigorna, coloque a espada à esquerda e esse livro à direita. Recolha a espada com Shift+clique.',
        '3. Salve e reabra: a espada deve manter Afiação; nao deve sobrar livro encantado.',
        'As outras estacoes e os mundos anteriores seguem no mesmo menu.',
        'Sem alterar mundos pessoais. Atualizador desligado. Recursos do Java lidos da instalacao local.'
    )
}
if ($candidataMundoNovo) {
    $guide += 'No mesmo Jogar-Geral.cmd, T abre os testes e N abre um mundo novo isolado, sem atalho de QA.'
    $guide += 'No modo N, crie mundo novo com a instalacao local do Java. Se o navio nao puder ser preparado, a criacao avisa sem fabricar um mundo com o bau antigo.'
    $guide += 'Olho de aranha: com fome, segure botao direito; apos comer, deve envenenar e o leite remove o efeito.'
}
if ($geral15) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra somente Jogar-Geral.cmd. T = cenarios; N = mundo livre; S = piloto de nascentes; M = desempenho A/B.',
        '1. T > QA lulas e tinta. Observe as duas lulas, mate com a espada e recolha as tintas; tinta brilhante + moldura fabrica a luminosa. Coloque, insira um item e confira o brilho no escuro.',
        '2. T > QA placas escreviveis. Clique nas duas faces e escreva linhas diferentes, salve/reabra. Confira a placa de parede e a do chao.',
        'Na sala QA Recipientes e Bigorna, confira peitoral de ferro, olho de aranha, baiacu, maca dourada e leite se ainda nao testou. Efeitos no canto da tela e detalhes no inventario.',
        '3. S: crie mundo novo com seed 0. O piloto prepara nascentes naturais somente na regiao do spawn; espera o worker, nao altera saves do N ou T. Se recusar outra seed, nao cria arquivo. Coordenadas da seed 0 no roteiro da conversa.',
        '4. N: crie mundo livre, confira FPS com F3 no preset Bonito. Navio do End depende do catalogo Java local; recusa sem criar se indisponivel.',
        '5. M: compare A antigo e B com malha parcial, faces e HUD otimizado. Aguarde 120 amostras F3 e 12 edicoes automaticas, nao mova camera nem F3. Feche cada jogo quando o titulo disser medicao pronta; B inicia sozinho depois de A. Guarde os dois resultado-malha.txt da pasta indicada.',
        'Se ainda nao testou o livro: escolha a primeira linha para obter Afiação com livro e lapis, use na bigorna.',
        'Os mundos anteriores continuam em T; sem repeticao obrigatoria. Atualizador desligado, texturas e sons da instalacao local.'
    )
}

if ($geral16) {
    $guide = @($title,
        'Extraia em pasta nova e abra somente Jogar-Geral.cmd. T = cenarios; N = mundo livre; S = piloto de nascentes; M = desempenho A/B.',
        '1. T > QA abelhas coleta e cria: use tesoura e garrafa nas duas colmeias de mel, sobre as fogueiras. Perto das duas abelhas, segure flor e alimente uma de cada vez; observe a cria. Salve e reabra.',
        '2. T > QA ovelhas e cores: tinja a branca de azul, tosquie, junte as vermelha e amarela usando trigo e reabra para conferir a la e a cria laranja.',
        '3. T > QA lulas e tinta: recolha tinta; fabrique moldura luminosa com tinta brilhante. T > QA placas escreviveis: escreva nas duas faces e reabra.',
        '4. Na sala QA Recipientes e Bigorna, confira peitoral de ferro, olho de aranha, baiacu, maca dourada e leite se ainda nao testou. Efeitos no canto da tela e detalhes no inventario.',
        '5. M: compare A antigo e B com malha parcial, faces e HUD otimizado. Aguarde 120 amostras F3 e 12 edicoes automaticas sem mover camera; guarde os dois resultados.',
        'S: crie mundo novo com seed 0. No Criativo, F3 X165 Y91 Z52; desca na mesma coluna ate Y-15, escavando apenas os blocos solidos. Observe a agua ao redor de X164 Y-15 Z56. N: mundo livre isolado; navio do End exige catalogo Java local.',
        'Os mundos anteriores seguem no menu. Sem alterar mundos pessoais. Atualizador desligado; recursos da instalacao local.'
    )
}

if ($geral17) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra somente Jogar-Geral.cmd. T = cenarios, N = mundo livre, S = piloto nascentes, M = desempenho.',
        '1. T > QA reposicao diaria: fazendeiro esquerdo recupera oferta depois de ~5s; o direito esgotado espera o dia seguinte. Selecionar oferta nao consome, pegar esmeralda consome trigo; no mestre, role as ofertas com a roda ou a barra.',
        '2. T > QA observador: acione as montagens horizontal e vertical; teste a passagem de redstone quando muda o suporte de pocoes. Reabra e confira.',
        '3. T > QA quadros decorativos: clique nas tres paredes com os quadros do inventario, observe tamanhos adequados, retire o apoio e recolha o quadro. Salve e reabra. Arte vem somente do Java local.',
        'Se ainda nao testou, QA abelhas coleta e cria e QA ovelhas e cores continuam no menu.',
        'M: compare A (malha antiga) e B (parcial + faces de entidades). Aguarde 120 amostras F3 e 12 edicoes automaticas sem mover a camera. Bonito fica igual.',
        'S: seed 0, no Criativo de um passo norte do spawn, suba acima da copa e voe para X165 Z52. Desca Y91 ate Y-15 pela mesma coluna, escavando solidos. Observe agua X164 Z56.',
        'Os mundos aprovados anteriores seguem no menu; nao repita testes aprovados. Atualizador desligado, nenhum save pessoal alterado.'
    )
}

if ($geral18) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra Jogar-Geral.cmd. Java local; nenhum asset embutido.',
        'T = cenários, N = mundo livre, S = piloto de nascentes, M = desempenho.',
        '1. T > QA avanços: recolha a mesa e o pão, aperte L, coma com fome e atravesse o portal; L mostra as abas disponíveis. Esc fecha; salve e reabra.',
        '2. T > QA ejetor e dispensador: pressione os botões e observe itens/flechas/ovo/neve e balde. QA toca-discos: insira disco e retire; confira áudio e comparador quando toca.',
        '3. T > QA lobo e domesticação, QA montaria de porco e QA coguvacas: teste domesticação, sela/controle, balde/ensopado. Salve e reabra.',
        '4. T > QA placa suspensa seca, QA suporte de armadura e QA argila e vasos: coloque, edite/equipe/plante e recolha. Outras novas cenas estão no menu.',
        '5. M: duas medições A e B, 120 amostras F3, 12 edições e adaptador/atlas conferidos; não mova a câmera e feche cada jogo quando o título indicar. Bonito sem redução.',
        'S: seed 0, se ainda não testou, suba acima da copa e desça na mesma coluna X165 Z52, Y91 até -15. Observe água X164 Z56.',
        'Mantenha somente este ZIP, não repita itens aprovados. Atualizador off e saves pessoais separados. Teste depois, enquanto o desenvolvimento continua.'
    )
}
if ($geral19) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra Jogar-Geral.cmd. Java local; nenhum asset embutido.',
        'T = cenários, N = mundo livre, S = piloto de nascentes, M = desempenho.',
        '1. T > QA avanços: preserve o portal, explore o baú e cercados, crie um filhote, domestique o lobo, retire a poção, capture o bacalhau. L: confira os avanços e salve/reabra.',
        '2. T > QA barris: abra o primeiro barril sob bloco sólido, transfira um item e confira os sons locais. Veja o funil passando diamantes; salve/reabra.',
        '3. T > QA cacau e biscoito: plante no tronco vazio, use farinha, colha e fabrique oito biscoitos na mesa. Salve/reabra.',
        '4. T > QA ejetor e dispensador: caminhada para sul até seis novas estações: trigo, balde, tesoura, papel, capacete e élitros. Para armadura fique na frente da máquina antes de ligar a alavanca.',
        '5. M: duas medições A e B, sem mudar câmera/qualidade. Não repita testes já aprovados.',
        'Outros cenários continuam no menu. Atualizador off, saves pessoais separados.'
    )
}
if ($geral20) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra Jogar-Geral.cmd. Java local; nenhum asset embutido.',
        'T = cenários, N = mundo livre, S = piloto de nascentes, M = desempenho.',
        '1. T > QA farol e efeitos sobrepostos: beba a poção perto do farol, ande ao bloco de ouro, aguarde o efeito I voltar, salve/reabra e beba leite.',
        '2. T > QA nove lobos e coleiras / QA tatu e filhote: compare as nove pelagens, pinte uma coleira, alimente dois tatus e use a escova. Armadura do lobo e tesoura estão na barra; equipamento/retirada nesta rodada, modelo vestido ainda pendente.',
        '3. T > QA salmão e bacalhau / QA bruxa: capture os dois peixes com baldes, solte e salve/reabra; lute contra a bruxa e observe poções.',
        '4. T > QA bloco musical / QA bagas doces e luminosas: toque e altere as notas, acione alavanca, colha e replante as bagas.',
        '5. M: duas medições A e B, sem mudar câmera/qualidade. Não repita testes já aprovados.',
        'Outros cenários continuam no menu. Atualizador off, saves pessoais separados. Geração comum de novos animais continua limitada.'
    )
}
if ($geral21) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra Jogar-Geral.cmd. Java local; nenhum asset embutido.',
        'T = cenários, N = mundo livre, S = piloto de nascentes, M = desempenho.',
        '1. T > QA cozinha e efeitos: fabrique as duas sopas, coma o olho de aranha e beba mel; confira vidro e tigelas. Maçã encantada: efeitos e leite após salvar/reabrir.',
        '2. T > QA baiacu e peixes tropicais: aproxime-se do baiacu e veja inflar, capture e solte os três peixes; compare os padrões e nomes após reabrir.',
        '3. T > QA slimes e cubos de magma: observe saltos e divisão dos grandes em menores. QA zumbis do deserto: observe o espécime no tanque virar zumbi após ~45 segundos.',
        '4. T > QA aranhas das cavernas: dificuldade Normal ou Difícil; confira escalada, veneno, escudo e leite.',
        '5. T > QA ejetor escudo e suporte: primeiro dispensador equipa na mão secundária, segundo coloca suporte, terceiro ejeta corante. M: duas medições sem mudar câmera/qualidade.',
        'Novos mobs permanecem em cenários preparados; outros mundos continuam no menu. Atualizador off, saves pessoais separados.'
    )
}
if ($geral22) {
    $guide = @(
        $title,
        'Extraia em pasta nova e abra Jogar-Geral.cmd. Java local; nenhum asset embutido.',
        'T = cenários, N = mundo livre, S = piloto de nascentes, M = desempenho.',
        '1. T > QA flechas com efeitos e esqueleto errante: use arco e flechas de lentidão/veneno. Confira a lentidão do esqueleto errante.',
        '2. T > QA Caixa Shulker: coloque a Carga exata no ejetor A, salve/reabra, acione as duas alavancas em sequência. Retire a caixa do baú, coloque-a no chão e confira as 27 pilhas nomeadas.',
        '3. T > QA pocoes persistentes e flechas: lance uma poção, observe a nuvem, aproxime-se; fabrique flechas com a poção no centro e 8 flechas à volta. Use o suporte e o pó de blaze para preparar com sopro do dragão.',
        '4. T > QA bruxa: proporção original do corpo/chapéu corrigida; M: A/B mantendo câmera e qualidade.',
        'Caixa shulker assinada somente no cenário QA. Poções persistentes temporizadas; instantâneos pendentes. Atualizador off, saves pessoais separados.'
    )
}
if($geral23){
    $guide=@(
        $title,
        'Extraia em pasta nova e abra Jogar-Geral.cmd. Java local; nenhum asset embutido.',
        'T = cenários, N = mundo livre, S = piloto de nascentes, M = desempenho.',
        '1. T > QA cardume de peixes: espere ~20 s, observe os grupos nos três tanques. Baiacu não participa. Reabra e observe a nova formação.',
        '2. T > QA bolo e comparador: coma as sete fatias, a linha apaga dois níveis por vez; reabra após três. Depois insira o olho na moldura ao norte do anel e confira a lâmpada, sem abrir portal.',
        '3. M: duas medições, A/B sem mudar câmera ou qualidade; B inclui a seleção exata de seis planos para terreno/sombra.',
        'Cardume é QA, sem spawn automático ou promessa de A* completo. Atualizador off; saves pessoais separados.'
    )
}
if($geral24){
    $guide=@(
        $title,
        'Extraia o ZIP inteiro numa pasta nova e abra apenas Jogar-Geral.cmd. T = cenários; N = mundo livre; S = piloto de nascentes; M = desempenho. As quatro sessões têm pastas distintas e o atualizador permanece off.',
        '1. T > QA texturas no mundo / criativo: confira blocos e itens e abra inventário pessoal. Saia, reabra T e confira que os cenários permanecem disponíveis.',
        '2. T > QA cardume de peixes: espere ~20 s, veja os grupos nos três tanques e reabra. Baiacu não participa.',
        '3. T > QA bolo e comparador: coma as sete fatias, a linha apaga dois níveis por vez. Insira o olho na moldura fora do portal e observe a lâmpada.',
        '4. T > QA Caixa Shulker: mova a carga no ejetor; salve/reabra, acione ambas alavancas e confirme as 27 pilhas nomeadas.',
        '5. T > QA flechas com efeitos e esqueleto errante / QA poções prolongadas: confira efeitos, duração e produção de oito flechas.',
        '6. M: A/B com a mesma câmera, preset e qualidade. Compare o FPS no Acer; os testes de CPU não substituem a tela.',
        'Outros cenários de alimentação, animais, bruxa, farol, bagas e mecanismos seguem no mesmo menu. A cadência-base de lava é 10 ticks no Nether e 30 nas demais dimensões; alcance completo de sete níveis continua em prova isolada, não neste pacote.',
        'N e S são experimentais e não abrem os saves de T; assets apenas da instalação Java local.'
    )
}
if($geral25){
    $guide=@(
        $title,
        'Extraia tudo em pasta nova e abra Jogar-Geral.cmd. T = cenários, N = mundo livre, S = piloto, M = desempenho. Atualizador off.',
        '1. T > QA bloco redstone: quebre o primeiro bloco e confira a lâmpada; faça um bloco com os 9 pós na bancada, coloque no segundo posto; salve/reabra e confira o estado.',
        '2. T > QA janela de dano magico: acerte a bruxa com poção fraca e forte em sequência. O dano repetido respeita a janela; reabra e observe o HP persistido.',
        '3. T > Nascentes e cavernas: observe iluminação no encontro de chunks; o corredor deve permanecer escuro após quebrar a fonte de luz. Fruta do coro: cooldown por um segundo na hotbar.',
        '4. M: A/B mesma câmera/preset/qualidade; confira FPS no Acer. As cenas anteriores permanecem no menu.',
        'S continua piloto, não é alegação de geração subterrânea completa. Assets Java somente da instalação local.'
    )
}
if($geral26){
    $guide += 'T > QA lava Nether V113: do degrau, despeje o balde no piso. A lava deve chegar a sete blocos em passos de 10 ticks. Salve/reabra, recolha a fonte e espere secar. N/S/M continuam sem V113.'
}
$guide | Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutputRoot 'LEIA-TESTE.txt')
$binaryHash = (Get-FileHash -LiteralPath (Join-Path $OutputRoot 'TechCraft-Visual-B.exe')).Hash
$packageKind = if ($geral26) { 'previa-geral-'+$previewVersion } elseif ($geral25) { 'previa-geral-25' } elseif ($geral24) { 'previa-geral-24' } elseif ($geral23) { 'previa-geral-23' } elseif ($geral22) { 'previa-geral-22' } elseif ($geral21) { 'previa-geral-21' } elseif ($geral20) { 'previa-geral-20' } elseif ($geral19) { 'previa-geral-19' } elseif ($geral18) { 'previa-geral-18' } elseif ($geral17) { 'previa-geral-17' } elseif ($candidata16) { 'candidata-geral16-pacote' } elseif ($geral16) { 'previa-geral-16' } elseif ($candidataMalha) { 'candidata-geral15-malha-ab' } elseif ($geral15) { 'previa-geral-15' } elseif ($candidataMundoNovo) { 'candidata-mundo-novo' } elseif ($geral11) { 'previa-geral-11' } elseif ($candidataLivro) { 'candidata-livro-bigorna' } elseif ($geral10) { 'previa-geral-10' } elseif ($candidataNavio) { 'candidata-navio-opcional' } elseif ($geral9) { 'previa-geral-9' } elseif ($IncluirCaverna) { 'candidata-sobrevivencia-caverna' } elseif ($geral8) { 'previa-geral-8' } elseif ($IncluirGato) { 'candidata-nascentes-end-gato' } elseif ($IncluirTravessia) { 'candidata-end-terreno' } else { 'previa-geral-7-nascente' }
$identity = @{tipo=$packageKind;fonte=$env:GITHUB_SHA;sha256=$binaryHash;
    phantom_sha256=(Get-FileHash -LiteralPath (Join-Path $OutputRoot 'dot_qa_phantom.exe')).Hash;
    navio_preparador_sha256=(Get-FileHash -LiteralPath (Join-Path $OutputRoot 'Preparar-Navio.exe')).Hash}
if(Test-Path -LiteralPath (Join-Path $OutputRoot 'Preparar-Travessia.exe') -PathType Leaf){
    $identity.travessia_preparador_sha256=(Get-FileHash -LiteralPath (Join-Path $OutputRoot 'Preparar-Travessia.exe')).Hash
}
if ($geral15) {
    $identity.malha_helper_sha256=(Get-FileHash -LiteralPath (Join-Path $OutputRoot 'Jogar-Malha-AB.ps1')).Hash
    $identity.malha_preparador_sha256=(Get-FileHash -LiteralPath (Join-Path $OutputRoot 'Preparar-Malha-AB.exe')).Hash
}
if($geral25){$identity.relight_qa=$true}
if($geral26){$identity.lava_qa=$true}
$identity | ConvertTo-Json | Set-Content -Encoding utf8 -LiteralPath (Join-Path $OutputRoot 'previa-manifesto.json')
$expected = @('Jogar-Geral.cmd','Jogar-Geral.ps1','Liga-Raiz-Geral.ps1','TechCraft-Visual-B.exe','Preparar-Navio.exe',
    'dot_qa_phantom.exe','LEIA-TESTE.txt','previa-manifesto.json','qa-end-nativo/atualizador.txt')
if ($IncluirTravessia) { $expected += 'Preparar-Travessia.exe' }
foreach ($slug in @('qa-texturas-no-mundo','qa-texturas-no-criativo','qa-phantom-relogio','qa-arvores-na-neve','qa-nascente-subterranea')) {
    $expected += @("qa-end-nativo/mundos/$slug/meta.cfg","qa-end-nativo/mundos/$slug/mundo.dvxl")
}
if ($IncluirDuasNascentes) {
    $expected += @('qa-end-nativo/mundos/qa-duas-nascentes/meta.cfg',$pairRel)
}
if ($IncluirGato) {
    $expected += @('qa-end-nativo/mundos/qa-gato/meta.cfg',$catRel)
}
if ($IncluirCaverna) {
    $expected += @('qa-end-nativo/mundos/qa-caverna-profunda/meta.cfg',$caveRel)
}
if ($IncluirEstacoes) { $expected += @($stationsMeta, $stationsRel) }
if ($geral15) { $expected += @('Jogar-Malha-AB.ps1','Preparar-Malha-AB.exe') }
if ($geral15) { foreach ($slug in $newScenes) {
    $expected += @("qa-end-nativo/mundos/$slug/meta.cfg","qa-end-nativo/mundos/$slug/mundo.dvxl")
} }
if ($geral18) { $expected += @('qa-end-nativo/qa-avancos-root.txt','qa-end-nativo/mundos/qa-avancos/qa-avancos-world.txt') }
if($geral23){$expected+=@('qa-end-nativo/qa-cardume-root.txt','qa-end-nativo/mundos/qa-cardume-de-peixes/qa-cardume-world.txt')}
if($geral25){$expected+=@('qa-end-nativo/qa-magic-root.txt','qa-end-nativo/mundos/qa-janela-de-dano-magico/qa-magic-world.txt','qa-end-nativo/qa-redstone-block-root.txt')}
if($geral26){$expected+=@('qa-end-nativo/qa-lava-v113-root.txt','qa-end-nativo/mundos/qa-lava-nether-v113/qa-lava-v113-world.txt')}
$files = @(Get-ChildItem -LiteralPath $OutputRoot -Recurse -File -Force)
if ($files.Count -ne $expected.Count) { throw 'Quantidade inesperada de arquivos na previa geral.' }
foreach ($relative in $expected) {
    $item = Get-Item -LiteralPath (Join-Path $OutputRoot $relative) -Force
    if ($item.PSIsContainer -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)) {
        throw 'Arquivo inesperado na previa geral.'
    }
}
Write-Output 'GENERAL_PACKAGE_OK'

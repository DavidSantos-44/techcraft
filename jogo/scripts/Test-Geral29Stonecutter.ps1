param([Parameter(Mandatory=$true)][string]$Bins,[switch]$Golem,[switch]$Omen,[switch]$Feather,[string]$FixtureOut)
$ErrorActionPreference='Stop'
$pkg=Join-Path ([IO.Path]::GetTempPath()) ('tc-geral29-stc-'+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pkg|Out-Null;$pkg=(Resolve-Path $pkg).Path
$normal=Join-Path $pkg 'TechCraft-Visual-B.exe';$qaExe=Join-Path $pkg 'TechCraft-QA.exe';$stc=Join-Path $pkg 'TechCraft-Stonecutter.exe'
Copy-Item (Join-Path $Bins 'normal.exe') $normal;Copy-Item (Join-Path $Bins 'qa.exe') $qaExe
$normalHash=(Get-FileHash $normal -Algorithm SHA256).Hash.ToLowerInvariant()
$qaHash=(Get-FileHash $qaExe -Algorithm SHA256).Hash.ToLowerInvariant()
$sha=$env:GITHUB_SHA.ToLowerInvariant();$kind=if($Omen -or $Feather){'previa-geral-30'}else{'previa-geral-29'}
$identity=@{tipo=$kind;fonte=$sha;sha256=$normalHash;sha256_qa=$qaHash}
if($Golem){$identity.qa_golem_repair=$true}
if($Omen){$identity.qa_omen_app=$true}
if($Feather){$identity.qa_feather_room=$true}
$identity|ConvertTo-Json -Compress|Set-Content -Encoding utf8NoBOM (Join-Path $pkg 'previa-manifesto.json')
foreach($file in @('Jogar-Geral.ps1','Jogar-Geral.cmd','Liga-Raiz-Geral.ps1')){Copy-Item (Join-Path 'qa/visual-b' $file) (Join-Path $pkg $file)}
. (Join-Path (Resolve-Path 'qa/visual-b').Path 'Add-Geral29Stonecutter.ps1')
$stage=Add-Geral29Stonecutter $pkg (Join-Path $Bins 'stc.exe') (Join-Path $Bins 'scene.exe')
if($stage.Files.Count -ne 6){throw 'expected six optional files'}
$root=$stage.Root;$world=Join-Path $root 'mundos/qa-cortador-pedra/mundo.dvxl'
$baseHash=(Get-FileHash $world -Algorithm SHA256).Hash.ToLowerInvariant();$baseline=Join-Path $pkg 'baseline-control.dvxl';Copy-Item $world $baseline
$manifest=Geral-Manifest $pkg $normal
$stcHash=$manifest.sha256_stonecutter.ToLowerInvariant()
if($stcHash -eq $normalHash -or $stcHash -eq $qaHash){throw 'third binary identity'}
$src=Join-Path $pkg 'synthetic_java'
function Write-Text($rel,$s){$p=Join-Path $src $rel;New-Item -ItemType Directory -Force (Split-Path $p)|Out-Null;[IO.File]::WriteAllText($p,$s,[Text.UTF8Encoding]::new($false))}
function Write-Png($rel){$p=Join-Path $src $rel;New-Item -ItemType Directory -Force (Split-Path $p)|Out-Null;[IO.File]::WriteAllBytes($p,[Convert]::FromBase64String('iVBORw0KGgoAAAANSUhEUgAAAQAAAAEACAYAAABccqhmAAADu0lEQVR4nO3OIQHAQBAEsfWv6pz1ZQxoQHh2dx/wT6sDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0FkdADqrA0BndQDorA4AndUBoLM6AHRWB4DO6gDQWR0AOqsDQGd1AOisDgCd1QGgszoAdFYHgM7qANBZHQA6qwNAZ3UA6KwOAJ3VAaCzOgB0VgeAzuoA0HmKqzCyPV8N+gAAAABJRU5ErkJggg=='))}
Write-Text 'data/minecraft/recipe/stonecutter.json' '{"type":"minecraft:crafting_shaped","pattern":[" I ","SSS"],"key":{"I":{"item":"minecraft:iron_ingot"},"S":{"item":"minecraft:stone"}},"result":{"id":"minecraft:stonecutter","count":1}}'
Write-Text 'data/minecraft/recipe/qa_stone_bricks.json' '{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:stone"},"result":{"id":"minecraft:stone_bricks","count":1}}'
Write-Text 'data/minecraft/recipe/qa_slab.json' '{"type":"minecraft:stonecutting","ingredient":{"item":"minecraft:purpur_block"},"result":{"id":"minecraft:purpur_slab","count":2}}'
Write-Text 'data/minecraft/loot_table/blocks/stonecutter.json' '{"type":"minecraft:block","pools":[{"bonus_rolls":0,"rolls":1,"conditions":[{"condition":"minecraft:survives_explosion"}],"entries":[{"type":"minecraft:item","name":"minecraft:stonecutter"}]}],"random_sequence":"minecraft:blocks/stonecutter"}'
Write-Text 'data/minecraft/tags/block/mineable/pickaxe.json' '{"values":["minecraft:stonecutter"]}'
foreach($tag in @('mineable/axe','mineable/hoe','mineable/shovel','needs_stone_tool','needs_iron_tool','needs_diamond_tool')){Write-Text "data/minecraft/tags/block/$tag.json" '{"values":[]}'}
Write-Text 'assets/minecraft/blockstates/stonecutter.json' '{"variants":{"facing=north":{"model":"minecraft:block/stonecutter"},"facing=east":{"model":"minecraft:block/stonecutter","y":90},"facing=south":{"model":"minecraft:block/stonecutter","y":180},"facing=west":{"model":"minecraft:block/stonecutter","y":270}}}'
Write-Text 'assets/minecraft/models/block/stonecutter.json' '{"textures":{"top":"minecraft:block/stonecutter_top","side":"minecraft:block/stonecutter_side","bottom":"minecraft:block/stonecutter_bottom","saw":"minecraft:block/stonecutter_saw"},"elements":[{"from":[0,0,0],"to":[16,9,16],"faces":{"up":{"texture":"#top"},"down":{"texture":"#bottom"},"north":{"texture":"#side"},"south":{"texture":"#side"},"west":{"texture":"#side"},"east":{"texture":"#side"}}},{"from":[2,9,4],"to":[6,12,12],"faces":{"east":{"texture":"#saw"},"west":{"texture":"#saw"}}}]}'
Write-Png 'assets/minecraft/textures/gui/container/stonecutter.png'
foreach($tile in @('top','side','bottom','saw')){Write-Png "assets/minecraft/textures/block/stonecutter_$tile.png"}
foreach($tile in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still','jungle_log_top','acacia_log_top')){Write-Png "assets/minecraft/textures/block/$tile.png"}
Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $pkg 'local.zip')
$jar=Join-Path $pkg 'local.jar';Move-Item (Join-Path $pkg 'local.zip') $jar
$jarHash=(Get-FileHash $jar -Algorithm SHA256).Hash.ToLowerInvariant()
Remove-Item (Join-Path $src 'assets/minecraft/textures/block/stonecutter_saw.png')
Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $pkg 'missing.zip')
$badJar=Join-Path $pkg 'missing.jar';Move-Item (Join-Path $pkg 'missing.zip') $badJar

# Main T root auth-only fixtures (no gameplay/visual claim about their
# content); preserve exact G29 marker names and existing launcher path.
$main=Join-Path $pkg 'qa-end-nativo';New-Item -ItemType Directory -Force (Join-Path $main 'mundos')|Out-Null
function Write-LF($path,$body){New-Item -ItemType Directory -Force (Split-Path $path)|Out-Null;[IO.File]::WriteAllText($path,$body,[Text.UTF8Encoding]::new($false))}
Write-LF (Join-Path $main 'atualizador.txt') "off`n"
foreach($slug in @('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural','qa-pearl-clock','qa-mansao-nativa')){
    $scene=Join-Path $main "mundos/$slug";New-Item -ItemType Directory -Force $scene|Out-Null
    Write-LF (Join-Path $scene 'meta.cfg') "auth-fixture`n";Copy-Item $baseline (Join-Path $scene 'mundo.dvxl')
}
Write-LF (Join-Path $main 'qa-astra-root.txt') "TECHCRAFT QA ASTRA ROOT 1`n"
Write-LF (Join-Path $main 'qa-end-procedural.txt') "TECHCRAFT QA END PROCEDURAL 1`n"
Write-LF (Join-Path $main 'qa-pearl-root.txt') "TECHCRAFT QA PEARL ROOT 1`n"
Write-LF (Join-Path $main 'mundos/qa-pearl-clock/qa-pearl-world.txt') "TECHCRAFT QA PEARL ROOM 1`n"
if($Golem){
    $g=Join-Path $main 'mundos/qa-reparo-golem';New-Item -ItemType Directory -Force $g|Out-Null
    Write-LF (Join-Path $g 'meta.cfg') "auth-fixture`n";Copy-Item $baseline (Join-Path $g 'mundo.dvxl')
    Write-LF (Join-Path $main 'qa-golem-repair-root.txt') "TECHCRAFT QA GOLEM REPAIR ROOT 1`n"
    Write-LF (Join-Path $g 'qa-golem-repair-world.txt') "TECHCRAFT QA GOLEM REPAIR WORLD 1`n"
}
if($Omen){
    $o=Join-Path $main 'mundos/qa-agouro-compartilhado';New-Item -ItemType Directory -Force $o|Out-Null
    Write-LF (Join-Path $o 'meta.cfg') "auth-fixture`n";Copy-Item $baseline (Join-Path $o 'mundo.dvxl')
    Write-LF (Join-Path $main 'qa-omen-app-root.txt') "TECHCRAFT QA OMEN APP ROOT 1`n"
    Write-LF (Join-Path $o 'qa-omen-app-world.txt') "TECHCRAFT QA OMEN APP WORLD 1`n"
}
if($Feather){
    $f=Join-Path $main 'mundos/qa-feather-falling';New-Item -ItemType Directory -Force $f|Out-Null
    Write-LF (Join-Path $f 'meta.cfg') "auth-fixture`n";Copy-Item $baseline (Join-Path $f 'mundo.dvxl')
    Write-LF (Join-Path $f 'LEIA-TESTE.txt') "selector fixture only`n"
    Write-LF (Join-Path $main 'qa-feather-root.txt') "TECHCRAFT QA FEATHER ROOT 1`n"
    Write-LF (Join-Path $f 'qa-feather-room.txt') "TECHCRAFT QA FEATHER ROOM 1`nseed=291211`n"
}
$mainBefore=Geral-WorldSnapshot $main
$env:TECHCRAFT_GERAL_PROVA_ROOT=$pkg
$launcher=Join-Path $pkg 'Jogar-Geral.ps1'
function Clear-Profile {
    Clear-GeralLaunchRoot
    Get-ChildItem Env:|Where-Object {$_.Name -match '^TECHCRAFT_(QA_|END_NAVIO_|NASCENTES_|MALHA_PARCIAL$|ENTITY_FACE_ARRAY$|PERF_)'}|ForEach-Object {Remove-Item "Env:$($_.Name)" -ErrorAction SilentlyContinue}
    $env:TECHCRAFT_UPDATE_URL='off';$env:TECHCRAFT_JAVA_REF=$jar
}
function Run-C($arg,$ok,$pattern){
    $rows=@(& powershell.exe -NoProfile -ExecutionPolicy Bypass -File $launcher -CortadorQA $arg 2>&1)
    $status=$LASTEXITCODE;$rows|ForEach-Object {Write-Host $_}
    if($ok -and ($status -ne 0 -or -not ($rows -cmatch $pattern))){throw "C launcher expected $pattern"}
    if(!$ok -and $status -eq 0){throw 'C unexpectedly accepted'}
}
Clear-Profile
# A half/inherited profile from another room must be stripped by actual C launcher.
$env:TECHCRAFT_QA_END_NATIVO_ROOT=$main;$env:TECHCRAFT_QA_REDSTONE_BLOCK='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$main
$before=Geral-WorldSnapshot $root
Run-C '-CheckOnly' $true 'GENERAL_STONECUTTER_PREFLIGHT_OK'
if((Geral-WorldSnapshot $root) -cne $before){throw 'C CheckOnly wrote worlds'}
$sceneMarker=Join-Path $root 'mundos/qa-cortador-pedra/qa-stonecutter-world.txt'
$sceneRaw=[IO.File]::ReadAllBytes($sceneMarker);Remove-Item -LiteralPath $sceneMarker
Run-C '-CheckOnly' $false '';[IO.File]::WriteAllBytes($sceneMarker,$sceneRaw)
$manifestPath=Join-Path $pkg 'previa-manifesto.json';$manifestRaw=[IO.File]::ReadAllBytes($manifestPath)
$bad=Get-Content -LiteralPath $manifestPath -Raw|ConvertFrom-Json;$bad.sha256_stonecutter=$bad.sha256
$bad|ConvertTo-Json -Depth 100|Set-Content -Encoding utf8NoBOM -LiteralPath $manifestPath
Run-C '-CheckOnly' $false '';[IO.File]::WriteAllBytes($manifestPath,$manifestRaw)
$env:TECHCRAFT_JAVA_REF=$badJar
Run-C '-ProvarProcesso' $false ''
if((Geral-WorldSnapshot $root) -cne $before){throw 'missing local tile modified C save'}
$env:TECHCRAFT_JAVA_REF=$jar
Run-C '-ProvarProcesso' $true 'GENERAL_STONECUTTER_LAUNCH_APP_OK mode=T room=1 disposable=1'
if((Geral-WorldSnapshot $main) -cne $mainBefore){throw 'C changed main T rooms'}
if((Get-FileHash $jar -Algorithm SHA256).Hash.ToLowerInvariant() -ne $jarHash){throw 'local jar changed'}
if((Get-FileHash ([IO.Path]::ChangeExtension($world,'before-stc')) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $baseHash){throw 'legacy backup changed'}
# Actual old Start-GeralGame root binding and exe selection from same
# launcher helper, not a replacement launch implementation.
function Run-Old($r,$mode,$pattern){
    $out=Join-Path $pkg ("old-$mode-out.txt");$err=Join-Path $pkg ("old-$mode-err.txt")
    $g=Start-GeralGame $pkg $normal $r $mode -CheckProcess -Stdout $out -Stderr $err
    $raw=Get-Content -LiteralPath $out -Raw;Write-Host $raw
    if($g.ExitCode -ne 0 -or $raw -cnotmatch $pattern -or $raw -cmatch 'STONECUTTER_RUNTIME_ROOT_OK active=1'){Write-Host (Get-Content -LiteralPath $err -Raw);throw "old profile $mode"}
}
Clear-Profile
$env:TECHCRAFT_QA_END_NATIVO_ROOT=$main;$env:TECHCRAFT_QA_PHANTOM_ROOT=$main
$env:TECHCRAFT_QA_PHANTOM_TIMING='1';$env:TECHCRAFT_QA_PHANTOM_NATURAL='1';$env:TECHCRAFT_QA_ICONES='1'
Run-Old $main 'T' 'ASTRA_PROFILE_PROBE cam=64 cts=6 books=15 recipe=1000'
$mainMarker=Get-Content -LiteralPath (Join-Path $main 'techcraft-geral-root.txt') -Raw
if($mainMarker -cnotmatch "exe_sha256=$qaHash" -or $mainMarker -cnotmatch 'relative=qa-end-nativo'){throw 'main T marker changed'}
if((Geral-WorldSnapshot $main) -cne $mainBefore){throw 'main T check wrote worlds'}
# C marker binds third hash and different relative, not main QA hash.
$cMarker=Get-Content -LiteralPath (Join-Path $root 'techcraft-geral-root.txt') -Raw
if($cMarker -cnotmatch "exe_sha256=$stcHash" -or $cMarker -cnotmatch 'relative=qa-cortador-pedra' -or $cMarker -cmatch $qaHash){throw 'C marker identity'}
function Direct-Refuse($exe,$cwd){
    Push-Location $cwd
    try{$out=@(& $exe '--techcraft-launch-root-check' 2>&1);$status=$LASTEXITCODE;$out|ForEach-Object {Write-Host $_};if($status -eq 0){throw 'foreign executable/capability accepted'}}finally{Pop-Location}
}
# Main T executable cannot inherit C capability or use C root. Third
# executable cannot impersonate main T; ordinary binaries have no runtime.
$env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$root
Direct-Refuse $qaExe $main
Clear-Profile;$env:TECHCRAFT_GERAL_LAUNCH_MODE='T';$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root
$env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$root
Direct-Refuse $qaExe $root;Direct-Refuse $normal $root
Clear-Profile;$env:TECHCRAFT_GERAL_LAUNCH_MODE='T';$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$main
$env:TECHCRAFT_QA_END_NATIVO_ROOT=$main;$env:TECHCRAFT_QA_PHANTOM_ROOT=$main
$env:TECHCRAFT_QA_PHANTOM_TIMING='1';$env:TECHCRAFT_QA_PHANTOM_NATURAL='1';$env:TECHCRAFT_QA_ICONES='1'
Direct-Refuse $stc $main
foreach($mode in @('N','S')){
    Clear-Profile;$rel=if($mode -eq 'N'){'mundo-livre'}else{'mundo-nascentes-piloto'}
    $r=Join-Path $pkg $rel;New-Item -ItemType Directory -Force (Join-Path $r 'mundos')|Out-Null;Write-LF (Join-Path $r 'atualizador.txt') "off`n"
    if($mode -eq 'N'){$env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1';$env:TECHCRAFT_END_NAVIO_EXIGIR='1'}else{$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'}
    Run-Old $r $mode 'ASTRA_PROFILE_PROBE cam=0 cts=0 books=0 recipe=0'
    $env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$r;Direct-Refuse $normal $r
}
$pair=Join-Path $pkg 'malha-ab-0123456789abcdef0123456789abcdef';New-Item -ItemType Directory -Force $pair|Out-Null
Write-LF (Join-Path $pair 'identidade.txt') "exe_sha256=$normalHash`njava_sha256=$jarHash`nsave_inicial_sha256=$baseHash"
foreach($side in @('A','B')){
    Clear-Profile;$mode="M-$side";$r=Join-Path $pair $side;$scene=Join-Path $r 'mundos/fixture';New-Item -ItemType Directory -Force $scene|Out-Null
    Copy-Item $baseline (Join-Path $scene 'mundo.dvxl');Write-LF (Join-Path $r 'atualizador.txt') "off`n"
    $env:TECHCRAFT_QA_MALHA_AB_ROOT=$r;$env:TECHCRAFT_QA_MALHA_AB_MODE=$side
    if($side -eq 'B'){foreach($flag in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Set-Item "Env:$flag" '1'}}
    Run-Old $r $mode 'ASTRA_PROFILE_PROBE cam=0 cts=0 books=0 recipe=0'
    $env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$r;Direct-Refuse $normal $r
}
Clear-Profile
# Third executable invoked without an authenticated mode is ordinary/off.
Push-Location $pkg
try{$rows=@(& $stc '--techcraft-launch-root-check' 2>&1);$s=$LASTEXITCODE;$rows|ForEach-Object {Write-Host $_};if($s -ne 0 -or -not ($rows -cmatch 'STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0')){throw 'third normal off'}}finally{Pop-Location}
if((Geral-WorldSnapshot $main) -cne $mainBefore){throw 'old T worlds changed'}
if($FixtureOut){
    if(Test-Path -LiteralPath $FixtureOut){throw 'Stonecutter fixture output must be new'}
    Copy-Item -LiteralPath $jar -Destination $FixtureOut
    if((Get-FileHash -LiteralPath $FixtureOut).Hash.ToLowerInvariant() -cne $jarHash){throw 'Synthetic C fixture copy changed'}
}
Write-Output 'GENERAL29_STONECUTTER_CONSOLIDATED_OK launcher_C=1 third_hash=1 T_main=1 N=1 S=1 M_A=1 M_B=1 normal_off=1 cross_exe_refused=4 cross_modes_refused=4 scene_marker_refused=1 duplicate_hash_refused=1 local_missing_refused=1 main_worlds_unchanged=1 legacy_backup=1 local_unchanged=1'
$global:LASTEXITCODE=0

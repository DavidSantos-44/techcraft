$ErrorActionPreference='Stop'
$pkg=Join-Path ([System.IO.Path]::GetTempPath()) ("tc-stonecutter-runtime-"+[guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Path $pkg|Out-Null
$pkg=(Resolve-Path $pkg).Path
$exe=Join-Path $pkg 'techcraft.exe'
Copy-Item 'target/debug/jogo-voxel-david.exe' $exe
$sha=$env:GITHUB_SHA.ToLowerInvariant()
$exeHash=(Get-FileHash $exe -Algorithm SHA256).Hash.ToLowerInvariant()
$kind='previa-geral-23' # synthetic launch-root test manifest, never a preview package
@{tipo=$kind;fonte=$sha;sha256=$exeHash}|ConvertTo-Json -Compress|Set-Content -Encoding utf8NoBOM (Join-Path $pkg 'previa-manifesto.json')
$root=Join-Path $pkg 'qa-end-nativo'
cargo run --locked --features qa-stonecutter-runtime --example qa_stonecutter_scene -- $root
if($LASTEXITCODE -ne 0){throw 'prepare scene'}
$root=(Resolve-Path $root).Path
$world=Join-Path $root 'mundos/qa-cortador-pedra/mundo.dvxl'
$baseHash=(Get-FileHash $world -Algorithm SHA256).Hash.ToLowerInvariant()
$baseCopy=Join-Path $pkg 'baseline.dvxl';Copy-Item $world $baseCopy
function Write-Marker($r,$mode,$rel){
    New-Item -ItemType Directory -Force (Join-Path $r 'mundos')|Out-Null
    "off"|Set-Content -Encoding utf8NoBOM (Join-Path $r 'atualizador.txt')
    "TECHCRAFT GERAL ROOT 1`nmode=$mode`ntipo=$kind`nsource=$sha`nexe_sha256=$exeHash`nrelative=$rel"|Set-Content -Encoding utf8NoBOM (Join-Path $r 'techcraft-geral-root.txt')
}
Write-Marker $root 'T' 'qa-end-nativo'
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
Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $pkg 'local.zip')
$jar=Join-Path $pkg 'local.jar';Move-Item (Join-Path $pkg 'local.zip') $jar
$jarHash=(Get-FileHash $jar -Algorithm SHA256).Hash.ToLowerInvariant()
Remove-Item (Join-Path $src 'assets/minecraft/textures/block/stonecutter_saw.png')
Compress-Archive -Path (Join-Path $src '*') -DestinationPath (Join-Path $pkg 'missing.zip')
$badJar=Join-Path $pkg 'missing.jar';Move-Item (Join-Path $pkg 'missing.zip') $badJar
function Clear-Launch{
    Get-ChildItem Env:|Where-Object {$_.Name -match '^TECHCRAFT_(QA_|GERAL_LAUNCH_|END_NAVIO_|NASCENTES_|MALHA_PARCIAL$|ENTITY_FACE_ARRAY$|PERF_)'}|ForEach-Object {Remove-Item "Env:$($_.Name)" -ErrorAction SilentlyContinue}
    $env:TECHCRAFT_UPDATE_URL='off';$env:TECHCRAFT_JAVA_REF=$jar
}
function Bind($r,$mode){Clear-Launch;$env:TECHCRAFT_GERAL_LAUNCH_MODE=$mode;$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$r}
function Bind-T($pair){Bind $root 'T';$env:TECHCRAFT_QA_END_NATIVO_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_ROOT=$root;$env:TECHCRAFT_QA_PHANTOM_TIMING='1';$env:TECHCRAFT_QA_PHANTOM_NATURAL='1';$env:TECHCRAFT_QA_ICONES='1';if($pair){$env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$root}}
function Run-Check($cwd,$arg,$ok,$pattern){
    Push-Location $cwd
    try{$o=@(& $exe $arg 2>&1);$status=$LASTEXITCODE;$o|ForEach-Object {Write-Host $_}
        if($ok -and ($status -ne 0 -or -not ($o -cmatch $pattern))){throw "expected proof: $pattern"}
        if(!$ok -and $status -eq 0){throw "unexpected acceptance"}
        return ($o -join "`n")
    }finally{Pop-Location}
}
Clear-Launch
$off=Run-Check $pkg '--techcraft-launch-root-check' $true 'STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0'
$offLayers=[int]([regex]::Match(($off -join "`n"),'STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0 layers=(\d+)').Groups[1].Value)
Bind-T $false
Run-Check $root '--techcraft-launch-root-check' $true 'STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0'|Out-Null
$env:TECHCRAFT_QA_STONECUTTER='1'
Run-Check $root '--techcraft-launch-root-check' $false ''|Out-Null
Bind-T $true
$on=Run-Check $root '--techcraft-launch-root-check' $true 'STONECUTTER_RUNTIME_ROOT_OK active=1 item=1 block=1 recipe=1'
$onLayers=[int]([regex]::Match(($on -join "`n"),'STONECUTTER_RUNTIME_ROOT_OK active=1 item=1 block=1 recipe=1 layers=(\d+)').Groups[1].Value)
if($onLayers -ne $offLayers+4){throw 'atlas append'}
$env:TECHCRAFT_JAVA_REF=$badJar
Run-Check $root '--techcraft-launch-root-check' $false ''|Out-Null
Bind-T $true
Run-Check $root '--techcraft-stonecutter-process-proof' $true 'STONECUTTER_PROCESS_APP_OK craft=1 actual_ui=1 placed=1 cut=1 break=1 wooden_wear=1 ground_reopens=2 raw_refused=1 offhand_refused=2 creative_refused=1 foreign_refused=1 create_refused=1 ordinary_place_refused=2 room=1'|Out-Null
if((Get-FileHash $jar -Algorithm SHA256).Hash.ToLowerInvariant() -ne $jarHash){throw 'local jar changed'}
if((Get-FileHash ([IO.Path]::ChangeExtension($world,'before-stc')) -Algorithm SHA256).Hash.ToLowerInvariant() -ne $baseHash){throw 'base save changed'}
foreach($mode in @('N','S')){
    $rel=if($mode -eq 'N'){'mundo-livre'}else{'mundo-nascentes-piloto'}
    $r=Join-Path $pkg $rel;Write-Marker $r $mode $rel;$r=(Resolve-Path $r).Path;Bind $r $mode
    if($mode -eq 'N'){$env:TECHCRAFT_END_NAVIO_NOVOS_MUNDOS='1';$env:TECHCRAFT_END_NAVIO_EXIGIR='1'}else{$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1'}
    Run-Check $r '--techcraft-launch-root-check' $true 'STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0'|Out-Null
    $env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$r
    Run-Check $r '--techcraft-launch-root-check' $false ''|Out-Null
}
$pair='malha-ab-0123456789abcdef0123456789abcdef'
$pairDir=Join-Path $pkg $pair;New-Item -ItemType Directory -Force $pairDir|Out-Null
"exe_sha256=$exeHash`njava_sha256=$jarHash`nsave_inicial_sha256=$baseHash"|Set-Content -Encoding utf8NoBOM (Join-Path $pairDir 'identidade.txt')
foreach($side in @('A','B')){
    $mode="M-$side";$r=Join-Path $pairDir $side;Write-Marker $r $mode "$pair/$side";$r=(Resolve-Path $r).Path
    $mworld=Join-Path $r 'mundos/fixture';New-Item -ItemType Directory -Force $mworld|Out-Null;Copy-Item $baseCopy (Join-Path $mworld 'mundo.dvxl')
    Bind $r $mode;$env:TECHCRAFT_QA_MALHA_AB_ROOT=$r;$env:TECHCRAFT_QA_MALHA_AB_MODE=$side
    if($side -eq 'B'){foreach($flag in @('TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Set-Item "Env:$flag" '1'}}
    Run-Check $r '--techcraft-launch-root-check' $true 'STONECUTTER_RUNTIME_ROOT_OK active=0 item=0 block=0 recipe=0'|Out-Null
    $env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_STONECUTTER_ROOT=$r
    Run-Check $r '--techcraft-launch-root-check' $false ''|Out-Null
}
Clear-Launch
Write-Output "STONECUTTER_RUNTIME_MATRIX_OK T=1 T_off=1 normal=1 N=1 S=1 M_A=1 M_B=1 half_pair=1 missing_tile=1 foreign_modes_refused=4 atlas_append=4 local_unchanged=1 backup=1"

$global:LASTEXITCODE=0

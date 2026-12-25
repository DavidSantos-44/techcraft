# Optional signed T only. Normal direct launch does not invoke this script.
# Uses an existing local version pin, never copies/downloads Java assets.
param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
Clear-GeralLaunchRoot
Add-Type -AssemblyName System.IO.Compression.FileSystem

function Validated-Pin([string]$pin){
    if(-not(Test-Path -LiteralPath $pin -PathType Leaf)){return}
    try{
        $pin=Geral-Real $pin $false
        $ref=Get-Content -LiteralPath $pin -Raw|ConvertFrom-Json
        if($ref.sha256 -notmatch '^[a-fA-F0-9]{64}$' -or -not [IO.Path]::IsPathRooted([string]$ref.path)){return}
        $jar=Geral-Real $ref.path $false
        if([IO.Path]::GetExtension($jar) -ine '.jar' -or (Get-FileHash -LiteralPath $jar -Algorithm SHA256).Hash -ine $ref.sha256){return}
        $zip=[IO.Compression.ZipFile]::OpenRead($jar)
        try{
            foreach($name in @('stone','dirt','grass_block_top','grass_block_side','sand','gravel','oak_log','oak_leaves','water_still')){
                if($null -eq $zip.GetEntry("assets/minecraft/textures/block/$name.png")){return}
            }
            return $jar
        }finally{$zip.Dispose()}
    }catch{return}
}

$package=Geral-Real $PSScriptRoot $true
$exe=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$root=Geral-Real (Join-Path $package 'qa-end-nativo') $true
$m=Geral-Manifest $package $exe 'T'
if($m.tipo -cne 'previa-geral-39' -or $m.qa_golem_creation -ne $true -or $m.qa_grindstone_room -ne $true){throw 'Este pacote não declarou as salas Geral39.'}
$java=Validated-Pin (Join-Path $package 'java-local.json')
if(-not $java){
    $places=@((Split-Path -Parent $package))
    if($env:USERPROFILE){$places+=Join-Path $env:USERPROFILE 'Downloads'}
    foreach($place in ($places | Select-Object -Unique)){
        if(-not(Test-Path -LiteralPath $place -PathType Container)){continue}
        foreach($folder in (Get-ChildItem -LiteralPath $place -Directory -Filter 'techcraft-bancada-texturas-ab-java-local-02ac257*' -ErrorAction SilentlyContinue)){
            $java=Validated-Pin (Join-Path $folder.FullName 'Resultados/referencia-java.json')
            if($java){break}
        }
        if($java){break}
    }
}
if(-not $java){throw 'Testes T: referência Java local com SHA válido não encontrada (java-local.json ou referência A/B). O TechCraft normal pode ser aberto sem esse arquivo.'}
# Remove ambient QA/profile flags instead of accidentally inheriting another room.
Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:"+$_.Name)}
foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){
    Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue
}
$env:TECHCRAFT_UPDATE_URL='off'
$env:TECHCRAFT_JAVA_REF=$java
$env:TECHCRAFT_QA_END_NATIVO_ROOT=$root
$env:TECHCRAFT_QA_PHANTOM_ROOT=$root
$env:TECHCRAFT_QA_PHANTOM_TIMING='1'
$env:TECHCRAFT_QA_PHANTOM_NATURAL='1'
$env:TECHCRAFT_QA_ICONES='1'
# Existing external texture pack override stays explicit, even if selected off.
Set-GeralLaunchRoot $package $exe $root 'T'
Push-Location -LiteralPath $root
try{
    if($CheckOnly){& $exe '--techcraft-launch-root-check'}else{& $exe}
    if($LASTEXITCODE -ne 0){throw "TechCraft T recusado (código $LASTEXITCODE)."}
}finally{Pop-Location;Clear-GeralLaunchRoot}

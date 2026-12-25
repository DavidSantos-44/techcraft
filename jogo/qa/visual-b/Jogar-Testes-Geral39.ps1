# Optional signed T only. Normal direct launch does not invoke this script.
# Uses an existing local version pin, never copies/downloads Java assets.
param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
Clear-GeralLaunchRoot
# Same resolver is used by optional K performance profile; normal direct
# startup does not need it, and no Java file is copied or fetched.
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
$package=Geral-Real $PSScriptRoot $true
$exe=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$root=Geral-Real (Join-Path $package 'qa-end-nativo') $true
$m=Geral-Manifest $package $exe 'T'
if($m.tipo -ceq 'previa-geral-46'){if($m.qa_focus_only -ne $true){throw 'Geral46 focada inválida.'}}elseif($m.tipo -cnotin @('previa-geral-39','previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -or $m.qa_golem_creation -ne $true -or $m.qa_grindstone_room -ne $true){throw 'Este pacote não declarou as salas Geral39.'}
$java=Resolve-Geral39Java $package -CheckOnly:$CheckOnly
if(-not $java){throw 'Java local não encontrado; os testes T precisam do JAR da sua instalação. O jogo normal continua disponível.'}
# Remove ambient QA/profile flags instead of accidentally inheriting another room.
Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:"+$_.Name)}
foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){
    Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue
}
$env:TECHCRAFT_UPDATE_URL='off'
$env:JOGO_SEM_PAUSA='1'
$texture=Join-Path $package 'textures.zip'
if(Test-Path -LiteralPath $texture -PathType Leaf){$env:TEXTURAS_MINECRAFT=$texture}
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

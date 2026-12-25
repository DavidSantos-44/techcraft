# Only the signed E room. Read original local data; never download/copy it.
param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
Clear-GeralLaunchRoot
$package=Geral-Real $PSScriptRoot $true
$exe=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$root=Geral-Real (Join-Path $package 'qa-end-procedural') $true
$m=Get-Content -LiteralPath (Geral-Real (Join-Path $package 'previa-manifesto.json') $false) -Raw|ConvertFrom-Json
$fields=@('tipo','fonte','sha256','qa_focus_only','qa_end_java','qa_end_small_islands','qa_end_chorus','qa_end_panorama','qa_end_local_sky','atualizador','mundos')
$actual=@($m.PSObject.Properties.Name)
if($actual.Count -ne $fields.Count -or @($actual|Where-Object {$_ -cnotin $fields}).Count -ne 0 -or
   $m.tipo -cne 'previa-geral-50' -or $m.fonte -notmatch '^[a-f0-9]{40}$' -or $m.sha256 -notmatch '^[a-f0-9]{64}$' -or
   $m.qa_focus_only -isnot [bool] -or -not $m.qa_focus_only -or $m.qa_end_java -isnot [bool] -or -not $m.qa_end_java -or
   $m.qa_end_small_islands -isnot [bool] -or -not $m.qa_end_small_islands -or $m.qa_end_chorus -isnot [bool] -or -not $m.qa_end_chorus -or $m.qa_end_panorama -isnot [bool] -or -not $m.qa_end_panorama -or $m.qa_end_local_sky -isnot [bool] -or -not $m.qa_end_local_sky -or $m.atualizador -cne 'off' -or $m.mundos -ne 1 -or (Geral-FileHash -LiteralPath $exe).Hash -ine $m.sha256){throw 'Manifesto Geral50 focado inválido.'}
$java=Resolve-Geral39Java $package -CheckOnly:$CheckOnly
if(-not $java){throw 'Instalação Java local não encontrada. Use a opção 0 para indicar seu JAR original.'}
Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object{Remove-Item -LiteralPath ("Env:"+$_.Name)}
foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){
    Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue
}
$env:TECHCRAFT_UPDATE_URL='off'
$env:JOGO_SEM_PAUSA='1'
$texture=Join-Path $package 'textures.zip'
if(Test-Path -LiteralPath $texture -PathType Leaf){$env:TEXTURAS_MINECRAFT=$texture}
$env:TECHCRAFT_JAVA_REF=$java
$env:TECHCRAFT_GERAL_LAUNCH_MODE='E'
$env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root
$env:TECHCRAFT_QA_END_JAVA='1'
$env:TECHCRAFT_QA_END_JAVA_ROOT=$root
Push-Location -LiteralPath $root
try{
    if($CheckOnly){& $exe '--techcraft-launch-root-check'}
    else{
        & $exe '--techcraft-end-java-prepare'
        if($LASTEXITCODE -ne 0){throw 'Não foi possível preparar o End usando o JAR local. Nenhum mundo comum foi alterado.'}
        & $exe
    }
    if($LASTEXITCODE -ne 0){throw "TechCraft End procedural recusado (código $LASTEXITCODE)."}
}finally{Pop-Location;Clear-GeralLaunchRoot;Remove-Item Env:TECHCRAFT_QA_END_JAVA,Env:TECHCRAFT_QA_END_JAVA_ROOT -ErrorAction SilentlyContinue}

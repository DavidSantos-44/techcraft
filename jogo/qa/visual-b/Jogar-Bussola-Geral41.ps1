# Optional R, independent from N/T/K/C. Reads only local Java art.
param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
Clear-GeralLaunchRoot
$package=Geral-Real $PSScriptRoot $true
$normal=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$manifest=Geral-Manifest $package $normal 'N'
if($manifest.tipo -cnotin @('previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45','previa-geral-46') -or $null -eq $manifest.PSObject.Properties['sha256_recovery']){throw 'Sala R não declarada.'}
$root=Geral-Real (Join-Path $package 'qa-bussola-recuperacao') $true
$exe=Select-GeralExecutable $package $normal 'R'
$java=Resolve-Geral39Java $package -CheckOnly:$CheckOnly
if(-not $java){throw 'Sala R exige um JAR da sua instalação Java com todos os frames da bússola. Os outros modos continuam disponíveis.'}
Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:"+$_.Name)}
foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue}
$env:TECHCRAFT_UPDATE_URL='off'
$env:JOGO_SEM_PAUSA='1'
$env:TECHCRAFT_JAVA_REF=$java
$env:TECHCRAFT_QA_RECOVERY_COMPASS='1'
$env:TECHCRAFT_QA_RECOVERY_ROOT=$root
Set-GeralLaunchRoot $package $normal $root 'R'
Push-Location -LiteralPath $root
try{
    if($CheckOnly){& $exe '--techcraft-launch-root-check'}else{& $exe}
    if($LASTEXITCODE -ne 0){throw "TechCraft R recusado (código $LASTEXITCODE)."}
}finally{Pop-Location;Clear-GeralLaunchRoot;Remove-Item Env:TECHCRAFT_QA_RECOVERY_COMPASS,Env:TECHCRAFT_QA_RECOVERY_ROOT -ErrorAction SilentlyContinue}

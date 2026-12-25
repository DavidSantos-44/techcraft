# Optional L, same consolidated package. Reads only the player's Java archive.
param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
. (Join-Path $PSScriptRoot 'Liga-Estante-Geral40.ps1')
Clear-GeralShelfLaunchRoot
$package=Geral-Real $PSScriptRoot $true
$normal=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$java=Resolve-Geral39Java $package -CheckOnly:$CheckOnly
if(-not $java){throw 'Sala L exige JAR Java local com os modelos da estante. Os outros modos continuam disponíveis.'}
$binding=Set-GeralShelfLaunchRoot $package $normal $java
$env:JOGO_SEM_PAUSA='1'
Push-Location -LiteralPath $binding.Root
try{
    if($CheckOnly){& $binding.Exe '--techcraft-launch-root-check'}else{& $binding.Exe}
    if($LASTEXITCODE -ne 0){throw "TechCraft L recusado (código $LASTEXITCODE)."}
}finally{Pop-Location;Clear-GeralShelfLaunchRoot}

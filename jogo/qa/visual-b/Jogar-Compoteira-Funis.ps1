param([switch]$CheckOnly)
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'Resolve-Java-Geral39.ps1')
. (Join-Path $PSScriptRoot 'Liga-Compoteira-Funis.ps1')
Clear-GeralComposterHopperLaunchRoot
$package=Geral-Real $PSScriptRoot $true
$normal=Geral-Real (Join-Path $package 'TechCraft.exe') $false
$java=Resolve-Geral39Java $package -CheckOnly:$CheckOnly
if(-not $java){throw 'Sala P exige JAR Java local com modelos da compoteira. Os outros modos continuam disponíveis.'}
$binding=Set-GeralComposterHopperLaunchRoot $package $normal $java
$preflight=$false
$env:JOGO_SEM_PAUSA='1'
Push-Location -LiteralPath $binding.Root
try{
    & $binding.Exe '--techcraft-launch-root-check'
    if($LASTEXITCODE -ne 0){throw "Compoteira recusada (código $LASTEXITCODE)."}
    $preflight=$true
    if(-not $CheckOnly){& $binding.Exe;if($LASTEXITCODE -ne 0){throw "Compoteira recusada (código $LASTEXITCODE)."}}
}finally{
    Pop-Location
    if(-not $preflight -and $binding.NewPin -and (Test-Path -LiteralPath $binding.Pin) -and (Get-Content -LiteralPath $binding.Pin -Raw).Trim() -ceq $binding.Digest){Remove-Item -LiteralPath $binding.Pin}
    Clear-GeralComposterHopperLaunchRoot
}

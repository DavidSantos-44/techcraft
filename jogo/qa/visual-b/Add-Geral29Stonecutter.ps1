# Optional Geral29 dedicated Stonecutter profile. Called only by package
# CI after the ordinary dual manifest exists, before final file inventory.
# No asset jar or preparer executable is distributed.
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
function Add-Geral29Stonecutter([string]$OutputRoot,[string]$StonecutterExe,[string]$StonecutterSceneExe) {
    if($env:GITHUB_ACTIONS -cne 'true'){throw 'Montagem Cortador somente CI.'}
    $package=Geral-Real $OutputRoot $true
    $normal=Geral-Real (Join-Path $package 'TechCraft-Visual-B.exe') $false
    $m=Geral-Manifest $package $normal
    if($m.tipo -cnotin @('previa-geral-29','previa-geral-30','previa-geral-31','previa-geral-32') -or $null -eq $m.PSObject.Properties['sha256_qa'] -or $null -ne $m.PSObject.Properties['sha256_stonecutter']){throw 'Montagem exige manifesto dual Geral29/30 sem Cortador anterior.'}
    $source=Geral-Real $StonecutterExe $false;$prep=Geral-Real $StonecutterSceneExe $false
    $target=Join-Path $package 'TechCraft-Stonecutter.exe';$root=Join-Path $package 'qa-cortador-pedra'
    if((Test-Path -LiteralPath $target) -or (Test-Path -LiteralPath $root)){throw 'Montagem Cortador exige destino novo.'}
    $sha=(Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash
    if($sha -ieq $m.sha256 -or $sha -ieq $m.sha256_qa){throw 'Binário Cortador deve ser distinto do normal e QA.'}
    Copy-Item -LiteralPath $source -Destination $target
    $rows=@(& $prep $root);$status=$LASTEXITCODE;$rows|ForEach-Object {Write-Host $_}
    if($status -ne 0 -or -not ($rows -ccontains 'STONECUTTER_SCENE_READY legacy=1 room=1 item_registered=0')){throw 'Preparador Cortador recusado.'}
    $null=Geral-Real $root $true;Assert-GeralStonecutterRoot $root
    $updater=Geral-Real (Join-Path $root 'atualizador.txt') $false
    if((Get-Content -LiteralPath $updater -Raw).Trim() -cne 'off'){throw 'Atualizador Cortador precisa off.'}
    $m|Add-Member -NotePropertyName sha256_stonecutter -NotePropertyValue $sha
    $manifest=Join-Path $package 'previa-manifesto.json';$temp=Join-Path $package ('previa-manifesto-stc-'+[guid]::NewGuid().ToString('N')+'.tmp')
    $m|ConvertTo-Json -Depth 100|Set-Content -Encoding utf8 -LiteralPath $temp
    Move-Item -LiteralPath $temp -Destination $manifest -Force
    $null=Geral-Manifest $package $target 'T' -Stonecutter
    $files=@('TechCraft-Stonecutter.exe','qa-cortador-pedra/atualizador.txt','qa-cortador-pedra/qa-stonecutter-root.txt',
        'qa-cortador-pedra/mundos/qa-cortador-pedra/meta.cfg','qa-cortador-pedra/mundos/qa-cortador-pedra/mundo.dvxl',
        'qa-cortador-pedra/mundos/qa-cortador-pedra/qa-stonecutter-world.txt')
    $hashes=@{};foreach($file in $files){$hashes[$file]=(Get-FileHash -LiteralPath (Join-Path $package $file)).Hash}
    Write-Host 'GENERAL29_STONECUTTER_PACKAGE_STAGE_OK files=6 roots=1 updater=off'
    return [pscustomobject]@{Files=$files;Hashes=$hashes;Root=$root;GuideLines=@('C - Cortador de pedra QA: mesma previa, sala T separada. Use ferro central + 3 pedras na bancada, instale, corte e recupere com picareta; salve e reabra. Recursos Java somente da instalação local.')}
}

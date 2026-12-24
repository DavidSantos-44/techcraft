# Optional Geral31 isolated comparator. No worlds/stage IDs are added.
# Requires assembled G31 with valid ordinary executable and existing M preparer.
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
function Add-Geral31MeshBitset([string]$OutputRoot){
    if($env:GITHUB_ACTIONS -cne 'true'){throw 'Montagem bitset somente CI.'}
    $package=Geral-Real $OutputRoot $true
    $normal=Geral-Real (Join-Path $package 'TechCraft-Visual-B.exe') $false
    $m=Geral-Manifest $package $normal
    if($m.tipo -cnotin @('previa-geral-31','previa-geral-32') -or $null -ne $m.PSObject.Properties['qa_mesh_bitset_ab'] -or $null -ne $m.PSObject.Properties['malha_bitset_helper_sha256']){throw 'Bitset exige Geral31 final sem capability anterior.'}
    $prep=Geral-Real (Join-Path $package 'Preparar-Malha-AB.exe') $false
    Assert-GeralHelper $package $prep 'malha_preparador_sha256' $m
    $oldHelper=Geral-Real (Join-Path $package 'Jogar-Malha-AB.ps1') $false
    Assert-GeralHelper $package $oldHelper 'malha_helper_sha256' $m
    $helperName='Jogar-Malha-Bitset-AB.ps1'
    $source=Geral-Real (Join-Path $PSScriptRoot $helperName) $false
    $target=Join-Path $package $helperName
    if(Test-Path -LiteralPath $target){throw 'Bitset helper já existe.'}
    $manifest=Join-Path $package 'previa-manifesto.json'
    $original=[IO.File]::ReadAllBytes($manifest)
    $temp=Join-Path $package ('previa-manifesto-bitset-'+[guid]::NewGuid().ToString('N')+'.tmp')
    try{
        Copy-Item -LiteralPath $source -Destination $target
        $hash=(Get-FileHash -LiteralPath $target -Algorithm SHA256).Hash
        $m|Add-Member -NotePropertyName qa_mesh_bitset_ab -NotePropertyValue $true
        $m|Add-Member -NotePropertyName malha_bitset_helper_sha256 -NotePropertyValue $hash
        $m|ConvertTo-Json -Depth 100|Set-Content -Encoding utf8 -LiteralPath $temp
        Move-Item -LiteralPath $temp -Destination $manifest -Force
        $id=Geral-Manifest $package $normal
        Assert-GeralHelper $package $target 'malha_bitset_helper_sha256' $id
        Assert-GeralHelper $package $oldHelper 'malha_helper_sha256' $id
        Assert-GeralHelper $package $prep 'malha_preparador_sha256' $id
    }catch{
        [IO.File]::WriteAllBytes($manifest,$original)
        Remove-Item -LiteralPath $target -Force -ErrorAction SilentlyContinue
        Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
        throw
    }
    Write-Host 'GERAL31_MESH_BITSET_PACKAGE_STAGE_OK files=1 roots=0 worlds=0 default=0'
    return [pscustomobject]@{Files=@($helperName);Hashes=@{$helperName=$hash};GuideLines=@('B - Malha bitset B0/B1: compare somente bitset, duas cópias idênticas da cena e configuração Bonito raio 6/sombra 1280; não mova a câmera nem F3. Aguarde 120 amostras e 12 edições automáticas em cada janela; guarde os dois resultado-malha.txt. M - Malha A/B continua como antes.')}
}

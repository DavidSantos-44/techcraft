# Optional native TrialVisual scene in the exact disposable G32 T package.
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot 'prepare-trial-visual-scene.ps1')
function Add-Geral32TrialVisual([string]$OutputRoot,[string]$Stage){
    if($env:GITHUB_ACTIONS -cne 'true'){throw 'Montagem TrialVisual somente CI.'}
    $package=Geral-Real $OutputRoot $true
    $normal=Geral-Real (Join-Path $package 'TechCraft-Visual-B.exe') $false
    $m=Geral-Manifest $package $normal
    if($m.tipo -cne 'previa-geral-32' -or $m.qa_omen_app -ne $true -or $null -ne $m.PSObject.Properties['qa_trial_visual14'] -or $null -ne $m.PSObject.Properties['trial_visual_manifest_sha256']){throw 'TrialVisual exige Geral32 dual Omen sem capability anterior.'}
    $target=Geral-Real (Join-Path $package 'qa-end-nativo') $true
    $manifest=Join-Path $package 'previa-manifesto.json'
    $original=[IO.File]::ReadAllBytes($manifest)
    $temp=Join-Path $package ('previa-manifesto-visual-'+[guid]::NewGuid().ToString('N')+'.tmp')
    $paths=@(Get-TrialVisualSceneFiles)+@('trial-visual-manifest.sha256')
    foreach($rel in @('qa-omen-visual14-root.txt','mundos/qa-agouro-visual-14','trial-visual-manifest.sha256')){if(Test-Path -LiteralPath (Join-Path $target $rel)){throw "TrialVisual package collision $rel"}}
    try{
        $stageResult=Copy-TrialVisualSceneToT $Stage $target
        if($stageResult.Worlds.Count -ne 1 -or $stageResult.Hashes.Count -ne 4){throw 'Stage TrialVisual incompleto.'}
        $m|Add-Member -NotePropertyName qa_trial_visual14 -NotePropertyValue $true
        $m|Add-Member -NotePropertyName trial_visual_manifest_sha256 -NotePropertyValue $stageResult.ManifestSha256
        $m|ConvertTo-Json -Depth 100|Set-Content -Encoding utf8 -LiteralPath $temp
        Move-Item -LiteralPath $temp -Destination $manifest -Force
        $id=Geral-Manifest $package $normal
        if($id.qa_trial_visual14 -ne $true -or $id.trial_visual_manifest_sha256 -cne $stageResult.ManifestSha256){throw 'Manifesto TrialVisual divergente.'}
        $hashes=@{}
        foreach($rel in $paths){
            $expected=if($rel -ceq 'trial-visual-manifest.sha256'){$stageResult.ManifestSha256}else{$stageResult.Hashes[$rel]}
            $hash=(Get-FileHash -LiteralPath (Join-Path $target $rel) -Algorithm SHA256).Hash.ToLowerInvariant()
            if($hash -cne $expected){throw "TrialVisual package SHA mismatch $rel"}
            $hashes["qa-end-nativo/$rel"]=$hash
        }
    }catch{
        [IO.File]::WriteAllBytes($manifest,$original)
        Remove-Item -LiteralPath $temp -Force -ErrorAction SilentlyContinue
        foreach($rel in @('qa-omen-visual14-root.txt','mundos/qa-agouro-visual-14','trial-visual-manifest.sha256')){Remove-Item -LiteralPath (Join-Path $target $rel) -Force -Recurse -ErrorAction SilentlyContinue}
        throw
    }
    Write-Host 'GERAL32_TRIAL_VISUAL_PACKAGE_STAGE_OK files=5 worlds=1 old_root_preserved=1'
    [pscustomobject]@{Files=@($paths|ForEach-Object{"qa-end-nativo/$_"});Hashes=$hashes;GuideLines=@('T > QA Agouro Visual 14: teste visibilidade com parede de pedra versus vidro, agouro, relógio e cofres do cenário; coloque uma barreira e salve/reabra. O cenário novo é independente do agouro compartilhado anterior.')}
}

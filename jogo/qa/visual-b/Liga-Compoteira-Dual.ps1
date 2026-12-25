# Dedicated P binding. No source downloads and no save changes.
function Clear-GeralComposterDualLaunchRoot {
    Clear-GeralLaunchRoot
    Remove-Item Env:TECHCRAFT_QA_COMPOSTER,Env:TECHCRAFT_QA_COMPOSTER_ROOT -ErrorAction SilentlyContinue
}
function Set-GeralComposterDualLaunchRoot([string]$package,[string]$normal,[string]$java) {
    $package=Geral-Real $package $true
    $normal=Geral-Real $normal $false
    $m=Geral-Manifest $package $normal 'N'
    if($m.tipo -cnotin @('previa-geral-43','previa-geral-44','previa-geral-45') -or $null -eq $m.PSObject.Properties['sha256_composter'] -or $m.qa_composter_dual -isnot [bool] -or -not $m.qa_composter_dual){throw 'Compoteira dupla exige a capability P explícita.'}
    $name=if([IO.Path]::GetExtension($normal) -ieq '.exe'){'TechCraft-Composter.exe'}else{'TechCraft-Composter'}
    $selected=Geral-Real (Join-Path $package $name) $false
    $null=Geral-Manifest $package $selected 'P'
    $root=Geral-Real (Join-Path $package 'qa-compoteira') $true
    Geral-Tree $root
    $worlds=Geral-Real (Join-Path $root 'mundos') $true
    $a=Geral-Real (Join-Path $worlds 'qa-compoteira-tempo') $true
    $b=Geral-Real (Join-Path $worlds 'qa-compoteira-funis') $true
    $entries=@(Get-ChildItem -LiteralPath $worlds -Force)
    if($entries.Count -ne 2 -or @($entries|Where-Object {$_.FullName -in @($a,$b)}).Count -ne 2){throw 'Compoteira dupla exige exatamente as duas salas P.'}
    foreach($scene in @($a,$b)){foreach($file in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $file) $false}}
    foreach($spec in @(@('qa-compoteira-tempo-root.txt',"TECHCRAFT CPS2 QA ROOT`n"),@('mundos/qa-compoteira-tempo/qa-compoteira-tempo-world.txt',"TECHCRAFT CPS2 QA ROOM`n"),@('qa-compoteira-funis-root.txt',"TECHCRAFT CPS3 QA ROOT`n"),@('mundos/qa-compoteira-funis/qa-compoteira-funis-world.txt',"TECHCRAFT CPS3 QA ROOM`n"))){
        $path=Geral-Real (Join-Path $root $spec[0]) $false
        if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Compoteira dupla: marker incorreto.'}
    }
    $updater=Geral-Real (Join-Path $root 'atualizador.txt') $false
    if((Get-Content -LiteralPath $updater -Raw).Trim() -cne 'off'){throw 'Compoteira exige atualizador off.'}
    $marker=Geral-Real (Join-Path $root 'techcraft-geral-root.txt') $false
    $expected="TECHCRAFT GERAL ROOT 1`nmode=P`ntipo=$($m.tipo)`nsource=$($m.fonte.ToLowerInvariant())`nexe_sha256=$($m.sha256_composter.ToLowerInvariant())`nrelative=qa-compoteira"
    $found=(Get-Content -LiteralPath $marker -Raw).Replace("`r`n","`n")
    if($found.EndsWith("`n")){$found=$found.Substring(0,$found.Length-1)}
    if($found -cne $expected){throw 'Compoteira: identidade P incorreta.'}
    if(-not $java -or -not [IO.Path]::IsPathRooted($java)){throw 'Compoteira exige JAR local absoluto.'}
    $java=Geral-Real $java $false
    if([IO.Path]::GetExtension($java) -ine '.jar'){throw 'Compoteira exige JAR Java local.'}
    $digest=(Geral-FileHash -LiteralPath $java -Algorithm SHA256).Hash.ToLowerInvariant()
    $pin=Join-Path $root 'qa-compoteira-java.sha256'
    $newPin=$false
    if(Test-Path -LiteralPath $pin){
        $pin=Geral-Real $pin $false
        if((Get-Content -LiteralPath $pin -Raw).Trim() -ine $digest){throw 'JAR diferente do teste. Use a mesma instalação Java ou uma nova cópia da prévia.'}
    }else{
        $data=[Text.Encoding]::ASCII.GetBytes($digest)
        $stream=[IO.File]::Open($pin,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try{$stream.Write($data,0,$data.Length)}finally{$stream.Dispose()}
        $newPin=$true
    }
    Clear-GeralComposterDualLaunchRoot
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:"+$_.Name)}
    foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue}
    $env:TECHCRAFT_UPDATE_URL='off'
    $env:TECHCRAFT_JAVA_REF=$java
    $env:TECHCRAFT_QA_COMPOSTER='1'
    $env:TECHCRAFT_QA_COMPOSTER_ROOT=$root
    $env:TECHCRAFT_GERAL_LAUNCH_MODE='P'
    $env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root
    return [pscustomobject]@{Exe=$selected;Root=$root;Mode='P';Pin=$pin;Digest=$digest;NewPin=$newPin}
}

# Additive L adapter for a future unified launcher. Dot-source the existing
# Liga-Raiz-Geral.ps1 first. Does not edit/replace the common helper or
# select Java itself: caller supplies Resolve-Geral39Java's local result.
function Clear-GeralShelfLaunchRoot {
    Clear-GeralLaunchRoot
    Remove-Item Env:TECHCRAFT_QA_SHELF,Env:TECHCRAFT_QA_SHELF_ROOT -ErrorAction SilentlyContinue
}
function Set-GeralShelfLaunchRoot([string]$package,[string]$normal,[string]$java) {
    $package=Geral-Real $package $true
    $normal=Geral-Real $normal $false
    $m=Geral-Manifest $package $normal 'N'
    if($m.tipo -cnotin @('previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -or $null -ne $m.PSObject.Properties['qa_shelf_room'] -or
       $null -eq $m.PSObject.Properties['sha256_shelf'] -or $m.sha256_shelf -isnot [string] -or
       $m.sha256_shelf -notmatch '^[0-9a-f]{64}$' -or $m.sha256_shelf -ieq $m.sha256){
        throw 'Estante exige identidade L separada.'
    }
    foreach($field in $m.PSObject.Properties){
        if($field.Name -like 'sha256_*' -and $field.Name -cne 'sha256_shelf' -and $field.Value -is [string] -and $field.Value -ieq $m.sha256_shelf){
            throw 'Estante: hash L coincide com outra identidade.'
        }
    }
    $name=if([IO.Path]::GetExtension($normal) -ieq '.exe'){'TechCraft-Shelf.exe'}else{'TechCraft-Shelf'}
    $selected=Geral-Real (Join-Path $package $name) $false
    if((Geral-FileHash -LiteralPath $selected -Algorithm SHA256).Hash -ine $m.sha256_shelf){throw 'Estante: executável L incorreto.'}
    $root=Geral-Real (Join-Path $package 'qa-estante-entalhada') $true
    Geral-Tree $root
    $worlds=Geral-Real (Join-Path $root 'mundos') $true
    $scene=Geral-Real (Join-Path $worlds 'qa-estante') $true
    $entries=@(Get-ChildItem -LiteralPath $worlds -Force)
    if($entries.Count -ne 1 -or $entries[0].FullName -ine $scene){throw 'Estante exige uma única sala L.'}
    foreach($file in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $file) $false}
    foreach($spec in @(@('qa-estante-root.txt',"TECHCRAFT CSQ1 TEST ROOT`n"),@('mundos/qa-estante/qa-estante-world.txt',"TECHCRAFT CSQ1 TEST ROOM`n"))){
        $path=Geral-Real (Join-Path $root $spec[0]) $false
        if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Estante: marker incorreto.'}
    }
    $updater=Geral-Real (Join-Path $root 'atualizador.txt') $false
    if((Get-Content -LiteralPath $updater -Raw).Trim() -cne 'off'){throw 'Estante exige atualizador off.'}
    $marker=Geral-Real (Join-Path $root 'techcraft-geral-root.txt') $false
    $expected="TECHCRAFT GERAL ROOT 1`nmode=L`ntipo=$($m.tipo)`nsource=$($m.fonte.ToLowerInvariant())`nexe_sha256=$($m.sha256_shelf.ToLowerInvariant())`nrelative=qa-estante-entalhada"
    $found=(Get-Content -LiteralPath $marker -Raw).Replace("`r`n","`n")
    if($found.EndsWith("`n")){$found=$found.Substring(0,$found.Length-1)}
    if($found -cne $expected){throw 'Estante: identidade L incorreta; nenhum marker foi substituído.'}
    if(-not $java -or -not [IO.Path]::IsPathRooted($java)){throw 'Estante exige JAR local absoluto.'}
    $java=Geral-Real $java $false
    if([IO.Path]::GetExtension($java) -ine '.jar'){throw 'Estante exige JAR Java local.'}
    # No env or file changes before all validation; the actual Rust
    # executable independently repeats the identity and local catalog checks.
    Clear-GeralShelfLaunchRoot
    Get-ChildItem Env:|Where-Object {$_.Name -like 'TECHCRAFT_QA_*'}|ForEach-Object {Remove-Item -LiteralPath ("Env:"+$_.Name)}
    foreach($key in @('TECHCRAFT_END_NAVIO_NOVOS_MUNDOS','TECHCRAFT_END_NAVIO_EXIGIR','TECHCRAFT_NASCENTES_NOVO_MUNDO','TECHCRAFT_MALHA_PARCIAL','TECHCRAFT_ENTITY_FACE_ARRAY','TECHCRAFT_PERF_HUD_EXATO','TECHCRAFT_PERF_VISIBLE_QUEUE','TECHCRAFT_PERF_FRUSTUM_MASK')){Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue}
    $env:TECHCRAFT_UPDATE_URL='off'
    $env:TECHCRAFT_JAVA_REF=$java
    $env:TECHCRAFT_QA_SHELF='1'
    $env:TECHCRAFT_QA_SHELF_ROOT=$root
    $env:TECHCRAFT_GERAL_LAUNCH_MODE='L'
    $env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root
    return [pscustomobject]@{Exe=$selected;Root=$root;Mode='L'}
}

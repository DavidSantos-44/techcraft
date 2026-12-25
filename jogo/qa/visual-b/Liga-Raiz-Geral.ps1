# Binding local do pacote. O executável repete as verificações de raiz
# antes de abrir log, configurações ou saves. Não é assinatura remota.
function Clear-GeralLaunchRoot {
    foreach($key in @('TECHCRAFT_GERAL_LAUNCH_MODE','TECHCRAFT_GERAL_LAUNCH_ROOT','TECHCRAFT_NASCENTES_RUNTIME_SESSION')){
        Remove-Item -LiteralPath ("Env:"+$key) -ErrorAction SilentlyContinue
    }
}
function Geral-Real([string]$path,[bool]$directory) {
    $item=Get-Item -LiteralPath $path -Force
    if($item.PSIsContainer -ne $directory -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Raiz geral: arquivo ou pasta não real.'}
    return $item.FullName
}
# Use the framework hash implementation directly. Windows PowerShell 5.1
# started by PowerShell 7 can inherit a PSModulePath with no Get-FileHash.
# A missing cmdlet must never prevent a verified local launch or weaken SHA.
function Geral-FileHash([string]$LiteralPath,[string]$Algorithm='SHA256') {
    if($Algorithm -ine 'SHA256'){throw 'Raiz geral: somente SHA256.'}
    $path=Geral-Real $LiteralPath $false
    $sha=[System.Security.Cryptography.SHA256]::Create()
    try {
        $stream=[IO.File]::OpenRead($path)
        try{$digest=$sha.ComputeHash($stream)}finally{$stream.Dispose()}
    }finally{$sha.Dispose()}
    return [pscustomobject]@{Algorithm='SHA256';Hash=([BitConverter]::ToString($digest)).Replace('-','');Path=$path}
}

# Keep selected-mode hashes in one place: markers, selector and process agree.
function Geral-ModeHash($m,[string]$mode,[switch]$Stonecutter){
    if($Stonecutter){return $m.sha256_stonecutter}
    if($mode -cin @('H-A','H-B')){
        if($null -eq $m.PSObject.Properties['sha256_light_hybrid']){throw 'Modo H sem identidade dedicada.'}
        return $m.sha256_light_hybrid
    }
    if($mode -ceq 'P'){
        if($null -eq $m.PSObject.Properties['sha256_composter']){throw 'Compoteira P sem identidade dedicada.'}
        return $m.sha256_composter
    }
    if($mode -ceq 'R'){
        if($null -eq $m.PSObject.Properties['sha256_recovery']){throw 'Bússola R sem identidade dedicada.'}
        return $m.sha256_recovery
    }
    if($mode -ceq 'T' -and $null -ne $m.PSObject.Properties['sha256_qa']){return $m.sha256_qa}
    if($m.tipo -cin @('previa-geral-38','previa-geral-39','previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -and $mode -cin @('S','M-A','M-B')){
        if($null -eq $m.PSObject.Properties['sha256_perf']){throw 'Geral38 sem companion de desempenho.'}
        return $m.sha256_perf
    }
    return $m.sha256
}
function Geral-Manifest([string]$package,[string]$exe,[string]$mode='N',[switch]$Stonecutter) {
    $package=Geral-Real $package $true
    $exe=Geral-Real $exe $false
    if((Split-Path -Parent $exe) -ine $package){throw 'Raiz geral: executável fora do pacote.'}
    $path=Geral-Real (Join-Path $package 'previa-manifesto.json') $false
    $m=Get-Content -LiteralPath $path -Raw|ConvertFrom-Json
    if($m.tipo -cmatch '^previa-geral-([0-9]+)$'){$version=[int]$Matches[1]}else{throw 'Raiz geral: tipo de manifesto inválido.'}
    if($version -lt 23 -or $m.fonte -notmatch '^[0-9a-f]{40}$' -or $m.sha256 -notmatch '^[0-9a-f]{64}$'){
        throw 'Raiz geral: manifesto inválido.'
    }
    if($version -gt 46){throw 'Versão geral futura não suportada.'}
    if($version -eq 46){
        $fields=@('tipo','fonte','sha256','sha256_recovery','qa_focus_only','qa_bat_native','qa_endermite_native','qa_focus_llama','atualizador','mundos')
        $actual=@($m.PSObject.Properties.Name)
        if($actual.Count -ne $fields.Count -or @($actual|Where-Object {$_ -cnotin $fields}).Count -ne 0 -or
            $m.qa_focus_only -isnot [bool] -or -not $m.qa_focus_only -or
            $m.qa_bat_native -isnot [bool] -or -not $m.qa_bat_native -or
            $m.qa_endermite_native -isnot [bool] -or -not $m.qa_endermite_native -or
            $m.qa_focus_llama -isnot [bool] -or $m.atualizador -cne 'off' -or
            $m.mundos -ne $(if($m.qa_focus_llama){4}else{3}) -or
            $m.sha256_recovery -isnot [string] -or $m.sha256_recovery -notmatch '^[0-9a-f]{64}$' -or
            $mode -cnotin @('N','T','R') -or $Stonecutter){throw 'Manifesto focado Geral46 inválido.'}
    }elseif($null -ne $m.PSObject.Properties['qa_focus_only'] -or $null -ne $m.PSObject.Properties['qa_focus_llama']){throw 'Perfil focado exige Geral46.'}
    $hasQA=$null -ne $m.PSObject.Properties['sha256_qa']
    $hasPerf=$null -ne $m.PSObject.Properties['sha256_perf']
    if($hasPerf -and ($version -cnotin @(38,39,40,41,42,43,44,45) -or $m.sha256_perf -isnot [string] -or $m.sha256_perf -notmatch '^[0-9a-f]{64}$' -or $m.sha256_perf -ieq $m.sha256 -or ($hasQA -and $m.sha256_perf -ieq $m.sha256_qa))){throw 'Identidade companion Geral38 inválida.'}
    if($version -cin @(28,29,30,31,32) -and -not $hasQA){throw 'Geral 28/29/30/31 exige identidade dual.'}
    if($null -ne $m.PSObject.Properties['qa_golem_repair'] -and ($version -cnotin @(29,30,31,32) -or -not $hasQA -or $m.qa_golem_repair -isnot [bool] -or -not $m.qa_golem_repair)){throw 'Geral29 golem capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_omen_app'] -and ($version -cnotin @(30,31,32) -or -not $hasQA -or $m.qa_omen_app -isnot [bool] -or -not $m.qa_omen_app)){throw 'Geral30 agouro capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_feather_room'] -and ($version -cnotin @(30,31,32) -or -not $hasQA -or $m.qa_feather_room -isnot [bool] -or -not $m.qa_feather_room)){throw 'Geral30 Feather capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_snowball_room'] -and ($version -cnotin @(31,32) -or -not $hasQA -or $m.qa_snowball_room -isnot [bool] -or -not $m.qa_snowball_room)){throw 'Geral31 Snowball capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_rod_room'] -and ($version -cnotin @(31,32) -or -not $hasQA -or $m.qa_feather_room -ne $true -or $m.qa_rod_room -isnot [bool] -or -not $m.qa_rod_room)){throw 'Geral31 Rod capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_wolf_care'] -and ($version -cnotin @(31,32) -or -not $hasQA -or $m.qa_wolf_care -isnot [bool] -or -not $m.qa_wolf_care)){throw 'Geral31 Wolf care capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_rod_extended_loot'] -and ($version -ne 32 -or -not $hasQA -or $m.qa_rod_room -ne $true -or $m.qa_rod_extended_loot -isnot [bool] -or -not $m.qa_rod_extended_loot)){throw 'Geral32 extended fishing capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_wolf_absorption'] -and ($version -ne 32 -or -not $hasQA -or $m.qa_wolf_care -ne $true -or $m.qa_wolf_absorption -isnot [bool] -or -not $m.qa_wolf_absorption)){throw 'Geral32 wolf absorption capability inválida.'}
    $hasTrialVisual=$null -ne $m.PSObject.Properties['qa_trial_visual14']
    $hasTrialVisualHash=$null -ne $m.PSObject.Properties['trial_visual_manifest_sha256']
    if($hasTrialVisual -ne $hasTrialVisualHash -or ($hasTrialVisual -and ($version -ne 32 -or -not $hasQA -or $m.qa_omen_app -ne $true -or $m.qa_trial_visual14 -isnot [bool] -or -not $m.qa_trial_visual14 -or $m.trial_visual_manifest_sha256 -notmatch '^[0-9a-f]{64}$'))){throw 'Geral32 TrialVisual capability inválida.'}
    $hasGolemCreate=$null -ne $m.PSObject.Properties['qa_golem_creation']
    $hasGolemCreateHash=$null -ne $m.PSObject.Properties['golem_creation_manifest_sha256']
    if($hasGolemCreate -ne $hasGolemCreateHash -or ($hasGolemCreate -and ($version -cnotin @(37,38,39,40,41,42,43,44,45) -or $hasQA -or $m.qa_golem_creation -isnot [bool] -or -not $m.qa_golem_creation -or $m.golem_creation_manifest_sha256 -notmatch '^[0-9a-f]{64}$'))){throw 'Geral37/38 golem creation capability inválida.'}
    if($null -ne $m.PSObject.Properties['qa_grindstone_room'] -and ($version -cnotin @(38,39,40,41,42,43,44,45) -or $m.qa_grindstone_room -isnot [bool] -or -not $m.qa_grindstone_room)){throw 'Geral38 rebolo capability inválida.'}
    $hasBitset=$null -ne $m.PSObject.Properties['qa_mesh_bitset_ab']
    $hasBitsetHash=$null -ne $m.PSObject.Properties['malha_bitset_helper_sha256']
    if($hasBitset -ne $hasBitsetHash -or ($hasBitset -and ((-not (($version -cin @(31,32) -and $hasQA) -or ($version -cin @(38,39,40,41,42,43,44,45) -and $hasPerf))) -or $m.qa_mesh_bitset_ab -isnot [bool] -or -not $m.qa_mesh_bitset_ab -or $m.malha_bitset_helper_sha256 -notmatch '^[0-9a-f]{64}$' -or $m.malha_preparador_sha256 -notmatch '^[0-9a-f]{64}$'))){throw 'Geral31 bitset capability inválida.'}
    $hasMap=$null -ne $m.PSObject.Properties['qa_connectivity_map_ab']
    $hasMapHash=$null -ne $m.PSObject.Properties['malha_map_helper_sha256']
    if($hasMap -ne $hasMapHash -or ($hasMap -and ((-not (($version -eq 31 -and $hasQA) -or ($version -eq 37 -and -not $hasQA -and -not $hasBitset) -or ($version -cin @(38,39,40,41,42,43,44,45) -and $hasPerf))) -or $m.qa_connectivity_map_ab -isnot [bool] -or -not $m.qa_connectivity_map_ab -or $m.malha_map_helper_sha256 -notmatch '^[0-9a-f]{64}$' -or $m.malha_preparador_sha256 -notmatch '^[0-9a-f]{64}$'))){throw 'Connectivity map capability inválida.'}
    if($hasQA -and ($m.sha256_qa -notmatch '^[0-9a-f]{64}$' -or $m.sha256_qa -ieq $m.sha256)){throw 'Raiz geral: manifesto dual inválido.'}
    $hasSTC=$null -ne $m.PSObject.Properties['sha256_stonecutter']
    $stcLegacy=$version -cin @(29,30,31,32) -and $hasQA
    $stcModern=$version -cin @(39,40,41,42,43,44,45)
    if($hasSTC -and ((-not ($stcLegacy -or $stcModern)) -or $m.sha256_stonecutter -notmatch '^[0-9a-f]{64}$' -or $m.sha256_stonecutter -ieq $m.sha256 -or ($hasQA -and $m.sha256_stonecutter -ieq $m.sha256_qa) -or ($hasPerf -and $m.sha256_stonecutter -ieq $m.sha256_perf))){throw 'Raiz geral: identidade Cortador inválida.'}
    if($Stonecutter -and ((-not $hasSTC) -or -not (($stcLegacy -and $mode -ceq 'T') -or ($stcModern -and $mode -ceq 'C')))){throw 'Cortador exige perfil opcional C declarado (T somente no legado).'}
    if($null -ne $m.PSObject.Properties['qa_recovery_compass']){throw 'A antiga capability T da bússola não é suportada.'}
    $hasR=$null -ne $m.PSObject.Properties['sha256_recovery']
    if($hasR -and ($version -cnotin @(40,41,42,43,44,45,46) -or $m.sha256_recovery -isnot [string] -or $m.sha256_recovery -notmatch '^[0-9a-f]{64}$' -or $m.sha256_recovery -ieq $m.sha256 -or ($hasQA -and $m.sha256_recovery -ieq $m.sha256_qa) -or ($hasPerf -and $m.sha256_recovery -ieq $m.sha256_perf) -or ($hasSTC -and $m.sha256_recovery -ieq $m.sha256_stonecutter))){throw 'Identidade R inválida.'}
    if($hasR){foreach($field in $m.PSObject.Properties){if($field.Name -like 'sha256_*' -and $field.Name -cne 'sha256_recovery' -and $field.Value -is [string] -and $field.Value -ieq $m.sha256_recovery){throw 'Identidade R coincide com outro executável.'}}}
    if($mode -ceq 'R' -and ($Stonecutter -or -not $hasR)){throw 'Modo R exige sua identidade dedicada.'}
    if($null -ne $m.PSObject.Properties['qa_shelf_room']){throw 'A antiga capability T da estante não é suportada.'}
    $hasL=$null -ne $m.PSObject.Properties['sha256_shelf']
    if($hasL){
        if($version -cnotin @(40,41,42,43,44,45) -or $m.sha256_shelf -isnot [string] -or $m.sha256_shelf -notmatch '^[0-9a-f]{64}$' -or $m.sha256_shelf -ieq $m.sha256){throw 'Identidade L inválida.'}
        foreach($field in $m.PSObject.Properties){if($field.Name -like 'sha256_*' -and $field.Name -cne 'sha256_shelf' -and $field.Value -is [string] -and $field.Value -ieq $m.sha256_shelf){throw 'Identidade L coincide com outro executável.'}}
    }
    $hasH=$null -ne $m.PSObject.Properties['sha256_light_hybrid']
    $hasHHelper=$null -ne $m.PSObject.Properties['light_hybrid_helper_sha256']
    $hasHPrep=$null -ne $m.PSObject.Properties['light_hybrid_preparador_sha256']
    if($hasH -ne $hasHHelper -or $hasH -ne $hasHPrep){throw 'Identidade H incompleta.'}
    if($hasH){
        if($version -cnotin @(42,43,44,45) -or $m.sha256_light_hybrid -isnot [string] -or $m.sha256_light_hybrid -notmatch '^[0-9a-f]{64}$' -or $m.sha256_light_hybrid -ieq $m.sha256 -or $m.light_hybrid_helper_sha256 -notmatch '^[0-9a-f]{64}$' -or $m.light_hybrid_preparador_sha256 -notmatch '^[0-9a-f]{64}$'){throw 'Identidade H inválida.'}
        foreach($field in $m.PSObject.Properties){if($field.Name -like 'sha256_*' -and $field.Name -cne 'sha256_light_hybrid' -and $field.Value -is [string] -and $field.Value -ieq $m.sha256_light_hybrid){throw 'Identidade H coincide com outro executável.'}}
    }
    if($mode -cin @('H-A','H-B') -and ($Stonecutter -or -not $hasH)){throw 'Modo H exige binário dedicado.'}
    $hasP=$null -ne $m.PSObject.Properties['sha256_composter']
    if($hasP){
        if($version -cnotin @(43,44,45) -or $m.sha256_composter -isnot [string] -or $m.sha256_composter -notmatch '^[0-9a-f]{64}$' -or $m.sha256_composter -ieq $m.sha256){throw 'Identidade P inválida.'}
        foreach($field in $m.PSObject.Properties){if($field.Name -like 'sha256_*' -and $field.Name -cne 'sha256_composter' -and $field.Value -is [string] -and $field.Value -ieq $m.sha256_composter){throw 'Identidade P coincide com outro executável.'}}
    }
    if($version -cin @(43,44,45) -and -not $hasP){throw 'Geral43 exige identidade P declarada.'}
    if($null -ne $m.PSObject.Properties['qa_composter_dual'] -and ($version -cnotin @(43,44,45) -or -not $hasP -or $m.qa_composter_dual -isnot [bool] -or -not $m.qa_composter_dual)){throw 'Capability dupla P inválida.'}
    if($version -cin @(44,45) -and ($m.qa_composter_dual -isnot [bool] -or -not $m.qa_composter_dual)){throw 'Geral44 exige as duas salas P declaradas.'}
    if($version -eq 45 -and ($m.qa_bat_native -isnot [bool] -or -not $m.qa_bat_native -or $m.qa_endermite_native -isnot [bool] -or -not $m.qa_endermite_native)){throw 'Geral45 exige as duas salas de fauna declaradas.'}
    if($mode -ceq 'P' -and ($Stonecutter -or -not $hasP)){throw 'Modo P exige binário dedicado.'}
    $hash=Geral-ModeHash $m $mode -Stonecutter:$Stonecutter
    if((Geral-FileHash -LiteralPath $exe -Algorithm SHA256).Hash -ine $hash){throw 'Raiz geral: executável diferente do manifesto.'}
    return $m
}
# O argumento é sempre o executável normal. T legado ou S/M da G38
# escolhem outro binário somente com hash explicitamente declarado.
function Select-GeralExecutable([string]$package,[string]$exe,[string]$mode,[switch]$Stonecutter) {
    $m=Geral-Manifest $package $exe
    if($Stonecutter){
        $legacy=$m.tipo -cin @('previa-geral-29','previa-geral-30','previa-geral-31','previa-geral-32') -and $mode -ceq 'T'
        $modern=$m.tipo -cin @('previa-geral-39','previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -and $mode -ceq 'C'
        if((-not ($legacy -or $modern)) -or $null -eq $m.PSObject.Properties['sha256_stonecutter']){throw 'Cortador exige modo C declarado.'}
        $name=if([IO.Path]::GetExtension($exe) -ieq '.exe'){'TechCraft-Stonecutter.exe'}else{'TechCraft-Stonecutter'}
        $selected=Geral-Real (Join-Path $package $name) $false
        $null=Geral-Manifest $package $selected $mode -Stonecutter
        return $selected
    }
    if($mode -cin @('H-A','H-B')){
        $name=if([IO.Path]::GetExtension($exe) -ieq '.exe'){'TechCraft-LightHybrid.exe'}else{'TechCraft-LightHybrid'}
        $selected=Geral-Real (Join-Path $package $name) $false
        $null=Geral-Manifest $package $selected $mode
        return $selected
    }
    if($mode -ceq 'R'){
        $name=if([IO.Path]::GetExtension($exe) -ieq '.exe'){'TechCraft-Recovery.exe'}else{'TechCraft-Recovery'}
        $selected=Geral-Real (Join-Path $package $name) $false
        $null=Geral-Manifest $package $selected 'R'
        return $selected
    }
    if($m.tipo -cin @('previa-geral-38','previa-geral-39','previa-geral-40','previa-geral-41','previa-geral-42','previa-geral-43','previa-geral-44','previa-geral-45') -and $mode -cin @('S','M-A','M-B')){
        if($null -eq $m.PSObject.Properties['sha256_perf']){throw 'Geral38 sem companion de desempenho.'}
        $name=if([IO.Path]::GetExtension($exe) -ieq '.exe'){'TechCraft-Perf.exe'}else{'TechCraft-Perf'}
        $selected=Geral-Real (Join-Path $package $name) $false
        $null=Geral-Manifest $package $selected $mode
        return $selected
    }
    if($mode -ceq 'T' -and $null -ne $m.PSObject.Properties['sha256_qa']){
        $name=if([IO.Path]::GetExtension($exe) -ieq '.exe'){'TechCraft-QA.exe'}else{'TechCraft-QA'}
        $qa=Geral-Real (Join-Path $package $name) $false
        $null=Geral-Manifest $package $qa 'T'
        return $qa
    }
    return (Geral-Real $exe $false)
}
function Assert-GeralHelper([string]$package,[string]$path,[string]$field,$manifest) {
    $path=Geral-Real $path $false
    if((Split-Path -Parent $path) -ine (Geral-Real $package $true)){throw 'Auxiliar fora do pacote geral.'}
    $digest=$manifest.PSObject.Properties[$field].Value
    if($digest -notmatch '^[0-9a-f]{64}$' -or (Geral-FileHash -LiteralPath $path -Algorithm SHA256).Hash -ine $digest){
        throw "Auxiliar $field diferente do manifesto."
    }
}
function Geral-Tree([string]$root) {
    $pending=New-Object System.Collections.Stack
    $pending.Push(@($root,0));$count=0
    while($pending.Count -gt 0){
        $row=$pending.Pop();if($row[1] -gt 12){throw 'Raiz geral: árvore profunda demais.'}
        foreach($item in (Get-ChildItem -LiteralPath $row[0] -Force)){
            $count++;if($count -gt 32768 -or ($item.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Raiz geral: atalho ou árvore inválida.'}
            if($item.PSIsContainer){$pending.Push(@($item.FullName,($row[1]+1)))}
        }
    }
}
function Assert-GeralStonecutterRoot([string]$root) {
    Geral-Tree $root
    $worlds=Geral-Real (Join-Path $root 'mundos') $true
    $scene=Geral-Real (Join-Path $worlds 'qa-cortador-pedra') $true
    $entries=@(Get-ChildItem -LiteralPath $worlds -Force)
    if($entries.Count -ne 1 -or $entries[0].FullName -ine $scene){throw 'Cortador exige uma única sala dedicada.'}
    foreach($file in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $file) $false}
    foreach($spec in @(@('qa-stonecutter-root.txt',"TECHCRAFT STONECUTTER QA RUNTIME 1`n"),@('mundos/qa-cortador-pedra/qa-stonecutter-world.txt',"TECHCRAFT STONECUTTER QA ROOM 1`n"))){
        $path=Geral-Real (Join-Path $root $spec[0]) $false
        if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Cortador: marker inválido.'}
    }
}
function Set-GeralLaunchRoot([string]$package,[string]$exe,[string]$root,[string]$mode,[switch]$Stonecutter) {
    $package=Geral-Real $package $true
    $root=Geral-Real $root $true
    $selected=Select-GeralExecutable $package $exe $mode -Stonecutter:$Stonecutter
    $m=Geral-Manifest $package $selected $mode -Stonecutter:$Stonecutter
    $hash=Geral-ModeHash $m $mode -Stonecutter:$Stonecutter
    $relative=if($Stonecutter){'qa-cortador-pedra'}else{switch -CaseSensitive ($mode) {
        'T' {'qa-end-nativo'}
        'R' {'qa-bussola-recuperacao'}
        'N' {'mundo-livre'}
        'S' {'mundo-nascentes-piloto'}
        {$_ -cin @('H-A','H-B')} {
            $pair=Geral-Real (Split-Path -Parent $root) $true
            if((Split-Path -Parent $pair) -ine $package -or (Split-Path -Leaf $pair) -cnotmatch '^reluz-ab-[0-9a-fA-F]{32}$'){throw 'Raiz H fora do pacote.'}
            $sub=if($mode -ceq 'H-A'){'A'}else{'B'}
            if((Split-Path -Leaf $root) -cne $sub){throw 'Modo H não corresponde à raiz.'}
            (Split-Path -Leaf $pair)+'/'+$sub
        }
        {$_ -cin @('M-A','M-B')} {
            $pair=Geral-Real (Split-Path -Parent $root) $true
            if((Split-Path -Parent $pair) -ine $package -or (Split-Path -Leaf $pair) -cnotmatch '^malha-ab-[0-9a-fA-F]{32}$'){throw 'Raiz M fora do pacote.'}
            $sub=if($mode -ceq 'M-A'){'A'}else{'B'}
            if((Split-Path -Leaf $root) -cne $sub){throw 'Modo M não corresponde à raiz.'}
            (Split-Path -Leaf $pair)+'/'+$sub
        }
        default {throw 'Modo geral inválido.'}
    }}
    if((Join-Path $package ($relative.Replace([char]'/',[IO.Path]::DirectorySeparatorChar))) -ine $root){throw 'Raiz geral fora do pacote.'}
    $null=Geral-Real (Join-Path $root 'mundos') $true
    $updater=Geral-Real (Join-Path $root 'atualizador.txt') $false
    if((Get-Content -LiteralPath $updater -Raw).Trim() -cne 'off'){throw 'Atualizador do root geral precisa estar off.'}
    Geral-Tree $root
    if($Stonecutter){Assert-GeralStonecutterRoot $root}
    if($mode -ceq 'R'){
        $world=Geral-Real (Join-Path $root 'mundos/qa-bussola-recuperacao') $true
        if(@(Get-ChildItem -LiteralPath (Join-Path $root 'mundos') -Force).Count -ne 1){throw 'Raiz R deve conter somente seu mundo.'}
        $null=Geral-Real (Join-Path $world 'meta.cfg') $false
        $null=Geral-Real (Join-Path $world 'mundo.dvxl') $false
        foreach($spec in @(@('qa-recovery-root.txt',"TECHCRAFT RECOVERY COMPASS QA 1`n"),@('mundos/qa-bussola-recuperacao/qa-recovery-world.txt',"TECHCRAFT RECOVERY COMPASS QA ROOM 1`n"))){
            $path=Geral-Real (Join-Path $root $spec[0]) $false
            if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Marker R inválido.'}
        }
    }
    if($mode -ceq 'T' -and $m.tipo -ceq 'previa-geral-46'){
        $slugs=@('qa-morcego-nativo','qa-endermite-nativo')
        $markers=@(@('qa-bat-root.txt',"TECHCRAFT BAT QA ROOT 1`n"),@('mundos/qa-morcego-nativo/qa-bat-world.txt',"TECHCRAFT BAT QA ROOM 1`n"),@('qa-endermite-root.txt',"TECHCRAFT ENDERMITE QA ROOT 1`n"),@('mundos/qa-endermite-nativo/qa-endermite-world.txt',"TECHCRAFT ENDERMITE QA ROOM 1`n"))
        if($m.qa_focus_llama){$slugs+= 'qa-lhama-trela';$markers+=@(@('qa-llama-lead-root.txt',"TECHCRAFT LLAMA LEAD ROOT 1`n"),@('mundos/qa-lhama-trela/qa-llama-lead-room.txt',"TECHCRAFT LLAMA LEAD ROOM 1`n"))}
        $actual=@(Get-ChildItem -LiteralPath (Join-Path $root 'mundos') -Force)
        if($actual.Count -ne $slugs.Count -or @($actual|Where-Object {$_.Name -cnotin $slugs -or -not $_.PSIsContainer}).Count){throw 'Raiz focada tem sala extra ou ausente.'}
        foreach($slug in $slugs){
          $scene=Geral-Real (Join-Path $root ('mundos/'+$slug)) $true
          $null=Geral-Real (Join-Path $scene 'meta.cfg') $false
          $null=Geral-Real (Join-Path $scene 'mundo.dvxl') $false
        }
        foreach($spec in $markers){
          $path=Geral-Real (Join-Path $root $spec[0]) $false
          if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Marker focado inválido.'}
        }
    }
    if($m.tipo -cne 'previa-geral-46' -and -not $Stonecutter -and $mode -ceq 'T' -and ($null -ne $m.PSObject.Properties['sha256_qa'] -or [int]($m.tipo -replace '^previa-geral-','') -ge 33)){
        foreach($spec in @(@('qa-astra-root.txt',"TECHCRAFT QA ASTRA ROOT 1`n"),@('qa-end-procedural.txt',"TECHCRAFT QA END PROCEDURAL 1`n"))){
            $path=Geral-Real (Join-Path $root $spec[0]) $false
            $raw=[IO.File]::ReadAllBytes($path)
            if([Convert]::ToBase64String($raw) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz Astra: marker inválido.'}
        }
        foreach($slug in @('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural')){
            $scene=Geral-Real (Join-Path $root ('mundos/'+$slug)) $true
            $null=Geral-Real (Join-Path $scene 'meta.cfg') $false
            $null=Geral-Real (Join-Path $scene 'mundo.dvxl') $false
        }
        if($m.tipo -cin @('previa-geral-28','previa-geral-29','previa-geral-30','previa-geral-31','previa-geral-32')){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-pearl-clock') $true
            $null=Geral-Real (Join-Path $scene 'meta.cfg') $false
            $null=Geral-Real (Join-Path $scene 'mundo.dvxl') $false
            foreach($spec in @(@('qa-pearl-root.txt',"TECHCRAFT QA PEARL ROOT 1`n"),@('mundos/qa-pearl-clock/qa-pearl-world.txt',"TECHCRAFT QA PEARL ROOM 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz da pérola: marker inválido.'}
            }
        }
        if($m.tipo -cin @('previa-geral-29','previa-geral-30','previa-geral-31','previa-geral-32')){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-mansao-nativa') $true
            $null=Geral-Real (Join-Path $scene 'meta.cfg') $false
            $null=Geral-Real (Join-Path $scene 'mundo.dvxl') $false
        }
        if($m.qa_golem_repair -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-reparo-golem') $true
            $null=Geral-Real (Join-Path $scene 'meta.cfg') $false
            $null=Geral-Real (Join-Path $scene 'mundo.dvxl') $false
            foreach($spec in @(@('qa-golem-repair-root.txt',"TECHCRAFT QA GOLEM REPAIR ROOT 1`n"),@('mundos/qa-reparo-golem/qa-golem-repair-world.txt',"TECHCRAFT QA GOLEM REPAIR WORLD 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz do golem: marker inválido.'}
            }
        }
        if($m.qa_omen_app -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-agouro-compartilhado') $true
            $null=Geral-Real (Join-Path $scene 'meta.cfg') $false
            $null=Geral-Real (Join-Path $scene 'mundo.dvxl') $false
            foreach($spec in @(@('qa-omen-app-root.txt',"TECHCRAFT QA OMEN APP ROOT 1`n"),@('mundos/qa-agouro-compartilhado/qa-omen-app-world.txt',"TECHCRAFT QA OMEN APP WORLD 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz agouro: marker inválido.'}
            }
        }
        if($m.qa_trial_visual14 -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-agouro-visual-14') $true
            foreach($n in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-omen-visual14-root.txt',"TECHCRAFT QA OMEN VISUAL14 ROOT 1`n"),@('mundos/qa-agouro-visual-14/qa-omen-visual14-world.txt',"TECHCRAFT QA OMEN VISUAL14 WORLD 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz TrialVisual: marker inválido.'}
            }
            $static=Geral-Real (Join-Path $root 'trial-visual-manifest.sha256') $false
            if((Geral-FileHash -LiteralPath $static -Algorithm SHA256).Hash -ine $m.trial_visual_manifest_sha256){throw 'Raiz TrialVisual: manifesto estático alterado.'}
        }
        if($m.qa_golem_creation -eq $true){
            $repair=Geral-Real (Join-Path $root 'mundos/qa-reparo-golem') $true
            foreach($n in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $repair $n) $false}
            foreach($spec in @(@('qa-golem-repair-root.txt',"TECHCRAFT QA GOLEM REPAIR ROOT 1`n"),@('mundos/qa-reparo-golem/qa-golem-repair-world.txt',"TECHCRAFT QA GOLEM REPAIR WORLD 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz reparo: marker inválido.'}
            }
            $scene=Geral-Real (Join-Path $root 'mundos/qa-criacao-golem') $true
            foreach($n in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-golem-create-root.txt',"TECHCRAFT QA GOLEM CREATE ROOT 1`n"),@('mundos/qa-criacao-golem/qa-golem-create-world.txt',"TECHCRAFT QA GOLEM CREATE WORLD 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz criação golem: marker inválido.'}
            }
            $static=Geral-Real (Join-Path $root 'golem-creation-manifest.sha256') $false
            if((Geral-FileHash -LiteralPath $static -Algorithm SHA256).Hash -ine $m.golem_creation_manifest_sha256){throw 'Raiz criação golem: manifesto estático alterado.'}
        }
        if($m.qa_grindstone_room -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-rebolo') $true
            foreach($n in @('meta.cfg','mundo.dvxl','LEIA-TESTE.txt')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-grindstone-root.txt',"TECHCRAFT QA GRINDSTONE ROOT 1`n"),@('mundos/qa-rebolo/qa-grindstone-world.txt',"TECHCRAFT QA GRINDSTONE ROOM 1`nseed=93031`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz rebolo: marker inválido.'}
            }
        }
        if($m.qa_feather_room -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-feather-falling') $true
            foreach($n in @('meta.cfg','mundo.dvxl','LEIA-TESTE.txt')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-feather-root.txt',"TECHCRAFT QA FEATHER ROOT 1`n"),@('mundos/qa-feather-falling/qa-feather-room.txt',"TECHCRAFT QA FEATHER ROOM 1`nseed=291211`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz Feather: marker inválido.'}
            }
        }
        if($m.qa_wolf_care -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-reparo-armadura-lobo') $true
            foreach($n in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-wolf-repair-root.txt',"TECHCRAFT QA WOLF REPAIR ROOT 1`n"),@('mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt',"TECHCRAFT QA WOLF REPAIR WORLD 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz lobo: marker inválido.'}
            }
        }
        if($m.qa_rod_room -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-rod-fishing') $true
            foreach($n in @('meta.cfg','mundo.dvxl','LEIA-TESTE.txt')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-rod-root.txt',"TECHCRAFT QA ROD ROOT 1`n"),@('mundos/qa-rod-fishing/qa-rod-room.txt',"TECHCRAFT QA ROD ROOM 1`nseed=291212`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz Rod: marker inválido.'}
            }
        }
        if($m.qa_snowball_room -eq $true){
            $scene=Geral-Real (Join-Path $root 'mundos/qa-bola-de-neve') $true
            foreach($n in @('meta.cfg','mundo.dvxl')){$null=Geral-Real (Join-Path $scene $n) $false}
            foreach($spec in @(@('qa-snowball-root.txt',"TECHCRAFT QA SNOWBALL ROOT 1`n"),@('mundos/qa-bola-de-neve/qa-snowball-world.txt',"TECHCRAFT QA SNOWBALL ROOM 1`n"))){
                $path=Geral-Real (Join-Path $root $spec[0]) $false
                if([Convert]::ToBase64String([IO.File]::ReadAllBytes($path)) -cne [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($spec[1]))){throw 'Raiz bola de neve: marker inválido.'}
            }
        }
    }
    $marker=Join-Path $root 'techcraft-geral-root.txt'
    $body="TECHCRAFT GERAL ROOT 1`nmode=$mode`ntipo=$($m.tipo)`nsource=$($m.fonte.ToLowerInvariant())`nexe_sha256=$($hash.ToLowerInvariant())`nrelative=$relative"
    if(Test-Path -LiteralPath $marker){
        $null=Geral-Real $marker $false
        $existing=(Get-Content -LiteralPath $marker -Raw).Replace("`r`n","`n")
        if($existing.EndsWith("`n")){$existing=$existing.Substring(0,$existing.Length-1)}
        if($existing -cne $body){throw 'Root geral pertence a outra identidade; nenhum marker foi substituído.'}
    }else{
        # Nunca sobrescreve marker/identidade de uma sessão anterior.
        $bytes=[Text.Encoding]::UTF8.GetBytes($body)
        $stream=[IO.File]::Open($marker,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write,[IO.FileShare]::None)
        try{$stream.Write($bytes,0,$bytes.Length);$stream.Flush($true)}finally{$stream.Dispose()}
    }
    $env:TECHCRAFT_GERAL_LAUNCH_MODE=$mode
    $env:TECHCRAFT_GERAL_LAUNCH_ROOT=$root
}

# Único spawn de jogo usado pelos modos gerais e pela prova de processo.
function Start-GeralGame([string]$package,[string]$exe,[string]$root,[string]$mode,
    [switch]$CheckProcess,[string]$Stdout,[string]$Stderr,[switch]$Stonecutter,[switch]$StonecutterAppProof) {
    $selected=Select-GeralExecutable $package $exe $mode -Stonecutter:$Stonecutter
    Set-GeralLaunchRoot $package $exe $root $mode -Stonecutter:$Stonecutter
    $spawnArgs=@{FilePath=$selected;WorkingDirectory=$root;Wait=$true;PassThru=$true}
    if($CheckProcess -or $StonecutterAppProof){
        if($StonecutterAppProof){Assert-GeralProcessProof $package;if(-not $Stonecutter){throw 'Prova Cortador exige perfil.'}}
        if(-not $Stdout -or -not $Stderr){throw 'Prova requer arquivos de saída separados.'}
        $spawnArgs.ArgumentList=@($(if($StonecutterAppProof){'--techcraft-stonecutter-process-proof'}else{'--techcraft-launch-root-check'}))
        $spawnArgs.RedirectStandardOutput=$Stdout
        $spawnArgs.RedirectStandardError=$Stderr
    }
    return (Start-Process @spawnArgs)
}

# Somente CI, com cópia descartável explicitamente vinculada pelo runner.
# Não muda nenhum passo da preparação ou das flags de T/N/S/M antes do spawn.
function Assert-GeralProcessProof([string]$package) {
    if($env:GITHUB_ACTIONS -cne 'true' -or -not $env:TECHCRAFT_GERAL_PROVA_ROOT -or (Geral-Real $env:TECHCRAFT_GERAL_PROVA_ROOT $true) -ine (Geral-Real $package $true)){
        throw 'Prova real somente em cópia descartável CI.'
    }
}
function Geral-WorldSnapshot([string]$root) {
    Geral-Tree $root
    return (@(Get-ChildItem -LiteralPath (Join-Path $root 'mundos') -Recurse -File -Force |
        Sort-Object FullName | ForEach-Object { $_.FullName.Substring($root.Length+1)+' '+(Geral-FileHash -LiteralPath $_.FullName).Hash }) -join "`n")
}
function Invoke-GeralProcessProof([string]$package,[string]$exe,[string]$root,[string]$mode) {
    Assert-GeralProcessProof $package
    $before=Geral-WorldSnapshot $root
    $temp=Join-Path ([IO.Path]::GetTempPath()) ('tc-entry-probe-'+[guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $temp|Out-Null
    try{
        $stdout=Join-Path $temp 'stdout.txt';$stderr=Join-Path $temp 'stderr.txt'
        $game=Start-GeralGame $package $exe $root $mode -CheckProcess -Stdout $stdout -Stderr $stderr
        $line=(Get-Content -LiteralPath $stdout -Raw).Trim()
        if($game.ExitCode -ne 0 -or $line -cnotmatch ('^TECHCRAFT_LAUNCH_ROOT_OK mode='+$mode+' root=')){
            if(Test-Path -LiteralPath $stderr){Write-Output (Get-Content -LiteralPath $stderr -Raw)}
            throw "Entrada real $mode não conseguiu validar raiz."
        }
        if((Geral-WorldSnapshot $root) -cne $before -or (Test-Path -LiteralPath (Join-Path $root 'jogo.log'))){throw "Prova alterou save/log em $mode."}
        Write-Output $line
        Write-Output "GENERAL_LAUNCH_ENTRY_OK mode=$mode writes=0 log=0"
    }finally{
        Remove-Item -LiteralPath $temp -Recurse -Force
    }
}

function Invoke-GeralStonecutterProcessProof([string]$package,[string]$exe,[string]$root) {
    Assert-GeralProcessProof $package
    $before=Geral-WorldSnapshot $root
    $temp=Join-Path ([IO.Path]::GetTempPath()) ('tc-stc-entry-probe-'+[guid]::NewGuid().ToString('N'))
    New-Item -ItemType Directory -Path $temp|Out-Null
    try{
        $stdout=Join-Path $temp 'stdout.txt';$stderr=Join-Path $temp 'stderr.txt'
        $game=Start-GeralGame $package $exe $root 'T' -Stonecutter -CheckProcess -Stdout $stdout -Stderr $stderr
        $line=(Get-Content -LiteralPath $stdout -Raw).Trim()
        if($game.ExitCode -ne 0 -or $line -cnotmatch 'STONECUTTER_RUNTIME_ROOT_OK active=1 item=1 block=1 recipe=1'){
            if(Test-Path -LiteralPath $stderr){Write-Output (Get-Content -LiteralPath $stderr -Raw)}
            throw 'Entrada real Cortador não conseguiu validar raiz/dados.'
        }
        if((Geral-WorldSnapshot $root) -cne $before -or (Test-Path -LiteralPath (Join-Path $root 'jogo.log'))){throw 'Preflight Cortador alterou save/log.'}
        Write-Output $line;Write-Output 'GENERAL_STONECUTTER_LAUNCH_ENTRY_OK mode=T writes=0 log=0'
        $stdout=Join-Path $temp 'app-stdout.txt';$stderr=Join-Path $temp 'app-stderr.txt'
        $game=Start-GeralGame $package $exe $root 'T' -Stonecutter -StonecutterAppProof -Stdout $stdout -Stderr $stderr
        $line=(Get-Content -LiteralPath $stdout -Raw).Trim()
        if($game.ExitCode -ne 0 -or $line -cnotmatch 'STONECUTTER_PROCESS_APP_OK craft=1 actual_ui=1 placed=1 cut=1 break=1'){
            if(Test-Path -LiteralPath $stderr){Write-Output (Get-Content -LiteralPath $stderr -Raw)}
            throw 'Prova App Cortador falhou.'
        }
        Write-Output $line
        Write-Output 'GENERAL_STONECUTTER_LAUNCH_APP_OK mode=T room=1 disposable=1'
    }finally{Remove-Item -LiteralPath $temp -Recurse -Force}
}

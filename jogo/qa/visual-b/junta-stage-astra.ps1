# Adds the separately verified Astra stage to a disposable, already
# assembled base package. It never releases or uploads a package.
# The caller must build both executables from the same SourceCommit.
function Join-AstraPreviewStage(
    [string]$BasePackage,[string]$AstraStage,[string]$QaExe,
    [string]$DualLauncherDir,[string]$OutputRoot,[string]$SourceCommit,[int]$Version=27,[switch]$Golem,[switch]$Omen,[switch]$Feather,[switch]$Wolf,[switch]$Rod,[switch]$Snowball,[switch]$ExtendedRodLoot,[switch]$WolfAbsorption
) {
    $ErrorActionPreference='Stop'
    if($Version -cnotin @(27,28,29,30,31,32)){throw 'Explicit supported Geral version required'}
    if($Golem -and $Version -cnotin @(29,30,31,32)){throw 'Golem requires Geral29/30 capability'}
    if($Omen -and $Version -cnotin @(30,31,32)){throw 'Omen requires distinct Geral30 capability'}
    if($Feather -and $Version -cnotin @(30,31,32)){throw 'Feather requires distinct Geral30 capability'}
    if($Wolf -and $Version -cnotin @(31,32)){throw 'Wolf care requires distinct Geral31 capability'}
    if($Rod -and ($Version -cnotin @(31,32) -or -not $Feather)){throw 'Rod requires explicit Geral31 and Feather capability'}
    if($Snowball -and $Version -cnotin @(31,32)){throw 'Snowball requires distinct Geral31 capability'}
    if($ExtendedRodLoot -and ($Version -ne 32 -or -not $Rod)){throw 'Extended fishing requires explicit Geral32 Rod capability'}
    if($WolfAbsorption -and ($Version -ne 32 -or -not $Wolf)){throw 'Wolf absorption requires explicit Geral32 Wolf care capability'}
    if($SourceCommit -cnotmatch '^[a-f0-9]{40}$'){throw 'Exact source commit required'}
    if(Test-Path -LiteralPath $OutputRoot){throw 'Output exists; no overwrite'}
    $base=Get-Item -LiteralPath $BasePackage -Force
    $stage=Get-Item -LiteralPath $AstraStage -Force
    $launcher=Get-Item -LiteralPath $DualLauncherDir -Force
    foreach($d in @($base,$stage,$launcher)){
        if(-not $d.PSIsContainer -or ($d.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Invalid input root'}
    }
    $dest=[IO.Path]::GetFullPath($OutputRoot)
    foreach($d in @($base,$stage,$launcher)){
        if($dest.StartsWith($d.FullName.TrimEnd('\','/')+[IO.Path]::DirectorySeparatorChar,[StringComparison]::OrdinalIgnoreCase)){throw 'Output inside input root'}
    }
    $allBase=@(Get-ChildItem -LiteralPath $base.FullName -Recurse -Force)
    if($allBase|Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}){throw 'Base reparse point'}
    $baseFiles=@($allBase|Where-Object{-not $_.PSIsContainer})
    $baseHashes=@{}
    foreach($f in $baseFiles){
        $rel=[IO.Path]::GetRelativePath($base.FullName,$f.FullName).Replace('\','/')
        if($rel -cnotmatch '\.(exe|cmd|ps1|txt|json|cfg|dvxl)$'){throw "Unexpected base package file $rel"}
        $baseHashes[$rel]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }
    $normalRel='TechCraft-Visual-B.exe'
    $identityRel='previa-manifesto.json'
    $qaRel='TechCraft-QA.exe'
    $overwrites=@('Jogar-Geral.ps1','Liga-Raiz-Geral.ps1',$identityRel,'LEIA-TESTE.txt')
    foreach($rel in @($normalRel,$identityRel,'qa-end-nativo/atualizador.txt')+$overwrites){
        if(-not $baseHashes.ContainsKey($rel)){throw "Missing base file $rel"}
    }
    if($baseHashes.ContainsKey($qaRel)){throw 'Base already contains QA executable'}
    $identity=Get-Content -LiteralPath (Join-Path $base.FullName $identityRel) -Raw|ConvertFrom-Json -AsHashtable
    if($identity.ContainsKey('sha256_qa') -or [string]$identity.fonte -cne $SourceCommit -or
        ([string]$identity.sha256).ToLowerInvariant() -cne $baseHashes[$normalRel]){throw 'Base identity mismatch'}
    if((Get-Content -LiteralPath (Join-Path $base.FullName 'qa-end-nativo/atualizador.txt') -Raw).Trim() -cne 'off'){throw 'Updater must be off'}
    $qa=Get-Item -LiteralPath $QaExe -Force
    if($qa.PSIsContainer -or ($qa.Attributes -band [IO.FileAttributes]::ReparsePoint) -or $qa.Length -eq 0){throw 'Invalid QA executable'}
    $qaHash=(Get-FileHash -LiteralPath $qa.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    if($qaHash -ceq $baseHashes[$normalRel]){throw 'Normal and QA executables must be distinct'}

    $expected=@('qa-astra-root.txt','qa-end-procedural.txt')
    foreach($slug in @('qa-camara-da-patina','qa-cidade-do-silencio','qa-end-procedural')){
        $expected+=@("mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl")
    }
    if($Version -cin @(28,29,30,31,32)){
        $expected+=@('qa-pearl-root.txt','mundos/qa-pearl-clock/meta.cfg','mundos/qa-pearl-clock/mundo.dvxl','mundos/qa-pearl-clock/qa-pearl-world.txt')
    }
    if($Version -cin @(29,30,31,32)){$expected+=@('mundos/qa-mansao-nativa/meta.cfg','mundos/qa-mansao-nativa/mundo.dvxl')}
    if($Golem){$expected+=@('qa-golem-repair-root.txt','mundos/qa-reparo-golem/meta.cfg','mundos/qa-reparo-golem/mundo.dvxl','mundos/qa-reparo-golem/qa-golem-repair-world.txt')}
    if($Omen){$expected+=@('qa-omen-app-root.txt','mundos/qa-agouro-compartilhado/meta.cfg','mundos/qa-agouro-compartilhado/mundo.dvxl','mundos/qa-agouro-compartilhado/qa-omen-app-world.txt')}
    if($Feather){$expected+=@('qa-feather-root.txt','mundos/qa-feather-falling/meta.cfg','mundos/qa-feather-falling/mundo.dvxl','mundos/qa-feather-falling/qa-feather-room.txt','mundos/qa-feather-falling/LEIA-TESTE.txt')}
    if($Wolf){$expected+=@('qa-wolf-repair-root.txt','mundos/qa-reparo-armadura-lobo/meta.cfg','mundos/qa-reparo-armadura-lobo/mundo.dvxl','mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt')}
    if($Rod){$expected+=@('qa-rod-root.txt','mundos/qa-rod-fishing/meta.cfg','mundos/qa-rod-fishing/mundo.dvxl','mundos/qa-rod-fishing/qa-rod-room.txt','mundos/qa-rod-fishing/LEIA-TESTE.txt')}
    if($Snowball){$expected+=@('qa-snowball-root.txt','mundos/qa-bola-de-neve/meta.cfg','mundos/qa-bola-de-neve/mundo.dvxl','mundos/qa-bola-de-neve/qa-snowball-world.txt')}
    $stageManifest=Join-Path $stage.FullName 'astra-manifest.sha256'
    $stageAll=@(Get-ChildItem -LiteralPath $stage.FullName -Recurse -Force)
    if($stageAll|Where-Object {$_.Attributes -band [IO.FileAttributes]::ReparsePoint}){throw 'Stage reparse point'}
    if(@($stageAll|Where-Object{-not $_.PSIsContainer}).Count -ne ($expected.Count+1)){throw 'Unexpected stage file count'}
    $stageHashes=@{}
    foreach($line in Get-Content -LiteralPath $stageManifest){
        if($line -cnotmatch '^([0-9a-f]{64})  (.+)$'){throw 'Invalid stage manifest row'}
        $hash=$Matches[1];$rel=$Matches[2]
        if($rel -cnotin $expected -or $stageHashes.ContainsKey($rel)){throw "Unlisted/duplicate stage file $rel"}
        $actual=(Get-FileHash -LiteralPath (Join-Path $stage.FullName $rel) -Algorithm SHA256).Hash.ToLowerInvariant()
        if($actual -cne $hash){throw "Stage source changed $rel"}
        if($baseHashes.ContainsKey("qa-end-nativo/$rel")){throw "Stage collision $rel"}
        $stageHashes[$rel]=$hash
    }
    if($stageHashes.Count -ne $expected.Count){throw 'Stage manifest incomplete'}
    if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-astra-root.txt')) -cne "TECHCRAFT QA ASTRA ROOT 1`n" -or
       [IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-end-procedural.txt')) -cne "TECHCRAFT QA END PROCEDURAL 1`n"){throw 'Wrong QA proof markers'}
    if($Version -cin @(28,29,30,31,32)){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-pearl-root.txt')) -cne "TECHCRAFT QA PEARL ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-pearl-clock/qa-pearl-world.txt')) -cne "TECHCRAFT QA PEARL ROOM 1`n"){throw 'Wrong Pearl proof markers'}
    }
    if($Golem){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-golem-repair-root.txt')) -cne "TECHCRAFT QA GOLEM REPAIR ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-reparo-golem/qa-golem-repair-world.txt')) -cne "TECHCRAFT QA GOLEM REPAIR WORLD 1`n"){throw 'Wrong golem proof markers'}
    }
    if($Omen){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-omen-app-root.txt')) -cne "TECHCRAFT QA OMEN APP ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-agouro-compartilhado/qa-omen-app-world.txt')) -cne "TECHCRAFT QA OMEN APP WORLD 1`n"){throw 'Wrong Omen proof markers'}
    }
    if($Feather){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-feather-root.txt')) -cne "TECHCRAFT QA FEATHER ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-feather-falling/qa-feather-room.txt')) -cne "TECHCRAFT QA FEATHER ROOM 1`nseed=291211`n"){throw 'Wrong Feather proof markers'}
    }
    if($Wolf){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-wolf-repair-root.txt')) -cne "TECHCRAFT QA WOLF REPAIR ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-reparo-armadura-lobo/qa-wolf-repair-world.txt')) -cne "TECHCRAFT QA WOLF REPAIR WORLD 1`n"){throw 'Wrong Wolf proof markers'}
    }
    if($Rod){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-rod-root.txt')) -cne "TECHCRAFT QA ROD ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-rod-fishing/qa-rod-room.txt')) -cne "TECHCRAFT QA ROD ROOM 1`nseed=291212`n"){throw 'Wrong Rod proof markers'}
    }
    if($Snowball){
        if([IO.File]::ReadAllText((Join-Path $stage.FullName 'qa-snowball-root.txt')) -cne "TECHCRAFT QA SNOWBALL ROOT 1`n" -or
           [IO.File]::ReadAllText((Join-Path $stage.FullName 'mundos/qa-bola-de-neve/qa-snowball-world.txt')) -cne "TECHCRAFT QA SNOWBALL ROOM 1`n"){throw 'Wrong Snowball proof markers'}
    }
    $stageManifestHash=(Get-FileHash -LiteralPath $stageManifest -Algorithm SHA256).Hash.ToLowerInvariant()
    if($baseHashes.ContainsKey('qa-end-nativo/astra-manifest.sha256')){throw 'Stage manifest collision'}
    $launcherHashes=@{}
    foreach($rel in @('Jogar-Geral.ps1','Liga-Raiz-Geral.ps1')){
        $f=Get-Item -LiteralPath (Join-Path $launcher.FullName $rel) -Force
        if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Invalid launcher'}
        $launcherHashes[$rel]=(Get-FileHash -LiteralPath $f.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    }

    New-Item -ItemType Directory -Path $dest -ErrorAction Stop|Out-Null
    function Copy-New([string]$from,[string]$to){
        $parent=Split-Path -Parent $to
        [IO.Directory]::CreateDirectory($parent)|Out-Null
        [IO.File]::Copy($from,$to,$false)
    }
    foreach($rel in $baseHashes.Keys){if($rel -cnotin $overwrites){Copy-New (Join-Path $base.FullName $rel) (Join-Path $dest $rel)}}
    foreach($rel in $stageHashes.Keys){Copy-New (Join-Path $stage.FullName $rel) (Join-Path $dest "qa-end-nativo/$rel")}
    Copy-New $stageManifest (Join-Path $dest 'qa-end-nativo/astra-manifest.sha256')
    Copy-New $qa.FullName (Join-Path $dest $qaRel)
    foreach($rel in $launcherHashes.Keys){Copy-New (Join-Path $launcher.FullName $rel) (Join-Path $dest $rel)}
    $identity.tipo=('previa-geral-'+$Version)
    $identity.status='candidata-qa'
    $identity.sha256=$baseHashes[$normalRel]
    $identity.sha256_qa=$qaHash
    $identity.astra_stage_sha256=$stageManifestHash
    if($Golem){$identity.qa_golem_repair=$true}
    if($Omen){$identity.qa_omen_app=$true}
    if($Feather){$identity.qa_feather_room=$true}
    if($Wolf){$identity.qa_wolf_care=$true}
    if($Rod){$identity.qa_rod_room=$true}
    if($Snowball){$identity.qa_snowball_room=$true}
    if($ExtendedRodLoot){$identity.qa_rod_extended_loot=$true}
    if($WolfAbsorption){$identity.qa_wolf_absorption=$true}
    $identity | ConvertTo-Json -Depth 8 | Set-Content -Encoding utf8 -LiteralPath (Join-Path $dest $identityRel)
    @(
        'Candidata geral: somente pasta nova e Jogar-Geral.cmd; atualizador desligado.',
        'T: cenários QA. N: novo mundo com catálogo Java local (1.21.1 ou 1.21.8). S/M também usam o executável normal, sem itens e receitas Astra.',
        '1. T: confira o portal do End (textura), QA toca-discos (disco local audível) e QA zumbis do deserto (fome após ataque em sobrevivência).',
        '2. QA End procedural: cabine, élitro, baú, reabrir e não receber prêmio dos oito pedestais. N: explore cidade/navio em mundo novo.',
        '3. QA Camara da Patina: ondas, chave/cofre, agouro e reabertura.',
        '4. QA Cidade do Silencio: quatro avisos naturais, Warden após 90 ticks; um gritador colocado não invoca.',
        '5. M: compare mesma seed, cena e qualidade (FPS no Acer).',
        'Cenas anteriores preservadas; assets somente da instalação local.'
    )|Set-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')
    if($Version -cin @(28,29,30,31,32)){
        @(
            'Geral 28: mesma pasta nova e um unico Jogar-Geral.cmd, atualizador off.',
            'T > QA Pérola: lance contra a parede, observe voo/teleporte e reabra durante voo.',
            'Mansões: moradores vivos e saque permanecem após salvar; templos: flechas naturais sem duplicação.',
            'A otimização floral conserva a mesma malha/iluminação; M mede no Acer, sem alegar FPS de CI.',
            'Cenas anteriores permanecem; recursos originais apenas da instalação Java local.'
        )|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')
    }
    if($Version -cin @(29,30,31,32)){
        @(('Geral {0}: T > QA Mansao Nativa, moradores/saque e reabertura na mesma pasta.' -f $Version),
          'Câmara: Bogged nativo, flecha de veneno e modelo do próprio mob; sem esporo artificial.',
          'Carvalho escuro: uma entrada no criativo, mesma madeira nas construções.')|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')
    }
    if($Golem){'T > QA reparo golem: 3 barras de ferro restauram 40→65→90→100 HP; barra restante e vida persistem ao reabrir.'|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')}
    if($Omen){'T > QA agouro compartilhado: beba frasco I; rota vermelha vila, rota azul câmara; leite limpa. Salve e reabra durante efeito ativo.'|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')}
    if($Feather){'T > QA Queda suave I-IV: equipe as botas, pule da escada, teste perola contra a parede, salve e reabra. Somente esta sala, sem portais.'|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')}
    if($Wolf){'T > QA reparo armadura lobo: alimente com a pilha de dois bifes (cura 16 e depois 2), peixe nao cura; use carne e 3 escamas de tatu sentado para reparar a armadura 46→54→62→64. Salve e reabra.'|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')}
    if($Rod){'T > QA pesca encantada: teste as varas Lure I-III e Luck I-III na piscina, desgaste, XP e reabertura. Tesouros sem representação fiel são recusados, sem débito; a linha ativa é cancelada ao salvar.'|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')}
    if($ExtendedRodLoot){'T > QA Pesca Encantada: equipamento desgastado e tesouro de vara com metadados; os resultados não representáveis continuam recusados.' | Add-Content -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt') -Encoding utf8}
    if($WolfAbsorption){'T > QA Reparo Armadura Lobo: teste golpes de sobrevivência; dano absorvido até romper, sem excedente de HP no último golpe.' | Add-Content -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt') -Encoding utf8}
    if($Snowball){'T > QA Bola de Neve: lance duas bolas nomeadas sem intervalo contra a parede; salve durante voo e reabra. Colisões com entidades ainda não ativadas neste cenário; outras salas T permanecem disponíveis.'|Add-Content -Encoding utf8 -LiteralPath (Join-Path $dest 'LEIA-TESTE.txt')}
    foreach($rel in $baseHashes.Keys){
        if((Get-FileHash -LiteralPath (Join-Path $base.FullName $rel)).Hash.ToLowerInvariant() -cne $baseHashes[$rel]){throw "Base source mutated $rel"}
        if($rel -cnotin $overwrites -and (Get-FileHash -LiteralPath (Join-Path $dest $rel)).Hash.ToLowerInvariant() -cne $baseHashes[$rel]){throw "Copied base differs $rel"}
    }
    foreach($rel in $stageHashes.Keys){
        if((Get-FileHash -LiteralPath (Join-Path $stage.FullName $rel)).Hash.ToLowerInvariant() -cne $stageHashes[$rel] -or
           (Get-FileHash -LiteralPath (Join-Path $dest "qa-end-nativo/$rel")).Hash.ToLowerInvariant() -cne $stageHashes[$rel]){throw "Stage content differs $rel"}
    }
    foreach($rel in $launcherHashes.Keys){
        if((Get-FileHash -LiteralPath (Join-Path $dest $rel)).Hash.ToLowerInvariant() -cne $launcherHashes[$rel]){throw "Launcher differs $rel"}
    }
    if((Get-FileHash -LiteralPath (Join-Path $dest $qaRel)).Hash.ToLowerInvariant() -cne $qaHash -or
       (Get-FileHash -LiteralPath (Join-Path $dest 'qa-end-nativo/astra-manifest.sha256')).Hash.ToLowerInvariant() -cne $stageManifestHash){throw 'Copied executable/manifest differs'}
    $count=@(Get-ChildItem -LiteralPath $dest -File -Force -Recurse).Count
    $added=$expected.Count+2
    if($count -ne ($baseHashes.Count+$added)){throw "Unexpected output file count $count"}
    $worldCount=if($Version -cin @(29,30,31,32)){5}elseif($Version -eq 28){4}else{3}
    if($Golem){$worldCount+=1};if($Omen){$worldCount+=1};if($Feather){$worldCount+=1};if($Wolf){$worldCount+=1};if($Rod){$worldCount+=1};if($Snowball){$worldCount+=1}
    Write-Host "ASTRA_PACKAGE_ASSEMBLY_OK worlds=$worldCount added_files=$added base_unchanged=1 stage_unchanged=1 normal_qa_distinct=1 updater=off"
    return @{NormalSha=$baseHashes[$normalRel];QaSha=$qaHash;Files=$count}
}

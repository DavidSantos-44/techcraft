# Preparação do ZIP consolidado, nunca do executável do jogador.
# Cada cenário tem fonte própria, marcador real e pasta inédita.
function Add-Geral18Scenes([string]$QaRoot,[string]$Examples,[string]$Scratch) {
    $ErrorActionPreference='Stop'
    $qaItem=Get-Item -LiteralPath $QaRoot -Force
    if(-not $qaItem.PSIsContainer -or ($qaItem.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        throw 'Raiz QA não é uma pasta local real.'
    }
    $worldRoot=Join-Path $qaItem.FullName 'mundos'
    $worldItem=Get-Item -LiteralPath $worldRoot -Force
    if(-not $worldItem.PSIsContainer -or ($worldItem.Attributes -band [IO.FileAttributes]::ReparsePoint)){
        throw 'Pasta mundos não é uma pasta QA real.'
    }
    $scenes=@(
        @('dot_qa_villager_claims','qa-reivindicacoes-da-vila','VILLAGER_CLAIMS_PREPARE_OK villagers=2 xp=6,2 station=1 bed=1 items=2 reopened=1'),
        @('dot_qa_coguvaca','qa-coguvacas-e-ensopado','MOOSHROOM_PREPARE_OK red=1 brown=1 cow=1 reach=3 version=66'),
        @('dot_qa_alimentos_curral','qa-alimentos-do-curral','GENERAL_FARM_FOODS_PREPARE_OK species=3 adults=6 gates=3 reach=6 reopened=1 source_unchanged=1'),
        @('dot_qa_porco_montaria','qa-montaria-de-porco','GENERAL_PIG_PREPARE_OK adult=1 saddles=2 rod=1 wall=1 reopened=1 source_unchanged=1'),
        @('dot_qa_lobo','qa-lobo-e-domesticacao','GENERAL_WOLF_PREPARE_OK adult=1 bones=12 reach=1 version=76 reopened=1 source_unchanged=1'),
        @('dot_qa_colmeia_toque_suave','qa-colmeia-toque-suave','HIVE_BUNDLE_PREPARE_OK nest=1 honey=5 bees=3 silk=1 legacy=56 reopened=1'),
        @('dot_qa_placas_estilo','qa-placas-cor-brilho-e-cera','SIGN_STYLE_PREPARE_OK signs=2 editable=1 waxed=1 version=61 reopened=1'),
        @('dot_qa_bloco_mel','qa-bloco-de-mel','HONEY_PREPARE_OK honey=23 craft=1 piston=1 version=64 reopened=1'),
        @('dot_qa_correntes','qa-correntes-de-ferro','CHAIN_PREPARE_OK axes=3 chains=12 version=65 reopened=1'),
        @('dot_qa_carvalho_descascado','qa-carvalho-descascado','OAK_PREPARE_OK states=6 version=68 reopened=1'),
        @('dot_qa_placa_suspensa','qa-placa-suspensa-seca','HANGING_QA_PREPARE_OK poses=3 version=72 reopened=1'),
        @('dot_qa_suporte_armadura','qa-suporte-de-armadura','ARMOR_STAND_PREPARE_QA_OK stands=2 equipment=4 version=74 reopened=1'),
        @('dot_qa_vaso_flor','qa-argila-e-vasos','FLOWER_POT_PREPARE_QA_OK pots=9 clay=4 furnace=1 version=75 reopened=1'),
        @('dot_qa_ejetor','qa-ejetor-e-dispensador','DROPPER_PREPARE_OK horizontal=1 vertical=1 bucket=1 reopened=1'),
        @('dot_qa_jukebox','qa-toca-discos','JUKEBOX_QA_PREPARE_OK boxes=1 comparator=1 lamp=1 discs=2 recipe=1 resources=runtime reopens=1'),
        @('dot_qa_avancos','qa-avancos','ADVANCEMENT_SCREEN_SCENE_OK drops=3 units=9 table=1 bread=2 hunger=12 progress=0')
    )
    $hashes=@{}
    $worlds=@()
    $machineScene19=$false
    $arena19=$false
    foreach($scene in $scenes){
        $tool=Get-Item -LiteralPath (Join-Path $Examples ($scene[0]+'.exe')) -Force
        if($tool.PSIsContainer -or ($tool.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Preparador inválido $($scene[0])"}
        $stage=Join-Path $Scratch ('geral18-'+$scene[1])
        if(Test-Path -LiteralPath $stage){throw "Stage já existe: $($scene[1])"}
        $dest=Join-Path $worldRoot $scene[1]
        if(Test-Path -LiteralPath $dest){throw "Mundo já existe: $($scene[1])"}
        $output=@(& $tool.FullName $stage)
        $status=$LASTEXITCODE
        $output | ForEach-Object { Write-Host $_ }
        if($status -ne 0 -or $output -cnotcontains $scene[2]){throw "Não ficou pronto: $($scene[1])"}
        if($env:GITHUB_REF_NAME -cin @('dot/previa-geral-19','dot/previa-geral-20','dot/previa-geral-21','dot/previa-geral-22','dot/previa-geral-23')){
            if($scene[1] -ceq 'qa-ejetor-e-dispensador'){
                if($output -cnotcontains 'GENERAL19_MACHINE_PREPARE_OK stations=6 wheat=1 water=1 sheep=1 paper=1 helmet=1 elytra=1 reopened=1'){
                    throw 'As seis estações Geral19 não foram preparadas.'
                }
                $machineScene19=$true
            }
            if($scene[1] -ceq 'qa-avancos'){
                if($output -cnotcontains 'ADVANCEMENT_ARENA_PREPARE_OK worlds=1 cows=2 wolf=1 cod=1 chest=3 potion=1 walk=1 portal_unchanged=1 reopened=1 source_unchanged=1'){
                    throw 'A arena ampliada Geral19 não foi preparada.'
                }
                $arena19=$true
            }
        }
        $stageItem=Get-Item -LiteralPath $stage -Force
        if(-not $stageItem.PSIsContainer -or ($stageItem.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Stage inválido'}
        $relative=@("mundos/$($scene[1])/meta.cfg","mundos/$($scene[1])/mundo.dvxl")
        if($scene[1] -ceq 'qa-avancos'){
            $relative += @("mundos/$($scene[1])/qa-avancos-world.txt",'qa-avancos-root.txt')
        }
        $files=@(Get-ChildItem -LiteralPath $stage -Recurse -Force -File)
        if($files.Count -ne $relative.Count){throw "Quantidade de arquivos inesperada $($scene[1])"}
        foreach($r in $relative){
            $f=Get-Item -LiteralPath (Join-Path $stage $r) -Force
            if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Arquivo QA inválido $r"}
            $hashes[$r]=(Get-FileHash -LiteralPath $f.FullName).Hash
        }
        Move-Item -LiteralPath (Join-Path $stage ("mundos/"+$scene[1])) -Destination $worldRoot
        if($scene[1] -ceq 'qa-avancos'){
            $marker=Join-Path $QaRoot 'qa-avancos-root.txt'
            if(Test-Path -LiteralPath $marker){throw 'Marcador de avanços já existe'}
            Move-Item -LiteralPath (Join-Path $stage 'qa-avancos-root.txt') -Destination $QaRoot
        }
        foreach($r in $relative){
            if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r]){throw "Arquivo modificado ao montar $r"}
        }
        Remove-Item -LiteralPath $stage -Recurse
        $worlds+= $scene[1]
    }
    Write-Host "GENERAL18_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count)"
    return [pscustomobject]@{Worlds=$worlds;Hashes=$hashes;MachineScene19=$machineScene19;Arena19=$arena19}
}

# Cenas novas em pastas descartáveis, nenhuma gravação em mundos pessoais.
function Add-Geral21Scenes([string]$QaRoot,[string]$Examples,[string]$TempRoot) {
    $spec = @(
        @('dot_qa_cozinha','qa-cozinha-e-efeitos','GENERAL_FOOD_KITCHEN_PREPARE_OK supplies=8 table=1 hunger=7 health=12 reopened=1 source_unchanged=1'),
        @('dot_qa_peixes_exoticos','qa-baiacu-e-peixes-tropicais','GENERAL_EXOTIC_FISH_PREPARE_OK puffer=1 tropical=2 patterns=2 names=3 buckets=3 version=102 source_unchanged=1'),
        @('dot_qa_slimes','qa-slimes-e-cubos-de-magma','SLIME_PREPARE_OK mobs=2 size4=2 save=100 reopens=1'),
        @('dot_qa_husks','qa-zumbis-do-deserto','HUSK_PREPARE_OK mobs=2 basin=1 save=103 reopens=1'),
        @('dot_qa_cave_spiders','qa-aranhas-das-cavernas','CAVE_SPIDER_PREPARE_OK mobs=2 save=104 reopens=1'),
        @('dot_qa_ejetor_avancado','qa-ejetor-escudo-e-suporte','GENERAL_ADV_MACHINE_PREPARE_OK shield=1 stand=1 dye=2 stations=3 reopened=1 source_unchanged=1')
    )
    $worlds=@()
    $hashes=@{}
    foreach ($scene in $spec) {
        $slug=$scene[1]
        $stage=Join-Path $TempRoot ("techcraft-geral21-stage-" + $slug)
        $target=Join-Path $QaRoot ("mundos/" + $slug)
        if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $target)) { throw "Cena já existe: $slug" }
        $out=@(& (Join-Path $Examples ($scene[0] + '.exe')) $stage)
        $status=$LASTEXITCODE
        $out | Write-Host
        if ($status -ne 0 -or $out -cnotcontains $scene[2]) { throw "Preparação Geral21 falhou: $slug" }
        $dir=Join-Path $stage ("mundos/" + $slug)
        $relative=@("mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl")
        $files=@(Get-ChildItem -LiteralPath $stage -Recurse -File -Force)
        if ($files.Count -ne $relative.Count) { throw "Arquivos inesperados: $slug" }
        foreach($r in $relative) {
            $f=Get-Item -LiteralPath (Join-Path $stage $r) -Force
            if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Arquivo inválido: $r" }
            $hashes[$r]=(Get-FileHash -LiteralPath $f.FullName).Hash
        }
        Move-Item -LiteralPath $dir -Destination (Join-Path $QaRoot 'mundos')
        foreach ($r in $relative) {
            if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r]){throw "Conteúdo mudou: $r"}
        }
        Remove-Item -LiteralPath $stage -Recurse
        $worlds += $slug
    }
    Write-Host "GENERAL21_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count)"
    return @{Worlds=$worlds;Hashes=$hashes}
}

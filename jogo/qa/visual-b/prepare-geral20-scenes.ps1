# Cenas novas em pastas descartáveis, nenhuma gravação em mundos pessoais.
function Add-Geral20Scenes([string]$QaRoot,[string]$Examples,[string]$TempRoot) {
    $spec = @(
        @('dot_qa_farol_efeitos','qa-farol-e-efeitos-sobrepostos','GENERAL_BEACON_EFFECTS_PREPARE_OK level=4 radius=50 walkway=1 potion=1 milk=1 version=83 source_unchanged=1'),
        @('dot_qa_lobos_variantes','qa-nove-lobos-e-coleiras','GENERAL_WOLF_VARIANTS_PREPARE_OK variants=9 collars=9 seated=9 version=82 source_unchanged=1'),
        @('dot_qa_tatu_cria','qa-tatu-e-filhote','GENERAL_ARMADILLO_BREED_PREPARE_OK adults=2 brushes=2 eyes=8 reach=1 version=81 reopened=1 source_unchanged=1'),
        @('dot_qa_peixes','qa-salmao-e-bacalhau','GENERAL_FISH_PREPARE_OK cod=1 salmon=1 named=2 buckets=2 version=96 source_unchanged=1'),
        @('dot_qa_bruxa','qa-bruxa','WITCH_PREPARE_OK witches=1 save=95 reopens=1'),
        @('dot_qa_nota','qa-bloco-musical','NOTE_GERAL_PREPARE_OK notes=3 gold=1 iron=1 muted=1 lever=1 version=93 reopened=1 source_unchanged=1'),
        @('dot_qa_bagas','qa-bagas-doces-e-luminosas','GLOW_VINE_PREPARE_OK worlds=1 bushes=3 vines=3 glowing=2 supplies=4 reopened=1 source_unchanged=1')
    )
    $worlds=@()
    $hashes=@{}
    foreach ($scene in $spec) {
        $slug=$scene[1]
        $stage=Join-Path $TempRoot ("techcraft-geral20-stage-" + $slug)
        $target=Join-Path $QaRoot ("mundos/" + $slug)
        if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $target)) { throw "Cena já existe: $slug" }
        $out=@(& (Join-Path $Examples ($scene[0] + '.exe')) $stage)
        $status=$LASTEXITCODE
        $out | Write-Host
        if ($status -ne 0 -or $out -cnotcontains $scene[2]) { throw "Preparação Geral20 falhou: $slug" }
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
    Write-Host "GENERAL20_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count)"
    return @{Worlds=$worlds;Hashes=$hashes}
}

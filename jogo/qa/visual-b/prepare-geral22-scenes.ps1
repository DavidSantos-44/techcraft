# Cenas novas em pastas descartáveis, nenhuma gravação em mundos pessoais.
function Add-Geral22Scenes([string]$QaRoot,[string]$Examples,[string]$TempRoot) {
    $spec = @(
        @('dot_qa_strays','qa-flechas-com-efeitos-e-esqueleto-errante','TIPPED_PREPARE_OK stray=1 tipped=16 save=106 reopens=1'),
        @('dot_qa_shulker_maquinas','qa-caixa-shulker','GENERAL_SHULKER_MACHINE_PREPARE_OK slots=27 named=1 droppers=2 chest=1 reopened=1 ordinary_refused=1 source_unchanged=1'),
        @('dot_qa_lingering','qa-pocoes-persistentes-e-flechas','LINGERING_PREPARE_OK bottles=3 arrows=16 fuel=2 cloud=1 save=108 reopens=1')
    )
    $worlds=@()
    $hashes=@{}
    foreach ($scene in $spec) {
        $slug=$scene[1]
        $stage=Join-Path $TempRoot ("techcraft-geral22-stage-" + $slug)
        $target=Join-Path $QaRoot ("mundos/" + $slug)
        if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $target)) { throw "Cena já existe: $slug" }
        $out=@(& (Join-Path $Examples ($scene[0] + '.exe')) $stage)
        $status=$LASTEXITCODE
        $out | Write-Host
        if ($status -ne 0 -or $out -cnotcontains $scene[2]) { throw "Preparação Geral22 falhou: $slug" }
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
    Write-Host "GENERAL22_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count)"
    return @{Worlds=$worlds;Hashes=$hashes}
}

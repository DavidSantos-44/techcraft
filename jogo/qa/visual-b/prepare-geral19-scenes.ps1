# Somente as cenas extras desta rodada. O catálogo Geral18 continua intacto.
function Add-Geral19Scenes([string]$QaRoot,[string]$Examples,[string]$TempRoot) {
    $spec = @(
        @('dot_qa_barril','qa-barris','BARREL_PREPARE_QA_OK forms=6 covered=1 hopper=1 stores=8 version=77 reopened=1'),
        @('dot_qa_cacau','qa-cacau-e-biscoito','COCOA_PREPARE_OK blank_log=1 ripe=1 beans=2 meal=4 wheat=4 table=1 hunger=8 reopened=1 source_unchanged=1')
    )
    $worlds=@()
    $hashes=@{}
    foreach ($scene in $spec) {
        $slug=$scene[1]
        $stage=Join-Path $TempRoot ("techcraft-geral19-stage-" + $slug)
        $target=Join-Path $QaRoot ("mundos/" + $slug)
        if ((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $target)) {
            throw "A cena Geral19 já existe: $slug"
        }
        $out=@(& (Join-Path $Examples ($scene[0] + '.exe')) $stage)
        $status=$LASTEXITCODE
        $out | Write-Host
        if ($status -ne 0 -or $out -cnotcontains $scene[2]) { throw "Preparação Geral19 falhou: $slug" }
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
        foreach($r in $relative) {
            if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r]){throw "Conteúdo mudou: $r"}
        }
        Remove-Item -LiteralPath $stage -Recurse
        $worlds += $slug
    }
    Write-Host "GENERAL19_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count)"
    return @{Worlds=$worlds;Hashes=$hashes}
}

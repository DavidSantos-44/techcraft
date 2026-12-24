# Two scenes prepared from the same checkout. School signatures are
# independent of advancements and shulker, so no profile crosses saves.
function Add-Geral23Scenes([string]$QaRoot,[string]$Examples,[string]$TempRoot) {
    $spec=@(
        @('dot_qa_cardume','qa-cardume-de-peixes','GENERAL_SCHOOL_PREPARE_OK species=4 fish=10 tanks=3 buckets=3 signed=1 reopened=1 source_unchanged=1'),
        @('dot_qa_bolo_comparador','qa-bolo-e-comparador','GENERAL_CAKE_COMPARATOR_PREPARE_OK bites=7 signal=14 lamps=14 wires=14 hunger=2 frame=0 eye=1 reopened=1 source_unchanged=1')
    )
    $worlds=@();$hashes=@{}
    foreach($scene in $spec){
        $slug=$scene[1];$stage=Join-Path $TempRoot ("techcraft-geral23-stage-"+$slug)
        $target=Join-Path $QaRoot ("mundos/"+$slug)
        if((Test-Path -LiteralPath $stage) -or (Test-Path -LiteralPath $target)){throw "Cena já existe: $slug"}
        $out=@(& (Join-Path $Examples ($scene[0]+'.exe')) $stage);$status=$LASTEXITCODE;$out|Write-Host
        if($status -ne 0 -or $out -cnotcontains $scene[2]){throw "Preparação Geral23 falhou: $slug"}
        $dir=Join-Path $stage ("mundos/"+$slug)
        $relative=@("mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl")
        $school=$slug -ceq 'qa-cardume-de-peixes'
        if($school){$relative+=@("mundos/$slug/qa-cardume-world.txt",'qa-cardume-root.txt')}
        $files=@(Get-ChildItem -LiteralPath $stage -Recurse -File -Force)
        if($files.Count -ne $relative.Count){throw "Arquivos inesperados: $slug"}
        foreach($r in $relative){
            $f=Get-Item -LiteralPath (Join-Path $stage $r) -Force
            if($f.PSIsContainer -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Arquivo inválido: $r"}
            $hashes[$r]=(Get-FileHash -LiteralPath $f.FullName).Hash
        }
        if($school){
            $marker=Join-Path $QaRoot 'qa-cardume-root.txt'
            if(Test-Path -LiteralPath $marker){throw 'Marcador de cardume já existe.'}
            Move-Item -LiteralPath (Join-Path $stage 'qa-cardume-root.txt') -Destination $marker
        }
        Move-Item -LiteralPath $dir -Destination (Join-Path $QaRoot 'mundos')
        foreach($r in $relative){
            if((Get-FileHash -LiteralPath (Join-Path $QaRoot $r)).Hash -cne $hashes[$r]){throw "Conteúdo mudou: $r"}
        }
        Remove-Item -LiteralPath $stage -Recurse
        $worlds += $slug
    }
    Write-Host "GENERAL23_SCENES_ASSEMBLED_OK worlds=$($worlds.Count) files=$($hashes.Count)"
    return @{Worlds=$worlds;Hashes=$hashes}
}

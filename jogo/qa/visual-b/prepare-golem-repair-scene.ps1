# Independent stage helper: never modifies an existing room or package version.
# Integrator must add the four hashes to the consolidated T manifest whitelist.
function Copy-GolemRepairStage([string]$Stage,[string]$QaRoot) {
    $ErrorActionPreference='Stop'
    function Real([string]$path,[bool]$directory) {
        $f=Get-Item -LiteralPath $path -Force
        if($f.PSIsContainer -ne $directory -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw "Arquivo/pasta QA inválido: $path"}
        return $f
    }
    $stageDir=Real $Stage $true
    $root=Real $QaRoot $true
    if($root.Name -cne 'qa-end-nativo' -or $stageDir.FullName -ceq $root.FullName){throw 'Raiz QA consolidada inválida.'}
    $worlds=Real (Join-Path $root.FullName 'mundos') $true
    $slug='qa-reparo-golem'
    $marker='qa-golem-repair-root.txt';$worldMarker='qa-golem-repair-world.txt'
    $paths=@($marker,"mundos/$slug/$worldMarker","mundos/$slug/meta.cfg","mundos/$slug/mundo.dvxl")
    $target=Join-Path $worlds.FullName $slug
    $targetMarker=Join-Path $root.FullName $marker
    if((Test-Path -LiteralPath $target) -or (Test-Path -LiteralPath $targetMarker)){throw 'Cena ou marker já existe.'}
    $room=Real (Join-Path $stageDir.FullName "mundos/$slug") $true
    $null=Real (Join-Path $stageDir.FullName 'mundos') $true
    $files=@(Get-ChildItem -LiteralPath $stageDir.FullName -Recurse -Force -File)
    $dirs=@(Get-ChildItem -LiteralPath $stageDir.FullName -Recurse -Force -Directory)
    if($files.Count -ne 4 -or $dirs.Count -ne 2){throw 'Stage do golem contém arquivos extras.'}
    $hashes=@{}
    foreach($p in $paths){
        $f=Real (Join-Path $stageDir.FullName $p) $false
        $hashes[$p]=(Get-FileHash -LiteralPath $f.FullName).Hash.ToLowerInvariant()
    }
    foreach($spec in @(@{P=$marker;Text="TECHCRAFT QA GOLEM REPAIR ROOT 1`n"},@{P="mundos/$slug/$worldMarker";Text="TECHCRAFT QA GOLEM REPAIR WORLD 1`n"})){
        $expected=[Convert]::ToBase64String([Text.Encoding]::ASCII.GetBytes($spec.Text))
        $actual=[Convert]::ToBase64String([IO.File]::ReadAllBytes((Join-Path $stageDir.FullName $spec.P)))
        if($actual -cne $expected){throw 'Marker do golem inválido.'}
    }
    try {
        Copy-Item -LiteralPath $room.FullName -Destination $worlds.FullName -Recurse
        Copy-Item -LiteralPath (Join-Path $stageDir.FullName $marker) -Destination $targetMarker
        foreach($p in $paths){
            if((Get-FileHash -LiteralPath (Join-Path $stageDir.FullName $p)).Hash.ToLowerInvariant() -cne $hashes[$p] -or
               (Get-FileHash -LiteralPath (Join-Path $root.FullName $p)).Hash.ToLowerInvariant() -cne $hashes[$p]){throw "Cópia inválida: $p"}
        }
    } catch {
        # Only the two names proven absent above belong to this transaction.
        if(Test-Path -LiteralPath $target){Remove-Item -LiteralPath $target -Recurse -Force}
        if(Test-Path -LiteralPath $targetMarker){Remove-Item -LiteralPath $targetMarker -Force}
        throw
    }
    Write-Host "GOLEM_REPAIR_STAGE_COPY_OK worlds=1 files=4 source_unchanged=1"
    return @{Worlds=@($slug);Hashes=$hashes}
}
function Add-GolemRepairScene([string]$QaRoot,[string]$Examples,[string]$TempRoot) {
    $ErrorActionPreference='Stop'
    $tool=Get-Item -LiteralPath (Join-Path $Examples 'dot_qa_golem_repair.exe') -Force
    if($tool.PSIsContainer -or ($tool.Attributes -band [IO.FileAttributes]::ReparsePoint)){throw 'Preparador inválido.'}
    $stage=Join-Path $TempRoot ('tc-golem-repair-'+[guid]::NewGuid().ToString('N'))
    $out=@(& $tool.FullName $stage);$status=$LASTEXITCODE;$out|Write-Host
    if($status -ne 0 -or $out -cnotcontains 'GOLEM_REPAIR_STAGE_OK seed=910123 golem=1 health=40 iron=4 signed_root=1 signed_world=1 reopened=1 files=4'){throw 'Cena do golem não verificada.'}
    $result=Copy-GolemRepairStage $stage $QaRoot
    return $result
}

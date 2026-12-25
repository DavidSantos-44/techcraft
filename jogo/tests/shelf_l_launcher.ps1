$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot '../qa/visual-b/Liga-Raiz-Geral.ps1')
. (Join-Path $PSScriptRoot '../qa/visual-b/Liga-Estante-Geral40.ps1')
$root=Join-Path ([IO.Path]::GetTempPath()) ('tc-shelf-l-helper-'+[Guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $root
$utf8=[Text.UTF8Encoding]::new($false)
function Write-Exact($path,$text){[IO.File]::WriteAllText($path,$text,$utf8)}
function Refuse([scriptblock]$action){$bad=$false;try{& $action|Out-Null}catch{$bad=$true};if(-not $bad){throw 'L helper accepted a refused fixture.'}}
try{
    $package=Geral-Real $root $true
    $normal=Join-Path $package 'TechCraft.exe';$shelf=Join-Path $package 'TechCraft-Shelf.exe';$jar=Join-Path $package 'fixture.jar'
    Write-Exact $normal 'normal';Write-Exact $shelf 'shelf';Write-Exact $jar 'synthetic'
    $n=(Get-FileHash -LiteralPath $normal).Hash.ToLowerInvariant();$l=(Get-FileHash -LiteralPath $shelf).Hash.ToLowerInvariant()
    $source='a'*40;$manifest=Join-Path $package 'previa-manifesto.json'
    $m=[ordered]@{tipo='previa-geral-40';fonte=$source;sha256=$n;sha256_shelf=$l;sha256_perf=('b'*64);sha256_stonecutter=('c'*64)}
    Write-Exact $manifest ($m|ConvertTo-Json -Compress)
    $lr=Join-Path $package 'qa-estante-entalhada';$room=Join-Path $lr 'mundos/qa-estante'
    $null=New-Item -ItemType Directory -Path $room -Force
    Write-Exact (Join-Path $lr 'atualizador.txt') 'off'
    Write-Exact (Join-Path $lr 'qa-estante-root.txt') "TECHCRAFT CSQ1 TEST ROOT`n"
    $worldMarker=Join-Path $room 'qa-estante-world.txt';Write-Exact $worldMarker "TECHCRAFT CSQ1 TEST ROOM`n"
    Write-Exact (Join-Path $room 'meta.cfg') 'fixture';$save=Join-Path $room 'mundo.dvxl';Write-Exact $save 'fixture'
    $marker=Join-Path $lr 'techcraft-geral-root.txt';Write-Exact $marker "TECHCRAFT GERAL ROOT 1`nmode=L`ntipo=previa-geral-40`nsource=$source`nexe_sha256=$l`nrelative=qa-estante-entalhada"
    $before=(Get-FileHash -LiteralPath $save).Hash;$markerBefore=(Get-FileHash -LiteralPath $marker).Hash
    $env:TECHCRAFT_QA_STONECUTTER='1';$env:TECHCRAFT_QA_RECOVERY_COMPASS='1'
    $bound=Set-GeralShelfLaunchRoot $package $normal $jar
    if($bound.Exe -ine $shelf -or $bound.Mode -cne 'L' -or $env:TECHCRAFT_GERAL_LAUNCH_MODE -cne 'L' -or
       $env:TECHCRAFT_QA_SHELF -cne '1' -or $env:TECHCRAFT_QA_SHELF_ROOT -ine $lr -or
       $env:TECHCRAFT_QA_STONECUTTER -or $env:TECHCRAFT_QA_RECOVERY_COMPASS){throw 'L helper binding mismatch.'}
    Clear-GeralShelfLaunchRoot
    $m.sha256_shelf=$n;Write-Exact $manifest ($m|ConvertTo-Json -Compress)
    Refuse {Set-GeralShelfLaunchRoot $package $normal $jar}
    $m.sha256_shelf=$l;$m.sha256_recovery=$l;Write-Exact $manifest ($m|ConvertTo-Json -Compress)
    Refuse {Set-GeralShelfLaunchRoot $package $normal $jar}
    $m.Remove('sha256_recovery');Write-Exact $manifest ($m|ConvertTo-Json -Compress)
    $other=Join-Path $lr 'mundos/other';$null=New-Item -ItemType Directory -Path $other
    Refuse {Set-GeralShelfLaunchRoot $package $normal $jar};Remove-Item -LiteralPath $other
    Write-Exact $worldMarker 'wrong';Refuse {Set-GeralShelfLaunchRoot $package $normal $jar}
    if((Get-FileHash -LiteralPath $save).Hash -cne $before -or (Get-FileHash -LiteralPath $marker).Hash -cne $markerBefore){throw 'L helper altered fixture.'}
    Write-Host 'SHELF_L_HELPER_OK root=1 exe=1 env=1 collision=2 mixed_flags_cleared=2 extra_world=1 marker=1 untouched=1'
}finally{Clear-GeralShelfLaunchRoot;Remove-Item -LiteralPath $root -Recurse -Force -ErrorAction SilentlyContinue}

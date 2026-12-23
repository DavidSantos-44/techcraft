# Mesmo entrypoint S3, formato de marker e slot isolado para payload completo.
param([Parameter(Mandatory=$true)][string]$ProbeExe)
$ErrorActionPreference='Stop'
$base=Join-Path ([IO.Path]::GetTempPath()) ('tc-s4-'+[guid]::NewGuid().ToString('N'))
$root=Join-Path $base 'mundo-nascentes-runtime-piloto'
New-Item -ItemType Directory -Path (Join-Path $root 'mundos') -Force|Out-Null
$exe=Join-Path $base $(if($IsWindows){'probe.exe'}else{'probe'})
Copy-Item -LiteralPath $ProbeExe -Destination $exe
if(-not $IsWindows){chmod +x $exe}
$sha=(Get-FileHash -LiteralPath $exe).Hash.ToLowerInvariant()
$recipe='79e9eabca0dd8a0c7d3c1b25a2aa095395b49376'
$id=('0'*30)+'2a'
Set-Content -LiteralPath (Join-Path $root 'atualizador.txt') 'off' -Encoding ascii -NoNewline
Set-Content -LiteralPath (Join-Path $root 'runtime-nascentes.qa') "TC_SPRING_RUNTIME_VOLATILE_V1`nrecipe=$recipe`nexe_sha256=$sha" -Encoding ascii -NoNewline
Set-Content -LiteralPath (Join-Path $root 'runtime-world.id') "TC_SPRING_RUNTIME_PERSIST_FULL_V1`nrecipe=$recipe`nexe_sha256=$sha`nworld=$id`nseed=0`nepoch=1" -Encoding ascii -NoNewline
$env:TECHCRAFT_NASCENTES_RUNTIME_SESSION='1';$env:TECHCRAFT_NASCENTES_NOVO_MUNDO='1';$env:TECHCRAFT_UPDATE_URL='off'
$counter=0
function Run-Full([string]$operation,[int]$code,[string]$marker){
    $script:counter++
    $stdout=Join-Path $base "stdout-$($script:counter).txt";$stderr=Join-Path $base "stderr-$($script:counter).txt"
    $process=Start-Process -FilePath $exe -WorkingDirectory $root -ArgumentList @($operation,'0',$id) -RedirectStandardOutput $stdout -RedirectStandardError $stderr -Wait -PassThru
    $output=(Get-Content -LiteralPath $stdout -Raw)+(Get-Content -LiteralPath $stderr -Raw)
    if($process.ExitCode -ne $code -or $output -cnotmatch ([regex]::Escape($marker))){throw "Recusa inesperada: $output"}
    return $output
}
try{
    $created=Run-Full 'create-full' 0 'SPRING_S4_PAYLOAD_CREATED';Write-Output $created
    $identity=[regex]::Match($created,'SPRING_S4_PAYLOAD_CREATED bytes=(\d+) sha256=([0-9a-f]{64})')
    if(-not $identity.Success){throw 'Payload não identificado'}
    $bytes=$identity.Groups[1].Value;$payloadSha=$identity.Groups[2].Value
    $slot=Join-Path $root 'world.full.spr3';$slotSha=(Get-FileHash -LiteralPath $slot).Hash
    Write-Output (Run-Full 'restore' 1 'Identity')
    Write-Output (Run-Full 'create-full' 1 'Occupied')
    for($i=0;$i -lt 2;$i++){
        $restored=Run-Full 'restore-full' 0 'SPRING_S4_PAYLOAD_REOPEN_OK player=1 inventory=2 exp=27 drops=1 orbs=1 inactive=2 discovery=1';Write-Output $restored
        if($restored -cnotmatch "bytes=$bytes sha256=$payloadSha" -or
            $restored -cnotmatch 'SPRING_S3_RESTORE_OK sources_removed=2 cold_exact=1 veto=1 slot_unchanged=1' -or
            (Get-FileHash -LiteralPath $slot).Hash -cne $slotSha){throw 'Payload ou fonte alterados'}
    }
    if(Test-Path -LiteralPath (Join-Path $root 'world.spr3')){throw 'S4 usou slot S3'}
    if(@(Get-ChildItem -LiteralPath (Join-Path $root 'mundos') -Force).Count -ne 0){throw 'Mundos não vazios'}
    Write-Output 'SPRING_S4_PROCESS_MATRIX_OK reopens=2 payload_exact=1 slot_exact=1 player=1 inventory=2 exp=27 drops=1 orbs=1 inactive=2 discovery=1 world_only_refused=1 worlds_empty=1'
}finally{Remove-Item -LiteralPath $base -Recurse -Force}

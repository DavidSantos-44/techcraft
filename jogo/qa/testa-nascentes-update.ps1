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
    Write-Output (Run-Full 'create-full' 0 'SPRING_S4_PAYLOAD_CREATED')
    $slot=Join-Path $root 'world.full.spr3';$pending=Join-Path $root 'world.full.spr3.pending'
    $old=(Get-FileHash -LiteralPath $slot).Hash
    Write-Output (Run-Full 'abort-advance-full' 0 'SPRING_S5_ABORT_UPDATE_OK old_exact=1 pending=1 dry=2')
    if((Get-FileHash -LiteralPath $slot).Hash -cne $old -or -not (Test-Path -LiteralPath $pending -PathType Leaf)){throw 'Abort alterou slot anterior'}
    $prepared=(Get-FileHash -LiteralPath $pending).Hash
    if($prepared -ceq $old){throw 'Preparação não modificou estado'}
    Write-Output (Run-Full 'restore-full' 1 'Pending')
    if((Get-FileHash -LiteralPath $slot).Hash -cne $old -or (Get-FileHash -LiteralPath $pending).Hash -cne $prepared){throw 'Recusa alterou arquivos'}
    # Somente o runner em root descartável descarta seu próprio pending.
    Remove-Item -LiteralPath $pending
    Write-Output (Run-Full 'advance-full' 0 'SPRING_S5_UPDATE_OK dry=2')
    $new=(Get-FileHash -LiteralPath $slot).Hash
    if($new -cne $prepared -or (Test-Path -LiteralPath $pending)){throw 'Commit não coincide com preparação'}
    Write-Output (Run-Full 'restore-advanced' 0 'SPRING_S5_RESTORE_ADVANCED_OK dry=2')
    if((Get-FileHash -LiteralPath $slot).Hash -cne $new -or (Test-Path -LiteralPath $pending)
        -or @(Get-ChildItem -LiteralPath (Join-Path $root 'mundos') -Force).Count -ne 0){throw 'Reabertura alterou slot'}
    Write-Output "SPRING_S5_PROCESS_MATRIX_OK aborted=1 old_exact=1 pending_refused=1 commit=1 staged_equals_commit=1 advanced_reopen=1 dry=2 slot_exact=1 worlds_empty=1 old_sha256=$old new_sha256=$new"
}finally{Remove-Item -LiteralPath $base -Recurse -Force}

# Runs unchanged in PowerShell 5.1 and PowerShell 7; no module-dependent hash.
$ErrorActionPreference='Stop'
. (Join-Path $PSScriptRoot 'Liga-Raiz-Geral.ps1')
$root=Join-Path ([IO.Path]::GetTempPath()) ('tc-hash-'+[guid]::NewGuid().ToString('N'))
[IO.Directory]::CreateDirectory($root)|Out-Null
try{
    $file=Join-Path $root 'known [literal] abc.bin'
    [IO.File]::WriteAllBytes($file,[byte[]](97,98,99))
    $known='BA7816BF8F01CFEA414140DE5DAE2223B00361A396177A9CB410FF61F20015AD'
    $got=Geral-FileHash -LiteralPath $file -Algorithm SHA256
    if($got.Hash -cne $known -or $got.Algorithm -cne 'SHA256' -or (Geral-FileHash $file).Hash -cne $known){throw 'SHA256 known vector wrong'}
    if([IO.File]::ReadAllText($file) -cne 'abc'){throw 'Hash wrote input'}
    $failed=$false;try{$null=Geral-FileHash -LiteralPath $file -Algorithm MD5}catch{$failed=$true};if(-not $failed){throw 'Non-SHA algorithm accepted'}
    $failed=$false;try{$null=Geral-FileHash -LiteralPath $root}catch{$failed=$true};if(-not $failed){throw 'Directory accepted'}
    Write-Output ('GERAL_FILEHASH_OK PS='+$PSVersionTable.PSVersion.Major+' literal=1 known_vector=1 input_unchanged=1 invalid_refused=2')
}finally{[IO.Directory]::Delete($root,$true)}

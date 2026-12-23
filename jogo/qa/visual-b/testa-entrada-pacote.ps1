# Testa entrada real de um pacote completo já montado, com manifesto FINAL.
# Nunca executa jogo normal ou save do usuário. O pacote fonte é somente leitura.
param([Parameter(Mandatory=$true)][string]$PackageRoot,[Parameter(Mandatory=$true)][string]$JavaJar,[switch]$ExpectEye)
$ErrorActionPreference='Stop'
if($env:GITHUB_ACTIONS -cne 'true'){throw 'Runner reservado ao CI.'}
$src=(Get-Item -LiteralPath $PackageRoot).FullName
$root=Join-Path ([IO.Path]::GetTempPath()) ('tc-geral-entrada-'+[guid]::NewGuid().ToString('N'))
. (Join-Path $src 'Liga-Raiz-Geral.ps1')
Geral-Tree $src
$before=Geral-WorldSnapshot (Join-Path $src 'qa-end-nativo')
try{
    Copy-Item -LiteralPath $src -Destination $root -Recurse
    $env:TECHCRAFT_GERAL_PROVA_ROOT=$root
    $env:TECHCRAFT_JAVA_REF=(Get-Item -LiteralPath $JavaJar).FullName
    $launcher=Join-Path $root 'Jogar-Geral.ps1'
    $lines=@();$eyeLines=@()
    foreach($flags in @('', '-MundoNovo', '-NascentesPiloto', '-MalhaAB')){
        $arglist=@('-NoProfile','-ExecutionPolicy','Bypass','-File',$launcher,'-ProvarProcesso')
        if($flags){$arglist+=@($flags)}
        $out=@(& powershell.exe @arglist)
        $status=$LASTEXITCODE
        $out|Write-Output
        if($status -ne 0){throw "Entrada do pacote falhou: $flags"}
        $lines+=@($out|Where-Object {$_ -cmatch '^GENERAL_LAUNCH_ENTRY_OK mode=(T|N|S|M-A|M-B) writes=0 log=0$'})
        $eyeLines+=@($out|Where-Object {$_ -cmatch '^EYE_ROOT_SCOPE enabled=[01] mode=(T|N|S|M-A|M-B)$'})
    }
    if($lines.Count -ne 5){throw 'Faltaram modos reais do pacote.'}
    if($ExpectEye){
        if($eyeLines.Count -ne 5 -or $eyeLines -cnotcontains 'EYE_ROOT_SCOPE enabled=1 mode=T'){throw 'Cena Eye não autenticada em T'}
        foreach($m in @('N','S','M-A','M-B')){if($eyeLines -cnotcontains "EYE_ROOT_SCOPE enabled=0 mode=$m"){throw "Eye escapou de T: $m"}}
        Write-Output 'EYE_PACKAGE_ENTRY_OK T_on=1 other_modes_off=4'
    }
    foreach($mode in @('T','N','S','M-A','M-B')){
        if($lines -cnotcontains "GENERAL_LAUNCH_ENTRY_OK mode=$mode writes=0 log=0"){throw "Faltou $mode"}
    }
    if(@(Get-ChildItem -LiteralPath $root -Recurse -File -Filter 'jogo.log').Count -ne 0){throw 'Prova criou log.'}
    if((Geral-WorldSnapshot (Join-Path $src 'qa-end-nativo')) -cne $before){throw 'Pacote fonte alterado.'}
    Write-Output 'GENERAL_PACKAGE_ENTRY_OK modes=5 source_unchanged=1 no_game_writes=1 no_log=1'
}finally{
    $env:TECHCRAFT_GERAL_PROVA_ROOT=$null
    if(Test-Path -LiteralPath $root){Remove-Item -LiteralPath $root -Recurse -Force}
}

$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'Cidade-End-Qa.ps1')
$root = Join-Path ([IO.Path]::GetTempPath()) ('tc-cidade-qa-' + [Guid]::NewGuid().ToString('N'))
try {
    $incomplete = Join-Path $root ('cidade-end-qa-' + ('1' * 32))
    [void][IO.Directory]::CreateDirectory($incomplete)
    $personal = Join-Path $root 'mundos/pessoal/mundo.dvxl'
    [void][IO.Directory]::CreateDirectory((Split-Path -Parent $personal))
    [IO.File]::WriteAllText($personal,'inalterado')
    $partial = Join-Path $incomplete 'LEIA-TESTE.txt'
    [IO.File]::WriteAllText($partial,'incompleto')
    $jar = Join-Path $root 'JAR de teste local.jar'
    [IO.File]::WriteAllText($jar,'teste')
    $scenario = Get-OrCreateCidadeRoot $root $jar {
        param($source,$destination)
        if ($source -cne $jar -or (Test-Path -LiteralPath $destination)) { throw 'Destino ou JAR incorreto.' }
        $world = Join-Path $destination 'mundos/qa-cidade-do-end'
        [void][IO.Directory]::CreateDirectory($world)
        [IO.File]::WriteAllText((Join-Path $world 'mundo.dvxl'),'save simulado')
        [IO.File]::WriteAllText((Join-Path $destination 'LEIA-TESTE.txt'),'pronto')
    }
    $again = Get-OrCreateCidadeRoot $root $jar { throw 'O cenário já existente não devia ser refeito.' }
    if ($again -cne $scenario -or $scenario -ceq $incomplete) { throw 'Reabertura de cenário incorreta.' }
    if ([IO.File]::ReadAllText($personal) -cne 'inalterado' -or [IO.File]::ReadAllText($partial) -cne 'incompleto') {
        throw 'Arquivos fora do cenário foram alterados.'
    }
    $streaming = Get-OrCreateCidadeRoot $root $jar {
        param($source,$destination)
        $world = Join-Path $destination 'mundos/qa-cidade-streaming'
        [void][IO.Directory]::CreateDirectory($world)
        [IO.File]::WriteAllBytes((Join-Path $world 'mundo.dvxl'),[byte[]](68,86,88,76,35,0,0,0))
        [IO.File]::WriteAllText((Join-Path $destination 'LEIA-TESTE.txt'),'streaming pronto')
    } $true
    if ($streaming -ceq $scenario -or -not (Test-ReadyCidadeRoot $streaming $true)) {
        throw 'O cenário de streaming precisa de pasta própria e save v35.'
    }
    $streamingAgain = Get-OrCreateCidadeRoot $root $jar { throw 'Reabertura não deve regerar.' } $true
    if ($streamingAgain -cne $streaming -or (Test-ReadyCidadeRoot $scenario $true)) {
        throw 'O cenário fixo e o de streaming não devem ser confundidos.'
    }
    $ship = Get-OrCreateCidadeRoot $root $jar {
        param($source,$destination)
        $world = Join-Path $destination 'mundos/qa-cidade-streaming'
        [void][IO.Directory]::CreateDirectory($world)
        $header = [byte[]](68,86,88,76,35,0,0,0,20,0,0,0,69,67,80,53)
        [IO.File]::WriteAllBytes((Join-Path $world 'mundo.dvxl'),$header)
        [IO.File]::WriteAllText((Join-Path $destination 'LEIA-TESTE.txt'),'navio pronto')
    } $true $true
    if ($ship -ceq $streaming -or (Test-ReadyCidadeRoot $streaming $true $true)
        -or -not (Test-ReadyCidadeRoot $ship $true $true)) {
        throw 'Navio precisa do seu save com plano ECP5 e pasta exclusiva.'
    }
    if ((Get-OrCreateCidadeRoot $root $jar { throw 'O navio já existente não devia ser refeito.' } $true $true) -cne $ship) {
        throw 'Reabertura de navio incorreta.'
    }
    Write-Host 'OK: gerou em pasta nova, reabriu sem sobrescrita, manteve pasta pessoal e tentativa incompleta.'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}

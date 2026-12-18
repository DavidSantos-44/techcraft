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
    Write-Host 'OK: gerou em pasta nova, reabriu sem sobrescrita, manteve pasta pessoal e tentativa incompleta.'
} finally {
    if (Test-Path -LiteralPath $root) { Remove-Item -LiteralPath $root -Recurse -Force }
}

function Get-OrdinaryCidadeItem([string]$Path, [string]$Kind) {
    if (-not (Test-Path -LiteralPath $Path -PathType $Kind)) { return }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { return }
    return $item
}

function Test-ReadyCidadeRoot([string]$Path) {
    if (-not (Get-OrdinaryCidadeItem $Path 'Container')) { return $false }
    if (-not (Get-OrdinaryCidadeItem (Join-Path $Path 'LEIA-TESTE.txt') 'Leaf')) { return $false }
    $worlds = Join-Path $Path 'mundos'
    if (-not (Get-OrdinaryCidadeItem $worlds 'Container')) { return $false }
    $entries = @(Get-ChildItem -LiteralPath $worlds -Directory -Force)
    if ($entries.Count -ne 1 -or ($entries[0].Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
    $save = Get-OrdinaryCidadeItem (Join-Path $entries[0].FullName 'mundo.dvxl') 'Leaf'
    return ($null -ne $save -and $save.Length -gt 0)
}

function Get-OrCreateCidadeRoot([string]$Package, [string]$JavaJar, [scriptblock]$Generator) {
    $existing = @(Get-ChildItem -LiteralPath $Package -Directory -Filter 'cidade-end-qa-*' |
        Where-Object { $_.Name -cmatch '^cidade-end-qa-[a-f0-9]{32}$' } |
        Sort-Object Name)
    foreach ($entry in $existing) {
        if (Test-ReadyCidadeRoot $entry.FullName) { return $entry.FullName }
    }
    # Sem apagar ou reutilizar uma pasta incompleta. O gerador usa criação
    # exclusiva, e só escreve o LEIA-TESTE depois de reabrir o save.
    $target = Join-Path $Package ('cidade-end-qa-' + [Guid]::NewGuid().ToString('N'))
    & $Generator $JavaJar $target | Out-Host
    if (-not (Test-ReadyCidadeRoot $target)) { throw 'O mundo descartavel nao passou na verificacao do save.' }
    return $target
}

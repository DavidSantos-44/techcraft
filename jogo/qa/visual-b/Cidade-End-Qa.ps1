function Get-OrdinaryCidadeItem([string]$Path, [string]$Kind) {
    if (-not (Test-Path -LiteralPath $Path -PathType $Kind)) { return }
    $item = Get-Item -LiteralPath $Path -Force
    if ($item.Attributes -band [IO.FileAttributes]::ReparsePoint) { return }
    return $item
}

function Test-ReadyCidadeRoot([string]$Path, [bool]$Streaming = $false, [bool]$ShipFirst = $false) {
    if (-not (Get-OrdinaryCidadeItem $Path 'Container')) { return $false }
    if (-not (Get-OrdinaryCidadeItem (Join-Path $Path 'LEIA-TESTE.txt') 'Leaf')) { return $false }
    $worlds = Join-Path $Path 'mundos'
    if (-not (Get-OrdinaryCidadeItem $worlds 'Container')) { return $false }
    $entries = @(Get-ChildItem -LiteralPath $worlds -Directory -Force)
    if ($entries.Count -ne 1 -or ($entries[0].Attributes -band [IO.FileAttributes]::ReparsePoint)) { return $false }
    $save = Get-OrdinaryCidadeItem (Join-Path $entries[0].FullName 'mundo.dvxl') 'Leaf'
    if ($null -eq $save -or $save.Length -le 0) { return $false }
    if (-not $Streaming) { return $true }
    if ($entries[0].Name -cne 'qa-cidade-streaming' -or $save.Length -lt 8) { return $false }
    $stream = [IO.File]::OpenRead($save.FullName)
    try {
        $length = if ($ShipFirst) { 16 } else { 8 }
        $header = New-Object byte[] $length
        if ($stream.Read($header,0,$length) -ne $length) { return $false }
        if ([Text.Encoding]::ASCII.GetString($header,0,4) -cne 'DVXL' -or [BitConverter]::ToUInt32($header,4) -ne 35) {
            return $false
        }
        return (-not $ShipFirst -or [Text.Encoding]::ASCII.GetString($header,12,4) -ceq 'ECP5')
    } finally { $stream.Dispose() }
}

function Get-OrCreateCidadeRoot([string]$Package, [string]$JavaJar, [scriptblock]$Generator, [bool]$Streaming = $false, [bool]$ShipFirst = $false) {
    if ($ShipFirst -and -not $Streaming) { throw 'O navio requer streaming.' }
    $prefix = if ($ShipFirst) { 'cidade-end-navio-' } elseif ($Streaming) { 'cidade-end-streaming-' } else { 'cidade-end-qa-' }
    $validName = '^' + $prefix + '[a-f0-9]{32}$' 
    $existing = @(Get-ChildItem -LiteralPath $Package -Directory -Filter ($prefix + '*') |
        Where-Object { $_.Name -cmatch $validName } |
        Sort-Object Name)
    foreach ($entry in $existing) {
        if (Test-ReadyCidadeRoot $entry.FullName $Streaming $ShipFirst) { return $entry.FullName }
    }
    # Sem apagar ou reutilizar uma pasta incompleta. O gerador usa criação
    # exclusiva, e só escreve o LEIA-TESTE depois de reabrir o save.
    $target = Join-Path $Package ($prefix + [Guid]::NewGuid().ToString('N'))
    & $Generator $JavaJar $target | Out-Host
    if (-not (Test-ReadyCidadeRoot $target $Streaming $ShipFirst)) { throw 'O mundo descartavel nao passou na verificacao do save.' }
    return $target
}

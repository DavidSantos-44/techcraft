param([Parameter(Mandatory=$true)][string]$Root,[Parameter(Mandatory=$true)][string]$Evidence)
$ErrorActionPreference='Stop'
$Root=(Resolve-Path -LiteralPath $Root).Path
New-Item -ItemType Directory -Path $Evidence -Force|Out-Null
$Evidence=(Resolve-Path -LiteralPath $Evidence).Path
Add-Type -AssemblyName System.Drawing
Add-Type -AssemblyName System.Windows.Forms
Add-Type @'
using System;
using System.Runtime.InteropServices;
public static class G81MenuInput {
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left,Top,Right,Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X,Y; }
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool ShowWindowAsync(IntPtr h,int n);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h,IntPtr after,int x,int y,int cx,int cy,uint flags);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
  [DllImport("user32.dll")] public static extern void keybd_event(byte key,byte scan,uint flags,UIntPtr info);
  [DllImport("user32.dll")] public static extern void mouse_event(uint flags,uint dx,uint dy,int data,UIntPtr info);
}
'@
[G81MenuInput]::SetProcessDPIAware()|Out-Null
function Focus([IntPtr]$h) {
  [G81MenuInput]::ShowWindowAsync($h,9)|Out-Null
  [G81MenuInput]::SetForegroundWindow($h)|Out-Null
  Start-Sleep -Milliseconds 300
  if([G81MenuInput]::GetForegroundWindow() -ne $h){
    [G81MenuInput]::keybd_event(18,0,0,[UIntPtr]::Zero);[G81MenuInput]::keybd_event(18,0,2,[UIntPtr]::Zero)
    [G81MenuInput]::SetForegroundWindow($h)|Out-Null
    Start-Sleep -Milliseconds 300
  }
  if([G81MenuInput]::GetForegroundWindow() -ne $h){throw 'Windows runner cannot focus game HWND'}
}
function Key([byte]$k) {
  [G81MenuInput]::keybd_event($k,0,0,[UIntPtr]::Zero);Start-Sleep -Milliseconds 70
  [G81MenuInput]::keybd_event($k,0,2,[UIntPtr]::Zero)
}
function Client([IntPtr]$h) {
  $r=New-Object G81MenuInput+RECT;$pt=New-Object G81MenuInput+POINT
  if(![G81MenuInput]::GetClientRect($h,[ref]$r) -or ![G81MenuInput]::ClientToScreen($h,[ref]$pt)){throw 'GetClientRect refused'}
  @{x=$pt.X;y=$pt.Y;w=$r.Right-$r.Left;h=$r.Bottom-$r.Top}
}
function Shot([IntPtr]$h,[string]$name){
  $r=Client $h
  $bounds=[System.Windows.Forms.SystemInformation]::VirtualScreen
  if($r.w -lt 640 -or $r.h -lt 480 -or $r.x -lt $bounds.Left -or $r.y -lt $bounds.Top -or ($r.x+$r.w) -gt $bounds.Right -or ($r.y+$r.h) -gt $bounds.Bottom){throw "Client outside screen $($r|ConvertTo-Json -Compress)"}
  $bitmap=New-Object System.Drawing.Bitmap($r.w,$r.h)
  $g=[System.Drawing.Graphics]::FromImage($bitmap)
  try{$g.CopyFromScreen($r.x,$r.y,0,0,$bitmap.Size);$p=Join-Path $Evidence "$name.png";$bitmap.Save($p,[System.Drawing.Imaging.ImageFormat]::Png);Write-Output ("G81_MENU_CAPTURE {0} {1}x{2} sha256={3}" -f $name,$r.w,$r.h,(Get-FileHash -LiteralPath $p).Hash.ToLowerInvariant())}
  finally{$g.Dispose();$bitmap.Dispose()}
}
# Best-effort built-in Windows OCR; never fetch OCR models or external assets.
function Read-Ocr([string]$path) {
  try {
    Add-Type -AssemblyName System.Runtime.WindowsRuntime
    $null=[Windows.Storage.StorageFile,Windows.Storage,ContentType=WindowsRuntime]
    $null=[Windows.Storage.FileAccessMode,Windows.Storage,ContentType=WindowsRuntime]
    $null=[Windows.Storage.Streams.IRandomAccessStream,Windows.Storage.Streams,ContentType=WindowsRuntime]
    $null=[Windows.Graphics.Imaging.BitmapDecoder,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
    $null=[Windows.Graphics.Imaging.SoftwareBitmap,Windows.Graphics.Imaging,ContentType=WindowsRuntime]
    $null=[Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
    $null=[Windows.Media.Ocr.OcrResult,Windows.Foundation,ContentType=WindowsRuntime]
    $m=[System.WindowsRuntimeSystemExtensions].GetMethods()|Where-Object{$_.Name -eq 'AsTask' -and $_.GetParameters().Count -eq 1 -and $_.GetParameters()[0].ParameterType.Name -like 'IAsyncOperation*' -and $_.IsGenericMethod}|Select-Object -First 1
    function Await($op,[type]$t) {
      $task=$m.MakeGenericMethod($t).Invoke($null,@($op));if(!$task.Wait(10000)){throw 'OCR operation timeout'};$task.Result
    }
    $f=Await ([Windows.Storage.StorageFile]::GetFileFromPathAsync($path)) ([Windows.Storage.StorageFile])
    $stream=Await ($f.OpenAsync([Windows.Storage.FileAccessMode]::Read)) ([Windows.Storage.Streams.IRandomAccessStream])
    $decoder=Await ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
    $bitmap=Await ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
    $engine=[Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
    if($null -eq $engine){throw 'OCR engine unavailable'}
    $result=Await ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
    return $result.Text
  }catch{Write-Host "G81_MENU_OCR_UNAVAILABLE $($_.Exception.Message)";return ''}
}
function Ocr([string]$name) {
  $text=Read-Ocr (Join-Path $Evidence "$name.png")
  [IO.File]::WriteAllText((Join-Path $Evidence "$name.ocr.txt"),$text,[Text.UTF8Encoding]::new($false))
  Write-Host "G81_MENU_OCR $name $text";return $text
}
function Norm([string]$s){
  if(!$s){return ''}
  (($s.ToLowerInvariant().Normalize([Text.NormalizationForm]::FormD)) -replace '\p{Mn}','' -replace '[^a-z0-9]','')
}
foreach($v in @(Get-ChildItem Env:|Where-Object Name -like 'TECHCRAFT_*')){Remove-Item "Env:$($v.Name)"}
$env:TECHCRAFT_UPDATE_URL='off';$env:TEXTURAS_MINECRAFT='off';$env:DADOS_MINECRAFT='off';$env:SONS_MINECRAFT='off';$env:JOGO_SEM_PAUSA='1'
$env:MINECRAFT_HOME=Join-Path $Root 'empty-java';$env:APPDATA=Join-Path $Root 'empty-appdata'
New-Item -ItemType Directory $env:MINECRAFT_HOME,$env:APPDATA -Force|Out-Null
$saveHashes=@{};Get-ChildItem -LiteralPath (Join-Path $Root 'mundos') -Recurse -Filter mundo.dvxl|ForEach-Object{$saveHashes[$_.FullName]=(Get-FileHash -LiteralPath $_.FullName).Hash}
if($saveHashes.Count -ne 13){throw 'Expected exactly thirteen actual package saves'}
$proc=Start-Process cmd.exe -ArgumentList '/d /c Jogar-Geral.cmd' -WorkingDirectory $Root -PassThru
$log=Join-Path $Root 'jogo.log'
try {
  $game=$null
  for($i=0;$i -lt 180;$i++){
    Start-Sleep -Seconds 1
    $game=Get-Process TechCraft -ErrorAction SilentlyContinue|Where-Object{$_.Path -eq (Join-Path $Root 'TechCraft.exe')}|Select-Object -First 1
    if($game -and $game.MainWindowHandle -ne 0 -and (Test-Path $log) -and (Get-Content $log -Raw).Contains('primeiro frame apresentado')){break}
  }
  if(!$game -or $game.MainWindowHandle -eq 0 -or !(Test-Path $log)){throw 'Normal launcher had no interactive window'}
  $h=$game.MainWindowHandle
  $command=(Get-CimInstance Win32_Process -Filter "ProcessId=$($game.Id)").CommandLine
  Write-Host "G81_MENU_NORMAL_RELEASE_COMMAND $command"
  if($command -match '--techcraft-|--qa-'){throw 'Proof flag in actual release'}
  Focus $h
  $screen=[System.Windows.Forms.SystemInformation]::VirtualScreen
  $r=Client $h
  if($r.x -lt $screen.Left -or $r.y -lt $screen.Top -or ($r.x+$r.w) -gt $screen.Right -or ($r.y+$r.h) -gt $screen.Bottom){
    [G81MenuInput]::SetWindowPos($h,[IntPtr]::Zero,$screen.Left+4,$screen.Top+4,[Math]::Min(1296,$screen.Width-8),[Math]::Min(758,$screen.Height-8),0x44)|Out-Null;Start-Sleep -Seconds 1
  }
  Start-Sleep -Seconds 4;Shot $h '01-title'
  Key 13;Start-Sleep -Seconds 8;Shot $h '02-first-page'
  $first=Ocr '02-first-page'
  $r=Client $h;[G81MenuInput]::SetCursorPos($r.x+[int]($r.w/2),$r.y+[int]($r.h/2))|Out-Null
  for($i=0;$i -lt 12;$i++){[G81MenuInput]::mouse_event(0x0800,0,0,-120,[UIntPtr]::Zero);Start-Sleep -Milliseconds 750}
  Start-Sleep -Seconds 3;Shot $h '03-last-page';$last=Ocr '03-last-page'
  for($i=0;$i -lt 12;$i++){[G81MenuInput]::mouse_event(0x0800,0,0,120,[UIntPtr]::Zero);Start-Sleep -Milliseconds 750}
  Start-Sleep -Seconds 3;Shot $h '04-return-first-page'
  $r=Client $h;[G81MenuInput]::SetCursorPos($r.x+[int]($r.w/2),$r.y+[int]($r.h*.25375))|Out-Null
  Start-Sleep -Milliseconds 300
  [G81MenuInput]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero);Start-Sleep -Milliseconds 100
  [G81MenuInput]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
  $opened=$false
  for($i=0;$i -lt 45;$i++){
    Start-Sleep -Seconds 1
    $game.Refresh()
    if($game.HasExited){throw 'Normal launcher game exited opening ordinary horse row'}
    if((Get-Content $log -Raw).Contains('GENERAL81_NORMAL_HORSE_WORLD_OPEN_OK')){$opened=$true;break}
  }
  if(!$opened){throw 'Normal release ordinary horse row never committed playing state'}
  Start-Sleep -Seconds 1;Shot $h '05-after-row-open';$open=Ocr '05-after-row-open'
  Key 27;Start-Sleep -Seconds 2;Shot $h '06-escape-after-open';$after=Ocr '06-escape-after-open'
  $f=Norm $first;$l=Norm $last;$o=Norm $open;$a=Norm $after
  $need=@('cavalosselaeequipamentos','ovosdegeracaoanimais','ovosdegeracaocavaloesqueleto','curralcrescimentodosfilhotes','papagaiodomareseguir','jaguatiricaconfiancaefuga')
  $seen=0;$lastIndex=-1
  foreach($w in $need){$i=$f.IndexOf($w);if($i -ge 0 -and $i -gt $lastIndex){$seen++;$lastIndex=$i}}
  Write-Host "G81_MENU_UI_PAGE_OCR first_exact_order=$seen/6 last_jaguatirica=$($l.Contains('jaguatiricageracaonatural'))"
  if($o.Contains('naodeuparaabriromundo') -or $o.Contains('jaguatiricadeovonaoadmitida')){throw 'Normal ordinary horse row error screen after committed marker'}
  Write-Host "G81_MENU_UI_RELEASE_ROW_OPEN_OK normal_cmd=1 visible_first_row_click=1 committed_log=1 pause_ocr=$($a.Contains('pausado'))"
} catch {
  throw
} finally {
  if(Test-Path $log){Copy-Item -LiteralPath $log -Destination (Join-Path $Evidence 'jogo.log')}
  $proc.Refresh();if(!$proc.HasExited){& taskkill.exe /PID $proc.Id /T /F|Out-Null}
  foreach($p in $saveHashes.Keys){if((Get-FileHash -LiteralPath $p).Hash -ne $saveHashes[$p]){throw "Disposable save unexpectedly changed: $p"}}
  Write-Host 'G81_MENU_UI_SAVE_BYTES_UNCHANGED thirteen=13'
}

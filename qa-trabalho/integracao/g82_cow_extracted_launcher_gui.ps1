$ErrorActionPreference = 'Stop'
$env:JOGO_SEM_PAUSA = '1'
$gui = $env:TC_COW_GUI_ROOT
if (!(Test-Path "$gui\techcraft-cow-qa.exe")) { throw 'GUI proof copy missing' }
$log = Join-Path $gui 'jogo.log'
$save = Join-Path $gui 'mundos\qa-vaca-normal\mundo.dvxl'
$before = (Get-FileHash $save -Algorithm SHA256).Hash
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public class CowGui {
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] public struct RECT {public int Left,Top,Right,Bottom;}
    [StructLayout(LayoutKind.Sequential)] public struct POINT {public int X,Y;}
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h,out uint p);
    [DllImport("user32.dll",CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h,StringBuilder b,int n);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h,out RECT r);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h,ref POINT p);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f,uint x,uint y,uint d,UIntPtr extra);
    [DllImport("user32.dll")] public static extern void keybd_event(byte vk,byte scan,uint f,UIntPtr extra);
    public static IntPtr Find(uint pid) {
        IntPtr best=IntPtr.Zero; int area=0;
        EnumWindows((h,l)=>{uint owner;GetWindowThreadProcessId(h,out owner);
            if(owner!=pid||!IsWindowVisible(h)) return true;
            RECT r; if(!GetClientRect(h,out r))return true;
            StringBuilder title=new StringBuilder(256);GetWindowText(h,title,256);
            int a=(r.Right-r.Left)*(r.Bottom-r.Top);
            if(a>area&&r.Right-r.Left>=400&&r.Bottom-r.Top>=300&&title.ToString().IndexOf("TechCraft",StringComparison.OrdinalIgnoreCase)>=0){area=a;best=h;}
            return true;
        },IntPtr.Zero);return best;
    }
}
'@
function Wait-Log([string]$Pattern,[int]$Count=1,[int]$Seconds=180) {
    $end=(Get-Date).AddSeconds($Seconds)
    do {
        if ($p.HasExited) { if(Test-Path $log){Get-Content $log -Tail 60}; throw "executable exited waiting for $Pattern" }
        if ((Test-Path $log) -and ([regex]::Matches((Get-Content $log -Raw),[regex]::Escape($Pattern)).Count -ge $Count)) {return}
        Start-Sleep -Milliseconds 300
    } while ((Get-Date) -lt $end)
    if(Test-Path $log){Get-Content $log -Tail 80}
    throw "timed out waiting for $Pattern"
}
function Key([byte]$vk) {
    [CowGui]::keybd_event($vk,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
    [CowGui]::keybd_event($vk,0,2,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 350
}
function Capture([string]$name) {
    $r=New-Object CowGui+RECT
    if (![CowGui]::GetClientRect($h,[ref]$r)) {throw 'client rect'}
    $pt=New-Object CowGui+POINT
    if (![CowGui]::ClientToScreen($h,[ref]$pt)) {throw 'client origin'}
    $bitmap=New-Object System.Drawing.Bitmap($r.Right,$r.Bottom)
    $g=[System.Drawing.Graphics]::FromImage($bitmap)
    try { $g.CopyFromScreen($pt.X,$pt.Y,0,0,$bitmap.Size); $bitmap.Save((Join-Path $env:RUNNER_TEMP $name),[System.Drawing.Imaging.ImageFormat]::Png) }
    finally {$g.Dispose();$bitmap.Dispose()}
}
$outer=Split-Path -Parent $gui
$wrapper=Start-Process cmd.exe -ArgumentList '/d /c Jogar-Vaca-QA.cmd' -WorkingDirectory $outer -PassThru
$p=$null
for($i=0;$i -lt 120;$i++){
    $row=Get-CimInstance Win32_Process -Filter "Name='techcraft-cow-qa.exe'"|Where-Object {$_.ExecutablePath -eq "$gui\techcraft-cow-qa.exe" -and $_.ParentProcessId -eq $wrapper.Id}|Select-Object -First 1
    if($row){$p=Get-Process -Id $row.ProcessId;break}
    Start-Sleep -Milliseconds 500
}
if(!$p){if(!$wrapper.HasExited){& taskkill.exe /PID $wrapper.Id /T /F|Out-Null};throw 'Exact Cow executable not started by actual outer wrapper'}
if(([regex]::Matches($row.CommandLine,'--techcraft-qa-normal-cow-room')).Count -ne 1 -or (($row.CommandLine -replace '--techcraft-qa-normal-cow-room','') -match '--techcraft-|--qa-')){throw 'Unexpected private Cow launcher args'}
'G82_COW_EXTRACTED_SELECTOR_OK actual_outer_cmd=1 actual_private_arg=1 exact_exe_path=1'

try {
    Wait-Log 'gpu: primeiro frame apresentado' 1 240
    $h=[IntPtr]::Zero
    for($i=0;$i -lt 30 -and $h -eq [IntPtr]::Zero;$i++){ $h=[CowGui]::Find([uint32]$p.Id);Start-Sleep -Milliseconds 300 }
    if($h -eq [IntPtr]::Zero){throw 'real TechCraft graphical window not found'}
    [CowGui]::SetForegroundWindow($h)|Out-Null
    Start-Sleep -Milliseconds 500
    if([CowGui]::GetForegroundWindow() -ne $h){throw 'GUI foreground not acquired; no fake click'}
    Key 0x0D
    Start-Sleep -Seconds 1
    Key 0x0D
    Wait-Log 'NORMAL_COW_PLAYABLE_OPEN_PENDING' 1 180
    Capture 'cow-gui-before.png'
    # Actual keyboard routes, then actual inventory-click coordinates.
    Key 0x51
    Key 0x48
    Key 0x47
    Key 0x45
    $r=New-Object CowGui+RECT;[CowGui]::GetClientRect($h,[ref]$r)|Out-Null
    $pt=New-Object CowGui+POINT;[CowGui]::ClientToScreen($h,[ref]$pt)|Out-Null
    $aspect=[double]$r.Right/[double]$r.Bottom
    $slotW=0.105/$aspect;$gapX=0.008/$aspect
    $xNdc=-(9*$slotW+8*$gapX)/2+$slotW/2
    $yNdc=-0.3075
    [CowGui]::SetCursorPos([int]($pt.X+($xNdc+1)*$r.Right/2),[int]($pt.Y+(1-$yNdc)*$r.Bottom/2))|Out-Null
    Start-Sleep -Milliseconds 250
    [CowGui]::keybd_event(0x10,0,0,[UIntPtr]::Zero)
    [CowGui]::mouse_event(0x0002,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
    [CowGui]::mouse_event(0x0004,0,0,0,[UIntPtr]::Zero)
    [CowGui]::keybd_event(0x10,0,2,[UIntPtr]::Zero)
    Key 0x51
    Key 0x45
    Key 0x74
    Wait-Log 'NORMAL_COW_PLAYABLE_OPEN_PENDING' 2 180
    Key 0x78
    Wait-Log 'NORMAL_COW_PLAYABLE_OPEN_PENDING' 3 180
    Copy-Item $save (Join-Path $env:RUNNER_TEMP 'cow-gui-pending.dvxl')
    # Actual mouse right press/release, fixed floor target in prepared room.
    if([CowGui]::GetForegroundWindow() -ne $h){[CowGui]::SetForegroundWindow($h)|Out-Null;Start-Sleep -Milliseconds 500}
    if([CowGui]::GetForegroundWindow() -ne $h){throw 'lost real window focus'}
    [CowGui]::mouse_event(0x0008,0,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
    [CowGui]::mouse_event(0x0010,0,0,0,[UIntPtr]::Zero)
    Wait-Log 'NORMAL_COW_PLAYABLE_COW_CLICK_OK' 1 60
    Capture 'cow-gui-after.png'
    Key 0x74
    Wait-Log 'NORMAL_COW_PLAYABLE_OPEN_SPENT' 1 180
    Key 0x78
    Wait-Log 'NORMAL_COW_PLAYABLE_OPEN_SPENT' 2 180
    if((Get-FileHash $save -Algorithm SHA256).Hash -eq $before){throw 'GUI checkpoint unchanged'}
    Copy-Item $save (Join-Path $env:RUNNER_TEMP 'cow-gui-spent.dvxl')
    'NORMAL_COW_PLAYABLE_GUI_OK first_frame=1 actual_menu_keyboard=1 actual_Q_H_G_E_shift_click=1 actual_F5_F9_pending=1 actual_mouse_right=1 actual_F5_F9_spent=1'
} finally {
    # Both are exact CI-owned processes. Avoid taskkill's child-already-exited
    # race and stale native LASTEXITCODE; suppress only a verified exit.
    function Stop-Verified($proc){
        $proc.Refresh()
        if(!$proc.HasExited){
            try{Stop-Process -Id $proc.Id -Force -ErrorAction Stop}
            catch{$proc.Refresh();if(!$proc.HasExited){throw}}
        }
        $proc.Refresh()
        if(!$proc.HasExited -and !$proc.WaitForExit(10000)){throw "CI GUI process did not exit: $($proc.Id)"}
        $proc.Refresh();if(!$proc.HasExited){throw "CI GUI process still alive: $($proc.Id)"}
    }
    Stop-Verified $p
    Stop-Verified $wrapper
    'G82_COW_GUI_CLEANUP_OK actual_game_and_wrapper_exited=1'
    if (Test-Path $log) {Copy-Item $log (Join-Path $env:RUNNER_TEMP 'cow-gui.log') -Force}
    if(Test-Path $log){Get-Content $log -Tail 40}
}

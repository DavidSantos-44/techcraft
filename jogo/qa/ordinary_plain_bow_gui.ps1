$ErrorActionPreference = 'Stop'
$env:JOGO_SEM_PAUSA = '1'
$gui = $env:OBP_GUI_ROOT
if (!(Test-Path "$gui\techcraft-plain-bow-qa.exe")) { throw 'GUI proof copy missing' }
$log = Join-Path $gui 'jogo.log'
$save = Join-Path $gui 'mundos\qa-arco-comum\mundo.dvxl'
$before = (Get-FileHash $save -Algorithm SHA256).Hash
Add-Type -AssemblyName System.Windows.Forms
Add-Type -AssemblyName System.Drawing
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public class ObpGui {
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
    // Native INPUT union includes MOUSEINPUT so the ABI has its full Win32 size.
    [StructLayout(LayoutKind.Sequential)] public struct MI {
        public int dx,dy; public uint data,flags,time; public UIntPtr extra;
    }
    [StructLayout(LayoutKind.Sequential)] public struct KI {
        public ushort vk,scan; public uint flags,time; public UIntPtr extra;
    }
    [StructLayout(LayoutKind.Sequential)] public struct HI {
        public uint message; public ushort low,high;
    }
    [StructLayout(LayoutKind.Explicit)] public struct InputUnion {
        [FieldOffset(0)] public MI mi;
        [FieldOffset(0)] public KI ki;
        [FieldOffset(0)] public HI hi;
    }
    [StructLayout(LayoutKind.Sequential)] public struct INPUT {
        public uint kind; public InputUnion data;
    }
    [DllImport("user32.dll",ExactSpelling=true)] public static extern uint MapVirtualKeyW(uint code,uint mapType);
    [DllImport("user32.dll")] public static extern short GetAsyncKeyState(int vk);
    [DllImport("user32.dll",SetLastError=true)] private static extern uint SendInput(uint n,ref INPUT input,int size);
    public static uint SendPhysicalDown(bool released) {
        int size=Marshal.SizeOf(typeof(INPUT));
        if(size!=(IntPtr.Size==8?40:28)) throw new InvalidOperationException("native INPUT ABI size");
        INPUT input=new INPUT();
        input.kind=1;
        input.data.ki.vk=0; input.data.ki.scan=0x50;
        input.data.ki.flags=released?0xBu:0x9u; // scan code, E0, optional KEYUP
        return SendInput(1,ref input,size);
    }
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
    [ObpGui]::keybd_event($vk,0,0,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 120
    [ObpGui]::keybd_event($vk,0,2,[UIntPtr]::Zero)
    Start-Sleep -Milliseconds 350
}
# Only ArrowDown needs the extended physical scan in this harness. The
# actual Windows mapping, foreground and key state are checked per event.
function PhysicalDown {
    if([ObpGui]::GetForegroundWindow() -ne $h){throw 'lost foreground before physical Down'}
    if(([ObpGui]::GetAsyncKeyState(0x28) -band 0x8000) -ne 0){throw 'physical Down already held'}
    $raw=[ObpGui]::MapVirtualKeyW(0x28,4)
    $reverse=[ObpGui]::MapVirtualKeyW(0xe050,3)
    if(($raw -ne 0x0050 -and $raw -ne 0xe050) -or $reverse -ne 0x28){throw "native physical Down mapping refused: $raw/$reverse"}
    if([ObpGui]::SendPhysicalDown($false) -ne 1){throw 'physical Down press not queued'}
    try {
        Start-Sleep -Milliseconds 120
        if([ObpGui]::GetForegroundWindow() -ne $h){throw 'lost foreground during physical Down'}
        if(([ObpGui]::GetAsyncKeyState(0x28) -band 0x8000) -eq 0){throw 'OS physical Down press absent'}
    } finally {
        if([ObpGui]::SendPhysicalDown($true) -ne 1){throw 'physical Down release not queued'}
    }
    Start-Sleep -Milliseconds 350
    if([ObpGui]::GetForegroundWindow() -ne $h){throw 'lost foreground after physical Down'}
    if(([ObpGui]::GetAsyncKeyState(0x28) -band 0x8000) -ne 0){throw 'OS physical Down release absent'}
    ('OBP_OS_PHYSICAL_DOWN_OK vk=28 native_forward={0:X4} native_reverse={1:X2} actual_scan=50 extended=1 wVk=0 flags=9/11 foreground=1 queued_down_up=2' -f $raw,$reverse)
}
function Capture([string]$name) {
    $r=New-Object ObpGui+RECT
    if (![ObpGui]::GetClientRect($h,[ref]$r)) {throw 'client rect'}
    $pt=New-Object ObpGui+POINT
    if (![ObpGui]::ClientToScreen($h,[ref]$pt)) {throw 'client origin'}
    $bitmap=New-Object System.Drawing.Bitmap($r.Right,$r.Bottom)
    $g=[System.Drawing.Graphics]::FromImage($bitmap)
    try { $g.CopyFromScreen($pt.X,$pt.Y,0,0,$bitmap.Size); $bitmap.Save((Join-Path $env:RUNNER_TEMP $name),[System.Drawing.Imaging.ImageFormat]::Png) }
    finally {$g.Dispose();$bitmap.Dispose()}
}
$p=Start-Process -FilePath "$gui\techcraft-plain-bow-qa.exe" -ArgumentList '--techcraft-qa-ordinary-plain-bow-room' -WorkingDirectory $gui -PassThru
try {
    Wait-Log 'gpu: primeiro frame apresentado' 1 240
    Wait-Log 'ORDINARY_PLAIN_BOW_TITLE_PRESENT_OK' 1 120
    $h=[IntPtr]::Zero
    for($i=0;$i -lt 30 -and $h -eq [IntPtr]::Zero;$i++){ $h=[ObpGui]::Find([uint32]$p.Id);Start-Sleep -Milliseconds 300 }
    if($h -eq [IntPtr]::Zero){throw 'real TechCraft graphical window not found'}
    [ObpGui]::SetForegroundWindow($h)|Out-Null
    Start-Sleep -Milliseconds 500
    if([ObpGui]::GetForegroundWindow() -ne $h){throw 'GUI foreground not acquired'}
    Key 0x0D
    Start-Sleep -Seconds 1
    Key 0x0D
    Wait-Log 'ORDINARY_PLAIN_BOW_MENU_OPEN_OK owned=0 world=1' 1 180
    Wait-Log 'ORDINARY_PLAIN_BOW_PLAY_PRESENT_OK' 1 180
    Capture 'obp-gui-before.png'
    if([ObpGui]::GetForegroundWindow() -ne $h){throw 'lost foreground before right hold'}
    [ObpGui]::mouse_event(0x0008,0,0,0,[UIntPtr]::Zero)
    try { Wait-Log 'ORDINARY_PLAIN_BOW_CHARGED_OK' 1 240 }
    finally { [ObpGui]::mouse_event(0x0010,0,0,0,[UIntPtr]::Zero) }
    Wait-Log 'ORDINARY_PLAIN_BOW_RELEASE_OK' 1 180
    Wait-Log 'ORDINARY_PLAIN_BOW_EMBED_OK' 1 180
    Capture 'obp-gui-ground.png'
    Key 0x1B
    Wait-Log 'ORDINARY_PLAIN_BOW_PAUSE_PRESENT_OK' 1 180
    PhysicalDown
    PhysicalDown
    Key 0x0D
    Wait-Log 'ORDINARY_PLAIN_BOW_SAVE_TITLE_OK' 1 240
    Wait-Log 'ORDINARY_PLAIN_BOW_TITLE_PRESENT_OK' 2 180
    if((Get-FileHash $save -Algorithm SHA256).Hash -eq $before){throw 'GUI checkpoint unchanged'}
    Key 0x0D
    Start-Sleep -Seconds 1
    Key 0x0D
    Wait-Log 'ORDINARY_PLAIN_BOW_MENU_OPEN_OK owned=1 world=1' 1 240
    Wait-Log 'ORDINARY_PLAIN_BOW_PLAY_PRESENT_OK' 2 180
    Capture 'obp-gui-cold.png'
    Key 0x1B
    Wait-Log 'ORDINARY_PLAIN_BOW_PAUSE_PRESENT_OK' 2 180
    PhysicalDown
    PhysicalDown
    Key 0x0D
    Wait-Log 'ORDINARY_PLAIN_BOW_SAVE_TITLE_OK' 2 240
    Wait-Log 'ORDINARY_PLAIN_BOW_TITLE_PRESENT_OK' 3 180
    [ObpGui]::keybd_event(0x12,0,0,[UIntPtr]::Zero)
    Key 0x73
    [ObpGui]::keybd_event(0x12,0,2,[UIntPtr]::Zero)
    if(!$p.WaitForExit(90000)){throw 'GUI process did not close normally'}
    if($p.ExitCode -ne 0){throw "GUI exit $($p.ExitCode)"}
    'ORDINARY_PLAIN_BOW_WINDOWS_GUI_OK first_frame=1 actual_menu=1 actual_right_hold_charge_release=1 actual_wall=1 actual_pause_save_title=2 cold_visible_row=1 clean_exit=1'
} finally {
    if (!$p.HasExited) {Stop-Process -Id $p.Id -Force -ErrorAction SilentlyContinue; $p.WaitForExit(30000)|Out-Null}
    if (Test-Path $log) {Copy-Item $log (Join-Path $env:RUNNER_TEMP 'obp-gui.log') -Force;Get-Content $log -Tail 50}
}

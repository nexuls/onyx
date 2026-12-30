# Closes the menu of the system that a program shows, if it shows one, and says "closed" or
# "none". Started by menus.rs.
param([int]$Id)
$ErrorActionPreference = "Stop"

Add-Type -Namespace Hunt -Name Menu -MemberDefinition @"
[StructLayout(LayoutKind.Sequential)] public struct Info {
    public int Size; public int Flags;
    public IntPtr Active, Focus, Capture, MenuOwner, MoveSize, Caret;
    public int Left, Top, Right, Bottom;
}
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr w, IntPtr id);
[DllImport("user32.dll")] public static extern bool GetGUIThreadInfo(uint thread, ref Info info);
[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr w, uint m, IntPtr a, IntPtr b);
"@

$window = (Get-Process -Id $Id).MainWindowHandle
$info = New-Object Hunt.Menu+Info
$info.Size = [Runtime.InteropServices.Marshal]::SizeOf($info)
$thread = [Hunt.Menu]::GetWindowThreadProcessId($window, [IntPtr]::Zero)
$known = [Hunt.Menu]::GetGUIThreadInfo($thread, [ref]$info)
# In a menu, or in one that stands alone.
if ($known -and ($info.Flags -band 0x14)) {
    # WM_CANCELMODE
    [void][Hunt.Menu]::PostMessage($info.MenuOwner, 0x1F, [IntPtr]::Zero, [IntPtr]::Zero)
    "closed"
} else {
    "none"
}

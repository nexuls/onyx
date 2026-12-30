# Uses the real mouse on the window of one program, and says what became of the window:
# "normal", "maximized", "minimized" or "closed", and where it is. Points are in the
# pixels of the app, from the corner of its content. A minimized window comes back first, and
# without a point that is all. Started by mouse.rs.
param([int]$Id, [int]$X = -1, [int]$Y = -1, [int]$ToX = -1, [int]$ToY = -1)
$ErrorActionPreference = "Stop"

Add-Type -Namespace Hunt -Name User -MemberDefinition @"
[StructLayout(LayoutKind.Sequential)] public struct Place { public int X, Y; }
[StructLayout(LayoutKind.Sequential)] public struct Box { public int Left, Top, Right, Bottom; }
[DllImport("user32.dll")] public static extern bool SetProcessDpiAwarenessContext(IntPtr c);
[DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr w);
[DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr w, ref Place p);
[DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr w, out Box b);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, uint d, UIntPtr e);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr w, int how);
[DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr w, IntPtr after, int x, int y, int cx, int cy, uint f);
[DllImport("user32.dll")] public static extern bool IsIconic(IntPtr w);
[DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr w);
[DllImport("user32.dll")] public static extern bool IsWindow(IntPtr w);
"@

# Each monitor in its own pixels, or the points would be scaled twice.
[void][Hunt.User]::SetProcessDpiAwarenessContext([IntPtr]-4)
$window = (Get-Process -Id $Id).MainWindowHandle
if ($window -eq [IntPtr]::Zero) { throw "the program has no window" }
if ([Hunt.User]::IsIconic($window)) {
    [void][Hunt.User]::ShowWindow($window, 9)
    Start-Sleep -Milliseconds 500
}
# Above all others, without a change of its place or size.
[void][Hunt.User]::SetWindowPos($window, [IntPtr]-1, 0, 0, 0, 0, 0x13)
$scale = [Hunt.User]::GetDpiForWindow($window) / 96

function MoveMouse([double]$x, [double]$y) {
    [void][Hunt.User]::SetCursorPos([int]$x, [int]$y)
    Start-Sleep -Milliseconds 60
}
function ToScreen([int]$x, [int]$y) {
    $place = New-Object Hunt.User+Place
    $place.X = [int]($x * $scale)
    $place.Y = [int]($y * $scale)
    [void][Hunt.User]::ClientToScreen($window, [ref]$place)
    return $place
}

if ($X -ge 0) {
    $from = ToScreen $X $Y
    # In steps, since the app has to notice where the mouse is before the press.
    MoveMouse ($from.X - 6) $from.Y
    MoveMouse ($from.X - 2) $from.Y
    MoveMouse $from.X $from.Y
    [Hunt.User]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 80
    if ($ToX -ge 0) {
        $to = ToScreen $ToX $ToY
        foreach ($step in 1..20) {
            MoveMouse ($from.X + ($to.X - $from.X) * $step / 20) ($from.Y + ($to.Y - $from.Y) * $step / 20)
        }
    }
    [Hunt.User]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero)
    Start-Sleep -Milliseconds 1200
}

$state = "normal"
if (-not [Hunt.User]::IsWindow($window)) { "closed 0 0"; exit }
if ([Hunt.User]::IsZoomed($window)) { $state = "maximized" }
if ([Hunt.User]::IsIconic($window)) { $state = "minimized" }
$box = New-Object Hunt.User+Box
[void][Hunt.User]::GetWindowRect($window, [ref]$box)
"$state $($box.Left) $($box.Top)"

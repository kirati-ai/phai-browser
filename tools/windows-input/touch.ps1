param([string]$Mode = "swipe", [string]$Out = "")
Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices; using System.Diagnostics;
public static class T {
  [StructLayout(LayoutKind.Sequential)] public struct PI { public uint type, id, frame, flags; public IntPtr dev, hwnd; public int x,y,hx,hy,rx,ry,hrx,hry; public uint time, hist; public int data; public uint keys; public ulong perf; public int change; }
  [StructLayout(LayoutKind.Sequential)] public struct PTI { public PI p; public uint tflags, mask; public int l,t,r,b, l2,t2,r2,b2; public uint orient, pressure; }
  [DllImport("user32.dll")] public static extern bool InitializeTouchInjection(uint n, uint mode);
  [DllImport("user32.dll", SetLastError=true)] public static extern bool InjectTouchInput(uint n, PTI[] c);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, int[] r);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  public static PTI At(uint id, int x, int y, uint flags) { var c = new PTI(); c.p.type = 2; c.p.id = id; c.p.flags = flags; c.p.x = x; c.p.y = y; c.mask = 0; return c; }
  public static void Send(params PTI[] c) { if (!InjectTouchInput((uint)c.Length, c)) Console.WriteLine("inject failed " + Marshal.GetLastWin32Error()); }
}
"@
[T]::SetProcessDPIAware() | Out-Null
$p = Get-Process phai-browser | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path -like "*servo*target*" } | Select-Object -First 1
if (-not $p) { "no test window"; exit 1 }
$r = New-Object int[] 4; [T]::GetWindowRect($p.MainWindowHandle, $r) | Out-Null
[T]::SetForegroundWindow($p.MainWindowHandle) | Out-Null
Start-Sleep -Milliseconds 400
if ([T]::GetForegroundWindow() -ne $p.MainWindowHandle) { "the test window is not in front: nothing touched"; exit 1 }
"window $($r -join ',')"
[T]::InitializeTouchInjection(2, 1) | Out-Null
$DOWN = 0x2 -bor 0x4 -bor 0x10000; $UPD = 0x2 -bor 0x4 -bor 0x20000; $UP = 0x40000
$cx = [int](($r[0] + $r[2]) / 2); $cy = [int](($r[1] + $r[3]) / 2)
if ($Mode -eq "swipe") {
  $y = $cy + 200
  [T]::Send([T]::At(0, $cx, $y, $DOWN))
  for ($i = 1; $i -le 20; $i++) { Start-Sleep -Milliseconds 16; $y -= 20; [T]::Send([T]::At(0, $cx, $y, $UPD)) }
  [T]::Send([T]::At(0, $cx, $y, $UP))
} elseif ($Mode -eq "pinch") {
  $a = $cx - 50; $b = $cx + 50
  [T]::Send([T]::At(0, $a, $cy, $DOWN), [T]::At(1, $b, $cy, $DOWN))
  for ($i = 1; $i -le 15; $i++) { Start-Sleep -Milliseconds 16; $a -= 6; $b += 6; [T]::Send([T]::At(0, $a, $cy, $UPD), [T]::At(1, $b, $cy, $UPD)) }
  [T]::Send([T]::At(0, $a, $cy, $UP), [T]::At(1, $b, $cy, $UP))
} elseif ($Mode -eq "hold") {
  [T]::Send([T]::At(0, $cx, $r[1] + 98, $DOWN))
  for ($i = 1; $i -le 50; $i++) { Start-Sleep -Milliseconds 16; [T]::Send([T]::At(0, $cx, $r[1] + 98, $UPD)) }
  [T]::Send([T]::At(0, $cx, $r[1] + 98, $UP))
}
Start-Sleep -Milliseconds 1500
if ($Out) {
  Add-Type -AssemblyName System.Drawing
  $w = $r[2] - $r[0]; $h = $r[3] - $r[1]
  $bmp = New-Object System.Drawing.Bitmap $w, $h
  $g = [System.Drawing.Graphics]::FromImage($bmp); $g.CopyFromScreen($r[0], $r[1], 0, 0, $bmp.Size); $bmp.Save($Out); $g.Dispose(); $bmp.Dispose()
}
"done $Mode"

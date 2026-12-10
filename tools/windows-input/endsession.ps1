Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices;
public static class E { [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); }
"@
$p = Get-Process phai-browser | Where-Object { $_.MainWindowHandle -ne 0 -and $_.Path -like "*servo*target*" } | Select-Object -First 1
if (-not $p) { "no test window"; exit 1 }
$q = [E]::SendMessageW($p.MainWindowHandle, 0x11, [IntPtr]::Zero, [IntPtr]1)
"query answered $q"
$t = Get-Date
[E]::SendMessageW($p.MainWindowHandle, 0x16, [IntPtr]1, [IntPtr]1) | Out-Null
"end session answered after $([int]((Get-Date) - $t).TotalMilliseconds) ms"
Start-Sleep 3
"still running: $([bool](Get-Process -Id $p.Id -ErrorAction SilentlyContinue))"

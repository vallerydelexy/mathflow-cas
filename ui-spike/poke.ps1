param([string]$name, [int]$x, [int]$y, [string]$out, [int]$wait = 900)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class PK {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT p);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, uint d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
}
"@
Add-Type -AssemblyName System.Drawing
$p = Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { "no window for $name"; exit 1 }
$h = $p.MainWindowHandle
$fg = [PK]::GetForegroundWindow()
$fgThread = [PK]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
[void][PK]::AttachThreadInput([PK]::GetCurrentThreadId(), $fgThread, $true)
[void][PK]::ShowWindow($h, 9)
[void][PK]::BringWindowToTop($h)
[void][PK]::SetForegroundWindow($h)
[void][PK]::AttachThreadInput([PK]::GetCurrentThreadId(), $fgThread, $false)
Start-Sleep -Milliseconds 400
$r = New-Object PK+RECT
[void][PK]::GetWindowRect($h, [ref]$r)
$old = New-Object PK+POINT
[void][PK]::GetCursorPos([ref]$old)
[void][PK]::SetCursorPos(($r.Left + $x), ($r.Top + $y))
Start-Sleep -Milliseconds 150
[PK]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 80
[PK]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
Start-Sleep -Milliseconds 150
[void][PK]::SetCursorPos($old.X, $old.Y)
Start-Sleep -Milliseconds $wait
$w = $r.Right - $r.Left
$ht = $r.Bottom - $r.Top
$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.Left, $r.Top, 0, 0, (New-Object System.Drawing.Size $w, $ht))
$g.Dispose()
$dir = "D:\Documents\Projects\intanm\calc\ui-spike\shots"
$bmp.Save((Join-Path $dir $out), [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"clicked $name at $x,$y -> $out"

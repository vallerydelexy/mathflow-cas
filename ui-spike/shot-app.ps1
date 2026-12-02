param([string]$name, [string]$out = "shot.png", [int]$wait = 2500)
Add-Type @"
using System;
using System.Runtime.InteropServices;
public class SA {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool BringWindowToTop(IntPtr h);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr p);
  [DllImport("user32.dll")] public static extern bool AttachThreadInput(uint a, uint b, bool attach);
  [DllImport("kernel32.dll")] public static extern uint GetCurrentThreadId();
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int Left, Top, Right, Bottom; }
}
"@
Add-Type -AssemblyName System.Drawing
$p = Get-Process -Name $name -ErrorAction SilentlyContinue | Where-Object { $_.MainWindowHandle -ne 0 } | Select-Object -First 1
if (-not $p) { "no window for $name"; exit 1 }
$h = $p.MainWindowHandle
$fg = [SA]::GetForegroundWindow()
$fgThread = [SA]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
[void][SA]::AttachThreadInput([SA]::GetCurrentThreadId(), $fgThread, $true)
[void][SA]::ShowWindow($h, 9)
[void][SA]::BringWindowToTop($h)
[void][SA]::SetForegroundWindow($h)
[void][SA]::AttachThreadInput([SA]::GetCurrentThreadId(), $fgThread, $false)
Start-Sleep -Milliseconds $wait
$r = New-Object SA+RECT
[void][SA]::GetWindowRect($h, [ref]$r)
$w = $r.Right - $r.Left
$ht = $r.Bottom - $r.Top
$bmp = New-Object System.Drawing.Bitmap $w, $ht
$g = [System.Drawing.Graphics]::FromImage($bmp)
$g.CopyFromScreen($r.Left, $r.Top, 0, 0, (New-Object System.Drawing.Size $w, $ht))
$g.Dispose()
$dir = "D:\Documents\Projects\intanm\calc\ui-spike\shots"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$bmp.Save((Join-Path $dir $out), [System.Drawing.Imaging.ImageFormat]::Png)
$bmp.Dispose()
"$name window ${w}x${ht} -> $out"

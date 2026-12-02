param(
  [Parameter(Mandatory = $true)][string]$exe,
  [int]$x = 60,
  [int]$y = 62,
  [int]$clicks = 300,
  [int]$idleSeconds = 5,
  [Parameter(Mandatory = $true)][string]$tag
)
# One demo: startup, idle CPU/memory, then the cost of N Randomize clicks.
# Fails loudly: a zero reading means the measurement broke, not that the app is free.
$ErrorActionPreference = 'Stop'

Add-Type @"
using System;
using System.Runtime.InteropServices;
public class BN {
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

function Snap([int]$procId) { Get-Process -Id $procId }
function CpuMs([int]$procId) { (Snap $procId).TotalProcessorTime.TotalMilliseconds }

$sw = [System.Diagnostics.Stopwatch]::StartNew()
$p = Start-Process -FilePath $exe -PassThru
while ($sw.Elapsed.TotalSeconds -lt 20) {
  Start-Sleep -Milliseconds 20
  if ($p.HasExited) { throw "app exited during startup" }
  $p.Refresh()
  if ($p.MainWindowHandle -ne 0) { break }
}
$startupMs = [int][math]::Round($sw.Elapsed.TotalMilliseconds)
$procId = [int]$p.Id
Start-Sleep -Milliseconds 1500

$s = Snap $procId
$wsAfterStart = [math]::Round($s.WorkingSet64 / 1MB, 1)
$privAfterStart = [math]::Round($s.PrivateMemorySize64 / 1MB, 1)

$c0 = CpuMs $procId
$m0 = (Snap $procId).WorkingSet64
Start-Sleep -Seconds $idleSeconds
$c1 = CpuMs $procId
$idleCpuMs = [math]::Round($c1 - $c0, 1)
$idlePct = [math]::Round(100.0 * $idleCpuMs / ($idleSeconds * 1000.0), 2)
$idleDriftMb = [math]::Round(((Snap $procId).WorkingSet64 - $m0) / 1MB, 2)

$p.Refresh()
$h = $p.MainWindowHandle
if ($h -eq 0) { throw "no window handle before the storm" }
$fg = [BN]::GetForegroundWindow()
$fgThread = [BN]::GetWindowThreadProcessId($fg, [IntPtr]::Zero)
[void][BN]::AttachThreadInput([BN]::GetCurrentThreadId(), $fgThread, $true)
[void][BN]::ShowWindow($h, 9)
[void][BN]::BringWindowToTop($h)
[void][BN]::SetForegroundWindow($h)
[void][BN]::AttachThreadInput([BN]::GetCurrentThreadId(), $fgThread, $false)
Start-Sleep -Milliseconds 500

$r = New-Object BN+RECT
[void][BN]::GetWindowRect($h, [ref]$r)
if (($r.Right - $r.Left) -le 0 -or ($r.Bottom - $r.Top) -le 0) { throw "window rect is empty: $($r.Left),$($r.Top) $($r.Right - $r.Left)x$($r.Bottom - $r.Top)" }
Write-Host ("window {0}x{1} at {2},{3} hwnd={4}" -f ($r.Right - $r.Left), ($r.Bottom - $r.Top), $r.Left, $r.Top, $h)
$old = New-Object BN+POINT
[void][BN]::GetCursorPos([ref]$old)
[void][BN]::SetCursorPos(($r.Left + $x), ($r.Top + $y))
Start-Sleep -Milliseconds 200

$c0 = CpuMs $procId
$sw.Restart()
for ($i = 0; $i -lt $clicks; $i++) {
  [BN]::mouse_event(0x0002, 0, 0, 0, [IntPtr]::Zero)
  [BN]::mouse_event(0x0004, 0, 0, 0, [IntPtr]::Zero)
  Start-Sleep -Milliseconds 15
}
Start-Sleep -Milliseconds 400
$c1 = CpuMs $procId
$stormWallMs = [int][math]::Round($sw.Elapsed.TotalMilliseconds)
$stormCpuMs = [math]::Round($c1 - $c0, 1)
[void][BN]::SetCursorPos($old.X, $old.Y)

$s = Snap $procId
$peakWs = [math]::Round($s.PeakWorkingSet64 / 1MB, 1)
$privAfterStorm = [math]::Round($s.PrivateMemorySize64 / 1MB, 1)
Stop-Process -Id $procId -Force
Start-Sleep -Milliseconds 500

if ($wsAfterStart -le 0 -or $c1 -le $c0) { throw "measurement failed: ws=$wsAfterStart cpu=$($c1 - $c0)" }

$result = [pscustomobject]@{
  demo                   = $tag
  exe_mb                 = [math]::Round((Get-Item $exe).Length / 1MB, 1)
  startup_ms             = $startupMs
  idle_cpu_pct_of_core   = $idlePct
  idle_ws_drift_mb       = $idleDriftMb
  ws_after_start_mb      = $wsAfterStart
  private_after_start_mb = $privAfterStart
  peak_ws_mb             = $peakWs
  private_after_storm_mb = $privAfterStorm
  clicks                 = $clicks
  storm_wall_ms          = $stormWallMs
  storm_cpu_ms           = $stormCpuMs
  cpu_ms_per_click       = [math]::Round($stormCpuMs / $clicks, 2)
  cpu_pct_of_core_storm  = [math]::Round(100.0 * $stormCpuMs / $stormWallMs, 1)
}
$dir = Join-Path $PSScriptRoot "bench-results"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$result | ConvertTo-Json | Set-Content (Join-Path $dir "$tag.json")
$result | Format-List

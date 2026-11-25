# JellyRS dev driver — dot-source this file to get the functions below.
#
# Drives a *debug* build of the app without ever taking keyboard/mouse focus
# from whoever is using the machine (a hard project rule): the window is
# created inactive, commands go through dev_automation's command file, and
# resizing uses SetWindowPos with SWP_NOACTIVATE. See docs/14 §14.7.
#
#   . .\tools\dev\jellyrs-dev.ps1
#   Start-Jelly -WindowPos '-2400,100'      # e.g. a monitor left of the primary
#   Send-Jelly '{"type":"open_card","title":"Alien"}'
#   Invoke-JellyResizeStress -Seconds 5
#   Stop-Jelly

$ErrorActionPreference = 'Stop'
$script:RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$script:Exe      = Join-Path $script:RepoRoot 'target\debug\jellyrs.exe'
$script:CacheDir = Join-Path $env:LOCALAPPDATA 'JellyRS\JellyRS\cache'
$script:Cmds     = Join-Path $script:CacheDir 'automation\commands.jsonl'
$script:Log      = Join-Path $script:CacheDir 'logs\jellyrs.log'

if (-not ('JellyWin' -as [type])) {
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Diagnostics; using System.Collections.Generic;
public static class JellyWin {
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsHungAppWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
  public delegate bool EnumProc(IntPtr h, IntPtr l);
  [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc cb, IntPtr l);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder sb, int n);

  public static IntPtr FindMain(uint pid) {
    IntPtr found = IntPtr.Zero;
    EnumWindows((h, l) => {
      uint p; GetWindowThreadProcessId(h, out p);
      if (p == pid && IsWindowVisible(h)) {
        var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256);
        if (sb.ToString() == "JellyRS") { found = h; return false; }
      }
      return true;
    }, IntPtr.Zero);
    return found;
  }

  // Resizes the window back and forth between two sizes without activating
  // it. Returns how long each SetWindowPos call blocked, in ms: the call is a
  // synchronous cross-thread send, so that is how long the app's UI thread
  // took to get round to the resize — a responsiveness probe from outside.
  public static double[] ResizeStress(IntPtr h, double seconds, int w0, int h0, int w1, int h1, int stepsPerSweep, int sleepMs) {
    var lat = new List<double>(); var total = Stopwatch.StartNew(); var c = new Stopwatch();
    int i = 0;
    while (total.Elapsed.TotalSeconds < seconds) {
      int phase = i % (2 * stepsPerSweep);
      double t = phase < stepsPerSweep ? (double)phase / stepsPerSweep : (double)(2 * stepsPerSweep - phase) / stepsPerSweep;
      c.Restart();
      SetWindowPos(h, IntPtr.Zero, 0, 0, (int)(w0 + (w1 - w0) * t), (int)(h0 + (h1 - h0) * t), 0x0002 | 0x0004 | 0x0010); // NOMOVE|NOZORDER|NOACTIVATE
      c.Stop();
      lat.Add(c.Elapsed.TotalMilliseconds);
      i++;
      if (sleepMs > 0) System.Threading.Thread.Sleep(sleepMs);
    }
    return lat.ToArray();
  }
}
"@
}

function Get-JellyHwnd {
  $p = Get-Process jellyrs -ErrorAction SilentlyContinue | Select-Object -First 1
  if (-not $p) { throw 'jellyrs is not running' }
  [JellyWin]::FindMain([uint32]$p.Id)
}

# Launches a dev-tools build inactive (-Profile debug|perf). -WindowPos 'x,y' picks where (defaults to
# $env:JELLYRS_DEV_WINDOW_POS if set); -Env adds environment variables for the
# app (e.g. @{ JELLYRS_MPV_LOG = 'C:\tmp\mpv.log' }); -ExtraPath prepends
# directories to PATH (yt-dlp / deno, for trailer resolution).
function Start-Jelly {
  param([string]$WindowPos = $env:JELLYRS_DEV_WINDOW_POS, [hashtable]$Env = @{}, [string[]]$ExtraPath = @(), [string]$StdErrFile = (Join-Path $env:TEMP 'jellyrs-stderr.log'),
        # 'debug' (cargo build) or 'perf' (cargo build --profile perf: optimized, dev tools kept).
        [ValidateSet('debug', 'perf')][string]$Profile = 'debug')
  $script:Exe = Join-Path $script:RepoRoot "target\$Profile\jellyrs.exe"
  if (-not (Test-Path $script:Exe)) { throw "no $Profile build at $($script:Exe) - build it first" }
  if (Get-Process jellyrs -ErrorAction SilentlyContinue) { throw 'jellyrs is already running' }
  # A fresh process re-reads the command file from the start: empty it.
  New-Item -ItemType Directory -Force (Split-Path $script:Cmds) | Out-Null
  Set-Content -Path $script:Cmds -Value '' -NoNewline -Encoding ascii

  $before = [JellyWin]::GetForegroundWindow()
  $saved = @{}
  # No splash screen unless the caller asks for it: it would cover the first
  # seconds of every screenshot and measurement.
  $vars = @{ JELLYRS_DEV_NO_ACTIVATE = '1' }
  if (-not $Env.ContainsKey('JELLYRS_SPLASH')) { $vars['JELLYRS_SPLASH'] = 'off' }
  $vars += $Env
  if ($WindowPos) { $vars['JELLYRS_DEV_WINDOW_POS'] = $WindowPos }
  if ($ExtraPath.Count) { $vars['PATH'] = (($ExtraPath + $env:PATH) -join ';') }
  foreach ($k in $vars.Keys) { $saved[$k] = [Environment]::GetEnvironmentVariable($k); Set-Item "env:$k" $vars[$k] }
  try {
    # Via cmd so stdout/stderr go to a file: left attached to a pipe nobody
    # reads, the app's log output would eventually block it.
    Start-Process cmd.exe -ArgumentList '/c', "`"`"$($script:Exe)`" > `"$StdErrFile`" 2>&1`"" -WindowStyle Hidden
  } finally {
    foreach ($k in $saved.Keys) { if ($null -eq $saved[$k]) { Remove-Item "env:$k" -ErrorAction SilentlyContinue } else { Set-Item "env:$k" $saved[$k] } }
  }

  $hwnd = [IntPtr]::Zero; $p = $null
  for ($i = 0; $i -lt 300 -and $hwnd -eq [IntPtr]::Zero; $i++) {
    Start-Sleep -Milliseconds 50
    $p = Get-Process jellyrs -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($p) { $hwnd = [JellyWin]::FindMain([uint32]$p.Id) }
  }
  if ($hwnd -eq [IntPtr]::Zero) { throw "jellyrs window never appeared (see $StdErrFile)" }
  Start-Sleep -Milliseconds 300
  $after = [JellyWin]::GetForegroundWindow()
  "launched pid=$($p.Id) took_focus=$($after -eq $hwnd) focus_unchanged=$($before -eq $after)"
}

# Appends one JSON command line for dev_automation (see its module doc).
# Opened shared: the app re-reads this file every frame, and a writer that
# insists on exclusive access (Add-Content) collides with it.
function Send-Jelly {
  param([Parameter(Mandatory)][string]$Json)
  $bytes = (New-Object System.Text.UTF8Encoding($false)).GetBytes($Json + "`n")
  for ($try = 0; $try -lt 100; $try++) {
    try {
      $fs = [System.IO.File]::Open($script:Cmds, [System.IO.FileMode]::Append, [System.IO.FileAccess]::Write, [System.IO.FileShare]::ReadWrite)
      try { $fs.Write($bytes, 0, $bytes.Length) } finally { $fs.Dispose() }
      return
    } catch [System.IO.IOException] { Start-Sleep -Milliseconds 10 }
  }
  throw "couldn't append to $($script:Cmds)"
}

function Set-JellySize { param([int]$Width, [int]$Height) [void][JellyWin]::SetWindowPos((Get-JellyHwnd), [IntPtr]::Zero, 0, 0, $Width, $Height, 0x16) }

# Continuously resizes the window for -Seconds and reports how quickly the
# app answered each step.
function Invoke-JellyResizeStress {
  param([double]$Seconds = 6, [int]$W0 = 900, [int]$H0 = 600, [int]$W1 = 1900, [int]$H1 = 1100, [int]$StepsPerSweep = 120, [int]$SleepMs = 6)
  $h = Get-JellyHwnd
  $lat = [JellyWin]::ResizeStress($h, $Seconds, $W0, $H0, $W1, $H1, $StepsPerSweep, $SleepMs) | Sort-Object
  $n = $lat.Count
  [pscustomobject]@{
    Calls = $n
    MeanMs = [math]::Round(($lat | Measure-Object -Average).Average, 1)
    P50Ms = [math]::Round($lat[[int]($n * 0.5)], 1)
    P95Ms = [math]::Round($lat[[int]($n * 0.95)], 1)
    MaxMs = [math]::Round($lat[$n - 1], 1)
    Hung = [JellyWin]::IsHungAppWindow($h)
    TookFocus = ($h -eq [JellyWin]::GetForegroundWindow())
  }
}

# Polls until -Path exists and has stopped growing (the app writes reports and
# screenshots from its own UI thread, a moment after the command is sent).
function Wait-JellyFile {
  param([Parameter(Mandatory)][string]$Path, [int]$TimeoutSeconds = 20)
  $deadline = (Get-Date).AddSeconds($TimeoutSeconds); $last = -1
  while ((Get-Date) -lt $deadline) {
    if (Test-Path $Path) { $len = (Get-Item $Path).Length; if ($len -gt 0 -and $len -eq $last) { return $true }; $last = $len }
    Start-Sleep -Milliseconds 200
  }
  $false
}

function Stop-Jelly {
  $p = Get-Process jellyrs -ErrorAction SilentlyContinue
  if ($p) { $p | Stop-Process -Force; Start-Sleep -Milliseconds 500 }
}

function Get-JellyLogPath { $script:Log }

# Other programs that are using the graphics card right now: name and share
# of its 3D engine, largest first, for those at -AtLeast percent or more.
# A game or a video running beside a measurement takes frames from the app,
# and the numbers then say nothing about the app (docs/13 L-0016). Empty when
# the card is quiet, or when Windows has no GPU counters to read.
function Get-JellyGpuRivals {
  param([double]$AtLeast = 10)
  $samples = (Get-Counter '\GPU Engine(*engtype_3D)\Utilization Percentage' -ErrorAction SilentlyContinue).CounterSamples
  $byPid = @{}
  foreach ($s in $samples) {
    if ($s.InstanceName -match 'pid_(\d+)_') { $id = [int]$Matches[1]; $byPid[$id] = [double]$byPid[$id] + $s.CookedValue }
  }
  $byPid.GetEnumerator() | Where-Object { $_.Value -ge $AtLeast } | Sort-Object Value -Descending | ForEach-Object {
    $p = Get-Process -Id $_.Key -ErrorAction SilentlyContinue
    # Not the app itself, and not the desktop compositor: that one is busy
    # exactly when the app is drawing, putting its frames on screen.
    if (-not $p -or $p.ProcessName -notin 'jellyrs', 'dwm') {
      [pscustomobject]@{ Name = $(if ($p) { $p.ProcessName } else { "pid $($_.Key)" }); Percent = [math]::Round($_.Value, 1) }
    }
  }
}

# Warns when another program is using the graphics card. Call it before and
# after a measurement.
function Test-JellyGpuQuiet {
  $rivals = @(Get-JellyGpuRivals)
  if ($rivals.Count -gt 0) {
    $who = ($rivals | ForEach-Object { "$($_.Name) $($_.Percent)%" }) -join ', '
    Write-Warning "the graphics card is busy with another program ($who) - late frames in this run are not the app's; measure again when it is closed"
  }
  $rivals.Count -eq 0
}

# Prints a frame-profiler report (perf.json) as one row per segment plus the
# worst frames. -Resize takes the results of Invoke-JellyResizeStress keyed by
# segment label, to show them alongside.
function Show-JellyPerfReport {
  param([Parameter(Mandatory)][string]$Path, [hashtable]$Resize = @{}, [int]$Worst = 10)
  $r = Get-Content $Path -Raw | ConvertFrom-Json
  "display ~{0:N0} Hz (known={1}), late = an active frame over {2:N1} ms" -f $r.refresh_hz_estimate, $r.refresh_known, $r.late_threshold_ms
  $r.segments | ForEach-Object {
    $slow = $_.slices | Where-Object { $_.name -notin 'screenshot', 'perf_dump' } | Sort-Object max_ms -Descending | Select-Object -First 1
    [pscustomobject]@{
      Phase      = $_.label
      Secs       = [math]::Round($_.seconds, 1)
      ActiveFps  = [math]::Round($_.active_fps, 1)
      Late       = $_.late_frames
      OnTimePct  = [math]::Round($_.on_time_percent, 1)
      GapP95     = [math]::Round($_.active_gap_ms.p95, 1)
      GapMax     = [math]::Round($_.active_gap_ms.max, 1)
      TexMB      = [math]::Round($_.texture_mb, 1)
      WorstSlice = if ($slow) { '{0} {1:N1} ms' -f $slow.name, $slow.max_ms } else { '-' }
      ResizeAnswerMs = if ($Resize.ContainsKey($_.label)) { 'mean {0} p95 {1} max {2}' -f $Resize[$_.label].MeanMs, $Resize[$_.label].P95Ms, $Resize[$_.label].MaxMs } else { '' }
    }
  } | Format-Table -AutoSize | Out-String -Width 250
  "worst frames:"
  $r.worst_frames | Select-Object -First $Worst | ForEach-Object {
    '  {0,-20} gap {1,6:N1} ms  ui {2,5:N1} ms  tex {3,5} KB  {4}' -f $_.segment, $_.gap_ms, $_.ui_ms, $_.texture_kb, (($_.slices | Sort-Object ms -Descending | ForEach-Object { '{0}={1:N1}' -f $_.name, $_.ms }) -join ' ')
  }
}

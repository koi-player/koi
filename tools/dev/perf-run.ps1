# Runs the standard performance scenario against a dev-tools build and
# prints a per-phase summary from the app's own frame-profiler report.
#
#   cargo build --profile perf
#   .\tools\dev\perf-run.ps1 -Profile perf -Title 'Alien: Covenant' -WindowPos '-2400,100'
#
# Never takes focus (see jellyrs-dev.ps1). Needs a saved login (the app
# restores its session) and a title that exists in the library. Writes
# perf.json (the full report — read its "guide" block first), and prints one
# row per phase. What to look for: active_fps close to the display's refresh
# rate and late = 0 in every phase; a late frame's cause is in worst_frames[].
param(
  [Parameter(Mandatory)][string]$Title,
  # Other titles to open one after another before the main one — each detail
  # card fetches its own backdrop/poster/logo, so this exercises image loading.
  [string[]]$BrowseTitles = @(),
  [string]$WindowPos = $env:JELLYRS_DEV_WINDOW_POS,
  # 'perf' = optimized with the dev tools kept (cargo build --profile perf): the
  # numbers that matter. 'debug' is quicker to build but slower at everything.
  [ValidateSet('debug', 'perf')][string]$Profile = 'debug',
  [string]$OutDir = (Join-Path (Join-Path $PSScriptRoot '..\..\target\perf-runs') (Get-Date -Format 'yyyyMMdd-HHmmss')),
  [string[]]$ExtraPath = @(),
  # Extra environment variables for the app, e.g. @{ JELLYRS_MPV_LOG = 'C:	mp\mpv.log' }.
  [hashtable]$AppEnv = @{},
  [int]$StartupSeconds = 8,
  # Also capture a screenshot per phase. Each one stalls the app for ~0.5s (a
  # debug-build PNG encode on the UI thread); the report attributes those
  # frames to a "screenshot" slice, but they do count as late frames.
  [switch]$Screenshots
)
. (Join-Path $PSScriptRoot 'jellyrs-dev.ps1')

New-Item -ItemType Directory -Force $OutDir | Out-Null
$OutDir = (Resolve-Path $OutDir).Path
$report = Join-Path $OutDir 'perf.json'
$json = { param($p) $p.Replace('\', '/') }
$open = '{"type":"open_card","title":"' + $Title.Replace('"', '\"') + '"}'
function Phase([string]$Label) {
  Send-Jelly ('{"type":"perf_mark","label":"' + $Label + '"}')
  if ($Screenshots) { Start-Sleep -Milliseconds 400; Send-Jelly ('{"type":"screenshot","path":"' + (& $json (Join-Path $OutDir "$Label.png")) + '"}') }
}

[void](Test-JellyGpuQuiet)                       # before the app starts: anything here is not ours
Start-Jelly -WindowPos $WindowPos -ExtraPath $ExtraPath -Env $AppEnv -Profile $Profile -StdErrFile (Join-Path $OutDir 'stderr.log')
$resize = @{}
try {
  Start-Sleep -Seconds $StartupSeconds           # session restore + home load
  Set-JellySize 1600 1000
  Start-Sleep -Seconds 1

  Phase 'idle-grid';            Start-Sleep -Seconds 3
  Phase 'resize-grid';          $resize['resize-grid'] = Invoke-JellyResizeStress -Seconds 5
  Set-JellySize 1600 1000;      Start-Sleep -Seconds 1
  if ($BrowseTitles.Count) {    # image loading: each card pulls its own large art
    Phase 'browse-cards'
    foreach ($t in $BrowseTitles) { Send-Jelly ('{"type":"open_card","title":"' + $t.Replace('"', '\"') + '"}'); Start-Sleep -Seconds 3 }
  }
  Phase 'open-card';            Send-Jelly $open; Start-Sleep -Seconds 6
  Phase 'zoom-to-fullscreen';   Send-Jelly '{"type":"press_play"}'; Start-Sleep -Seconds 4
  Phase 'steady-playback';      Start-Sleep -Seconds 10
  Phase 'resize-playback';      $resize['resize-playback'] = Invoke-JellyResizeStress -Seconds 8
  Set-JellySize 1600 1000
  Phase 'steady-after-resize';  Start-Sleep -Seconds 3
  Phase 'resize-paused';        Send-Jelly '{"type":"toggle_pause"}'; Start-Sleep -Milliseconds 500
                                $resize['resize-paused'] = Invoke-JellyResizeStress -Seconds 4
  Set-JellySize 1600 1000;      Send-Jelly '{"type":"toggle_pause"}'; Start-Sleep -Seconds 1
  Phase 'close-and-reopen'
  for ($i = 0; $i -lt 3; $i++) {
    Send-Jelly '{"type":"close_player"}'; Start-Sleep -Seconds 2
    Send-Jelly $open;                     Start-Sleep -Seconds 3
    Send-Jelly '{"type":"press_play"}';   Start-Sleep -Seconds 3
  }
  Send-Jelly '{"type":"close_player"}'
  Phase 'settle';               Start-Sleep -Seconds 2

  Send-Jelly ('{"type":"perf_dump","path":"' + (& $json $report) + '"}')
  if (-not (Wait-JellyFile $report)) { throw "the app never wrote $report - see $(Get-JellyLogPath)" }
  $p = Get-Process jellyrs -ErrorAction SilentlyContinue
  if (-not $p -or -not $p.Responding) { Write-Warning 'the app is not responding at the end of the run' }
} finally {
  Stop-Jelly
}

"build: $Profile"
Show-JellyPerfReport -Path $report -Resize $resize

# What the app's own log says about this run (from its last start onwards).
$log = Get-JellyLogPath
$from = (Select-String -Path $log -Pattern 'automation: ready' | Select-Object -Last 1).LineNumber
$run = Get-Content $log | Select-Object -Skip ($from - 1)
$count = { param($pattern) @($run | Select-String -SimpleMatch $pattern).Count }
"UI-thread rule violations: $(& $count 'UI-thread rule broken')   (must be 0 - ADR-0006)"
"errors: $(& $count 'Z ERROR ')   GL errors: $(& $count 'GL error')   mpv calls over 50 ms: $(& $count 'slow to take')"
$manual = (& $count 'trailer: card opened') - (& $count 'automation: opened card')
if ($manual -gt 0) { Write-Warning "$manual card(s) were opened by hand during the run - someone clicked in the window; the numbers above are not a clean run" }
[void](Test-JellyGpuQuiet)
"report: $report"
"log:    $(Get-JellyLogPath)"

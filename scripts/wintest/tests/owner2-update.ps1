# Test the releases list and the latest-release fallback against local stand-ins
# (PECOFENCE_UPDATE_URL for the list, PECOFENCE_UPDATE_SITE_URL for latest;
# assets/serve-update.ps1 answers both on port 8721 and, with -Hang, takes connections on 8722
# without ever answering; nothing listens on 8798 and 8799):
#   A  The list refuses, latest answers: the card opens the YuuDesk tag page
#   B  The list hangs: Settings has its answer from latest after 8 s
#   C  Both fail: automatic checks stay quiet, manual checks offer GitHub Releases
#   D  The list answers: latest is not asked
#   E  Localized notes are unavailable: the card still shows
#   F  installer edition, Update on the card, the download fails (the feed serves no setup): the
#      About page opens, says so and offers the download page
#   G  installer edition, Update on the card, a slow download (port 8723 answers the setup 25 s
#      late): a notification says that it downloads, the tray item says so and takes no click
# English UI (the card is read by OCR). Debug build (test delays, the settings page over CDP).
function NoticeWin() { $n = [G]::FindWindowW('PecoFence.Notice', [NullString]::Value); if ($n -ne [IntPtr]::Zero -and [G]::IsWindowVisible($n)) { return $n }; return [IntPtr]::Zero }
function Lines($re) { return @(PfLogAll | Where-Object { $_ -match $re -and $_ -notmatch 'omitted' } | Sort-Object -Unique) }
function Since($re) { return @(Lines $re | Where-Object { $_.Length -gt 27 -and $_.Substring(0, 27) -ge $script:Since }) }
function WaitLine($re, $sec = 20) { for ($i = 0; $i -lt $sec * 4; $i++) { $l = @(Since $re); if ($l.Count) { return $l[-1] }; Start-Sleep -Milliseconds 250 }; return $null }
function CardText($name) { $n = NoticeWin; if ($n -eq [IntPtr]::Zero) { return '' }; $r = Rect $n; return (OcrText $r.L $r.T ($r.R - $r.L) ($r.B - $r.T) $name) }
function LatestHits() { return @(Get-Content "$PfRun\feed.log" -ErrorAction SilentlyContinue | Where-Object { $_ -match 'YuuDesk/releases/latest HTTP' }).Count }
# Start again with a clean notice record and a separate port for each API.
# $Delays = first check, between checks, retry after a failure, check after a resume (ms).
function Again([int]$Api, [int]$Latest, [string]$Delays = '4000,600000,600000,600000', [string]$Lang = 'en') {
  PfQuit
  if ($script:Notices) { Remove-Item $script:Notices -ErrorAction SilentlyContinue }
  $env:PECOFENCE_UPDATE_URL = "http://127.0.0.1:$Api/repos/nguyenminhhieu19nht/YuuDesk/releases"
  $env:PECOFENCE_UPDATE_SITE_URL = "http://127.0.0.1:$Latest/repos/nguyenminhhieu19nht/YuuDesk/releases/latest"
  $env:PECOFENCE_TEST_UPDATE_MS = $Delays
  $env:PECOFENCE_WEBVIEW_ARGS = '--remote-debugging-port=9352'
  $script:Since = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ss.ffffff') + 'Z'
  PfStart -Lang $Lang
  Pf settings set featureTips false | Out-Null
  [G]::MoveTo(700, 450)
}
# Settings on its About page; the update card's status line and whether the extra button shows.
function OpenAbout() { $ok = PfSettings; if ($ok) { PageClick 'nav a[data-page=about]'; Start-Sleep -Milliseconds 500 }; return $ok }
function Status() { return "$(Js "document.getElementById('updateStatus').textContent")" }
function SiteButton() { return [bool](Js "(() => { const b = document.getElementById('updateSite'); return !!b && !b.hidden && b.getBoundingClientRect().width > 0; })()") }

Case 'setup'
CloseWindows
# The feed offers the build's version plus one patch (the CLI says the version without the app).
$v = [version](((& "$PfBin\pecofence-cli.exe" describe 2>$null | Out-String) | ConvertFrom-Json).cli -replace '[-+].*$','')
$script:Next = "$($v.Major).$($v.Minor).$($v.Build + 1)"
$script:NextRe = [regex]::Escape($script:Next)
Log "build $v, the feed offers $script:Next"
$feed = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'C:\pf\kit\assets\serve-update.ps1', '-Port', '8721', '-Tag', "v$script:Next" -WindowStyle Hidden -PassThru
$hang = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'C:\pf\kit\assets\serve-update.ps1', '-Port', '8722', '-Tag', "v$script:Next", '-Hang' -WindowStyle Hidden -PassThru
$slow = Start-Process powershell.exe -ArgumentList '-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', 'C:\pf\kit\assets\serve-update.ps1', '-Port', '8723', '-Tag', "v$script:Next", '-SetupDelay', '25' -WindowStyle Hidden -PassThru
Start-Sleep -Seconds 2
Check 'the stand-ins run' ($feed -and -not $feed.HasExited -and $hang -and -not $hang.HasExited -and $slow -and -not $slow.HasExited) ''

Case 'A: release list refuses, latest answers (automatic check)'
$before = LatestHits
Again 8799 8721
$st = PfJson status
$script:Notices = Join-Path (Split-Path $st.configPath) 'notices.json'
$ask = WaitLine 'update: release list unavailable; asking for latest' 25
$ans = WaitLine 'update available' 15
$card = WaitLine 'update card shown' 15
Start-Sleep -Milliseconds 800
$t = CardText 'card-latest'
Shot 'a1-card-from-latest'
Check 'latest returned a newer version' ($ask -and $ans -match "version=$script:NextRe" -and (LatestHits) -gt $before) "$ask | $ans | latest hits $(LatestHits)"
Check 'the card shows the notes from the available port' ($card -and $t -match $script:NextRe -and $t -match 'Typing Chinese in the Peek search') "ocr: $t"
$n = NoticeWin
if ($n -ne [IntPtr]::Zero) { $r = Rect $n; [G]::Click($r.R - 70, $r.B - 34); Start-Sleep -Seconds 2 }
$page = "$(Since 'update: release page opened')"
Check 'Download opens the YuuDesk tag page' ($page -match "https://github\.com/nguyenminhhieu19nht/YuuDesk/releases/tag/v$script:NextRe") "$page"
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue

Case 'B: release list never answers, latest does (the button in Settings)'
Again 8722 8721 '600000,600000,600000,600000'
$open = OpenAbout
$t0 = Get-Date
PageClick '#updateAction'
$found = ''
for ($i = 0; $i -lt 80; $i++) { $s = Status; if ($s -match $script:NextRe) { $found = $s; break }; Start-Sleep -Milliseconds 250 }
$sec = [Math]::Round(((Get-Date) - $t0).TotalSeconds, 1)
Shot 'b1-found-through-latest'
Check 'latest returns the new version after the 8 s list timeout' ($open -and $found -and $sec -ge 7 -and $sec -le 13) "after $sec s the page says '$(Status)' | $(Since 'asking for latest')"

Case 'C: both fail'
Again 8799 8798
$open = OpenAbout
WaitLine 'update: the automatic check failed; one more try' 40 | Out-Null
Start-Sleep -Seconds 1
# The app's own log names the sources (the shareable copy of the line keeps only the codes).
$fail = "$(Since 'update: the automatic check failed; one more try' | Where-Object { $_ -match 'GitHub releases:' })"
Check 'the automatic check fails quietly: one log line that names both sources, no card, nothing on the page' ($open -and $fail -match 'GitHub releases:' -and $fail -match 'latest:' -and (NoticeWin) -eq [IntPtr]::Zero -and (Status) -eq '') "$fail | page: '$(Status)'"
PageClick '#updateAction'
$s = ''
for ($i = 0; $i -lt 120; $i++) { $s = Status; if ($s -and $s -notmatch 'Checking') { break }; Start-Sleep -Milliseconds 250 }
Check 'the manual check directs the user to YuuDesk releases on GitHub' ($s -match 'GitHub' -and $s -match 'YuuDesk') "page: '$s'"
$retry = "$(Js "document.getElementById('updateAction').textContent")"
Check 'Open download page shows beside Check for updates' ((SiteButton) -and $retry -eq 'Check for updates') "extra button=$(SiteButton) main button='$retry'"
# The same card in Chinese opens the same releases page.
Pf settings set language zh-CN | Out-Null
Start-Sleep -Seconds 2
$r = PageRect '#updateCard'
if ($r) { Crop 'c1-both-fail-zh' ($r.x - 10) ($r.y - 10) ($r.w + 20) ($r.h + 20) | Out-Null }
if (SiteButton) { PageClick '#updateSite'; Start-Sleep -Seconds 2 }
$page = "$(Since 'update: release page opened')"
Check 'the button opens YuuDesk releases' ($page -match 'https://github\.com/nguyenminhhieu19nht/YuuDesk/releases(?!/)') "$page"
Get-Process msedge -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Pf settings set language en | Out-Null

Case 'D: the list answers, latest is not asked'
$before = LatestHits
Again 8721 8721
$card = WaitLine 'update card shown' 25
Start-Sleep -Milliseconds 800
$t = CardText 'card-github'
Check 'the card reads Store notes without requesting latest' ($card -and $t -match 'Typing Chinese in the Peek search' -and (LatestHits) -eq $before -and (Since 'asking for latest').Count -eq 0) "ocr: $t | latest hits $before -> $(LatestHits)"
CloseNotice | Out-Null

Case 'E: missing Vietnamese Store notes'
Again 8721 8721 '4000,600000,600000,600000' 'vi'
$card = WaitLine 'update card shown' 25
Start-Sleep -Milliseconds 800
$from = "$(Since 'update: Store notes not read from GitHub')"
Check 'the card shows the general line without another metadata request' ($card -and $from -and (Since 'update card: its line line_from="general"').Count -ge 1 -and (LatestHits) -eq $before) "$card | $from"
CloseNotice | Out-Null
Pf settings set language en | Out-Null

Case 'F: installer edition, the download fails'
PfQuit
Set-Content "$PfApp\unins000.exe" 'test'
Again 8721 8721
$card = WaitLine 'update card shown' 25
Start-Sleep -Milliseconds 800
$n = NoticeWin
if ($n -ne [IntPtr]::Zero) { $r = Rect $n; [G]::Click($r.R - 70, $r.B - 34) }
$failed = WaitLine 'update failed' 20
# Nobody opened Settings: the failed download does.
$win = WaitWin 'PecoFence.Settings' 20
$open = $win -ne [IntPtr]::Zero -and (PfSettings)
$s = if ($open) { Status } else { '' }
Start-Sleep -Milliseconds 500
Shot 'f1-download-failed'
Check 'setup download failure opens About with a link to YuuDesk releases' ($card -match 'installs=true' -and $failed -and $open -and $s -match 'YuuDesk' -and $s -match 'GitHub' -and (JsWait "document.querySelector('nav a.sel').dataset.page === 'about'" 5)) "settings window=$win page: '$s' card=$([bool]($card -match 'installs=true')) failed=$([bool]$failed)"
Check 'Open download page shows there too' ($open -and (SiteButton)) "extra button=$(if ($open) { SiteButton })"
Remove-Item "$PfApp\unins000.exe" -ErrorAction SilentlyContinue

Case 'G: installer edition, a slow download says that it runs'
PfQuit
# Case F's notice ("Downloading the new version...") can still be on screen. This case's card comes up under it,
# and the click below was made 0.8 s after the card: in 3 of 4 runs the card was back on top by then (0.6 s), in one
# it was not (1.2 s), the click went to Windows' notice, no download began, and the check of the notice passed on
# case F's text. Without that notice the card is on top from the start and the notice read below is this case's.
ClearPfNotices
Set-Content "$PfApp\unins000.exe" 'test'
Again 8723 8723
$card = WaitLine 'update card shown' 25
Start-Sleep -Milliseconds 800
$n = NoticeWin
if ($n -ne [IntPtr]::Zero) { $r = Rect $n; [G]::Click($r.R - 70, $r.B - 34) }
$toast = ToastOcr 'Downloading' 6
Shot 'g1-downloading'
CloseToast
$m = TrayMenu; Start-Sleep -Milliseconds 500
$menu = if ($m -ne [IntPtr]::Zero) { MenuTexts $m } else { '' }
[G]::Press(0x1B); Start-Sleep -Milliseconds 400; [G]::Press(0x1B); [G]::MoveTo(700, 450)
Check 'Update on the card: a notification says that the new version downloads' ($card -match 'installs=true' -and $toast -match 'Downloading the new version') "toast: $toast"
Check 'while it downloads the tray item says so and takes no click' ($menu -match '^Downloading the new version.{1,3} \(off\)') "menu: $menu"
PfQuit
Remove-Item "$PfApp\unins000.exe" -ErrorAction SilentlyContinue
ClearPfNotices

Case 'cleanup'
PfQuit
Stop-Process -Id $slow.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $feed.Id -Force -ErrorAction SilentlyContinue
Stop-Process -Id $hang.Id -Force -ErrorAction SilentlyContinue
Remove-Item Env:\PECOFENCE_UPDATE_URL, Env:\PECOFENCE_UPDATE_SITE_URL, Env:\PECOFENCE_TEST_UPDATE_MS, Env:\PECOFENCE_WEBVIEW_ARGS -ErrorAction SilentlyContinue
Log ("feed: " + ((Get-Content "$PfRun\feed.log" -ErrorAction SilentlyContinue) -join ' | '))

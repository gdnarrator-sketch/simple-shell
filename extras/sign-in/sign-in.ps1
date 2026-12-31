# Turns AuthUX, a free sign-in screen, on and off, and puts Windows' own back by itself when something is wrong.
# Two values in the registry decide which screen Windows shows. Nothing else of Windows is changed, no protection is
# turned off, and this script never sees a password.
param([ValidateSet("on", "off", "try", "start", "in", "state")][string]$do = "state", [int]$wait = 90, [switch]$yes)
$ErrorActionPreference = "Stop"
$here = Join-Path $env:ProgramFiles "SimpleOS Sign-in"
$dll = Join-Path $env:SystemRoot "System32\AuthUX.dll"
$note = "HKLM:\SOFTWARE\SimpleOS\SignIn"
$base = "SOFTWARE\Microsoft\WindowsRuntime\ActivatableClassId\Windows.Internal.UI.Logon.Controller."
$own = @{ LogonUX = "%SystemRoot%\system32\Windows.UI.Logon.dll"; LockScreenHost = "%SystemRoot%\system32\logoncontroller.dll" }
$build = [int](Get-ItemProperty "HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion").CurrentBuildNumber
# which build of AuthUX belongs to which Windows
$kind = switch ($build) { { $_ -in 19041..19045 } { "VB" } 22000 { "CO" } { $_ -in 22621, 22631 } { "NI" } { $_ -in 26100, 26200 } { "GE" } default { "" } }

Add-Type -Namespace SimpleOS -Name Reg -MemberDefinition @'
[StructLayout(LayoutKind.Sequential, Pack = 4)] struct TP { public int n; public long id; public int a; }
[DllImport("advapi32", SetLastError = true)] static extern bool OpenProcessToken(IntPtr p, int a, out IntPtr t);
[DllImport("advapi32", SetLastError = true, CharSet = CharSet.Unicode)] static extern bool LookupPrivilegeValue(string s, string n, out long id);
[DllImport("advapi32", SetLastError = true)] static extern bool AdjustTokenPrivileges(IntPtr t, bool d, ref TP n, int l, IntPtr p, IntPtr r);
[DllImport("kernel32")] static extern IntPtr GetCurrentProcess();
[DllImport("advapi32", CharSet = CharSet.Unicode)] static extern int RegCreateKeyEx(IntPtr k, string s, int r, string c, int o, int a, IntPtr sec, out IntPtr h, out int d);
[DllImport("advapi32", CharSet = CharSet.Unicode)] static extern int RegSetValueEx(IntPtr h, string n, int r, int t, string d, int l);
[DllImport("advapi32")] static extern int RegFlushKey(IntPtr h);
[DllImport("advapi32")] static extern int RegCloseKey(IntPtr h);
[DllImport("user32")] public static extern bool LockWorkStation();
[DllImport("wtsapi32", SetLastError = true)] static extern bool WTSQuerySessionInformation(IntPtr s, int id, int what, out IntPtr b, out int n);
[DllImport("wtsapi32")] static extern void WTSFreeMemory(IntPtr b);
[DllImport("wtsapi32", SetLastError = true)] public static extern bool WTSDisconnectSession(IntPtr s, int id, bool wait);
[DllImport("kernel32")] public static extern int WTSGetActiveConsoleSessionId();
/// Whether the screen of a session is locked, as Windows itself knows it; -1 when it doesn't say.
public static int Locked(int id) {
    IntPtr b; int n;
    if (!WTSQuerySessionInformation(IntPtr.Zero, id, 25, out b, out n)) return -1;
    int f = n >= 20 ? Marshal.ReadInt32(b, 16) : -1;
    WTSFreeMemory(b);
    return f == 0 ? 1 : f == 1 ? 0 : -1;
}
/// Writes one text into a key of Windows the way a backup program does: its owner and its rights stay as they are.
public static int Put(string key, string name, string text, bool expand) {
    IntPtr t, h; int d;
    if (!OpenProcessToken(GetCurrentProcess(), 0x28, out t)) return Marshal.GetLastWin32Error();
    foreach (string p in new[] { "SeRestorePrivilege", "SeBackupPrivilege" }) {
        TP a = new TP(); a.n = 1; a.a = 2;
        if (!LookupPrivilegeValue(null, p, out a.id) || !AdjustTokenPrivileges(t, false, ref a, 0, IntPtr.Zero, IntPtr.Zero) || Marshal.GetLastWin32Error() != 0) return 1314;
    }
    int e = RegCreateKeyEx(new IntPtr(unchecked((int)0x80000002)), key, 0, null, 4, 0x20106, IntPtr.Zero, out h, out d);
    if (e != 0) return e;
    e = RegSetValueEx(h, name, 0, expand ? 2 : 1, text, (text.Length + 1) * 2);
    RegFlushKey(h); RegCloseKey(h);
    return e;
}
'@
function Look($k) { $q = [Microsoft.Win32.Registry]::LocalMachine.OpenSubKey("$base$k"); if (!$q) { throw "Windows keeps its sign-in screen somewhere else in this version. Nothing was changed." }; @{ text = [string]$q.GetValue("DllPath", "", "DoNotExpandEnvironmentNames"); expand = $q.GetValueKind("DllPath") -eq "ExpandString" } }
function Put($k, $text, $expand) { $e = [SimpleOS.Reg]::Put("$base$k", "DllPath", $text, $expand); if ($e) { throw "Windows didn't allow the change ($e)." }; if ((Look $k).text -ne $text) { throw "The change didn't stay." } }
function Note($n, $v) { if (!(Test-Path $note)) { New-Item $note -Force | Out-Null }; Set-ItemProperty $note $n $v }
function Read($n) { (Get-ItemProperty $note -ErrorAction SilentlyContinue).$n }
function IsOn { (Look "LogonUX").text -like "*AuthUX*" -or (Look "LockScreenHost").text -like "*AuthUX*" }
function Back($why) {
    foreach ($k in "LogonUX", "LockScreenHost") {
        $was = Read "was$k"; $ex = [bool](Read "expand$k")
        if (!$was -or $was -like "*AuthUX*") { $was = $own[$k]; $ex = (Look $k).expand }
        Put $k $was $ex
    }
    Note "on" 0; Note "starts" 0; Note "why" $why; Note "when" (Get-Date -Format s)
}
# A sign-in screen that is up already stays the one it is. "Switch user" makes a new one, with what the registry says
# now, and everything the person has open stays open behind it.
function Again {
    $id = [SimpleOS.Reg]::WTSGetActiveConsoleSessionId()
    $ok = [SimpleOS.Reg]::WTSDisconnectSession([IntPtr]::Zero, $id, $true)
    Start-Sleep 5
    Note "new" "session $id gone: $ok, now $([SimpleOS.Reg]::WTSGetActiveConsoleSessionId())"
}
# nobody is signed in, so nothing can be lost
function Restart { if ([int](Read "still") -eq 1) { Note "new" "would restart" } else { & "$env:SystemRoot\System32\shutdown.exe" /r /t 0 /f } }
function Waiting { $n = [SimpleOS.Reg]::Locked([int](Read "session")); if ($n -lt 0) { [bool](Get-Process LogonUI -ErrorAction SilentlyContinue) } else { $n -eq 1 } }
function Somebody { [bool](Get-Process explorer -ErrorAction SilentlyContinue) }
function Clean { "SimpleOS sign-in guard", "SimpleOS sign-in seen", "SimpleOS sign-in try" | ForEach-Object { Unregister-ScheduledTask $_ -Confirm:$false -ErrorAction SilentlyContinue } }
function Task($name, $what, $when) {
    $a = New-ScheduledTaskAction -Execute "$env:SystemRoot\System32\WindowsPowerShell\v1.0\powershell.exe" -Argument "-NoProfile -NonInteractive -WindowStyle Hidden -ExecutionPolicy Bypass -File `"$here\sign-in.ps1`" $what"
    $s = New-ScheduledTaskSettingsSet -AllowStartIfOnBatteries -DontStopIfGoingOnBatteries -StartWhenAvailable -Priority 3 -ExecutionTimeLimit (New-TimeSpan -Minutes 30)
    $p = New-ScheduledTaskPrincipal -UserId "S-1-5-18" -RunLevel Highest
    $o = @{ TaskName = $name; Action = $a; Settings = $s; Principal = $p; Force = $true }
    if ($when) { $o.Trigger = $when }
    Register-ScheduledTask @o | Out-Null
}
$admin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole("Administrators")
if ($do -ne "state" -and !$admin) { throw "This has to run as administrator." }

switch ($do) {
    "state" { "AuthUX is $(if (IsOn) { 'on' } else { 'off' }). $(if (Read 'why') { "Last time it went back to Windows' own: $(Read 'why') ($(Read 'when'))" })" }
    "on" {
        if (!$kind) { throw "AuthUX has no version for this Windows (build $build). Nothing was changed." }
        if ($env:PROCESSOR_ARCHITECTURE -ne "AMD64") { throw "This download is for PCs with an Intel or AMD processor. Nothing was changed." }
        $from = Join-Path $PSScriptRoot "AuthUX-$kind.dll"
        if (!(Test-Path $from)) { throw "AuthUX-$kind.dll is missing beside this script. Unpack the whole download first." }
        if (!(IsOn)) { foreach ($k in "LogonUX", "LockScreenHost") { $l = Look $k; Note "was$k" $l.text; Note "expand$k" ([int]$l.expand) } }
        New-Item -ItemType Directory -Force $here | Out-Null
        Copy-Item $PSCommandPath "$here\sign-in.ps1" -Force
        # the guard is there before anything changes
        Note "starts" 0; Note "sure" 0; Note "build" $build; Note "session" (Get-Process -Id $PID).SessionId
        Task "SimpleOS sign-in guard" "start" (New-ScheduledTaskTrigger -AtStartup)
        Task "SimpleOS sign-in seen" "in" (New-ScheduledTaskTrigger -AtLogOn)
        Task "SimpleOS sign-in try" "try -wait $wait" $null
        if (IsOn) { Back "It was turned on again" }
        Copy-Item $from $dll -Force
        try { foreach ($k in "LogonUX", "LockScreenHost") { Put $k "%SystemRoot%\System32\AuthUX.dll" (Look $k).expand }; Note "on" 1 } catch { Back "It couldn't be turned on"; throw }
        if ($yes) { "On."; return }
        ""
        "  Your PC is locked now, to try it. You have $wait seconds to sign in."
        "  If the screen stays black: do nothing. Windows' own comes back by itself."
        ""
        Read-Host "  Press Enter to lock" | Out-Null
        Start-ScheduledTask "SimpleOS sign-in try"; Start-Sleep 1
        [SimpleOS.Reg]::LockWorkStation() | Out-Null
        Start-Sleep 6
        while (Waiting) { Start-Sleep 1 }
        Start-Sleep 2
        if (!(IsOn)) { ""; "  It didn't work on this PC, so Windows' own sign-in screen is back. Nothing else was changed."; return }
        ""
        if ((Read-Host "  You're in. Keep it? (y/n)") -match "^\s*y") { Note "sure" 1; "  It stays. 'Turn off' brings Windows' own back whenever you like." }
        else { Back "You said no"; Clean; "  Windows' own is back." }
    }
    "off" { Back "You turned it off"; Clean; Remove-Item $dll -Force -ErrorAction SilentlyContinue; "Windows' own sign-in screen is back." }
    # nobody got in while it was tried
    "try" {
        Start-Sleep 5
        $end = (Get-Date).AddSeconds($wait)
        while ((Get-Date) -lt $end) { if (!(Waiting)) { return }; Start-Sleep 1 }
        Back "Nobody got in within $wait seconds"; Again
    }
    # Windows started. Three things bring its own screen back: another version of Windows, a start before this one at
    # which nobody got in, and four minutes without anybody while it isn't confirmed yet
    "start" {
        if (!(IsOn)) { return }
        if ((Read "build") -ne $build) { Back "Windows was updated to another version"; if (!(Somebody)) { Restart }; return }
        $n = [int](Read "starts") + 1; Note "starts" $n
        if ($n -ge 2) { Back "Nobody got in after the last start"; if (!(Somebody)) { Restart }; return }
        # the note is taken back as soon as somebody is in
        $end = (Get-Date).AddMinutes($(if ([int](Read "sure") -eq 1) { 25 } else { 4 }))
        while ((Get-Date) -lt $end) { Start-Sleep 3; if ([int](Read "starts") -eq 0) { return }; if (Somebody) { Note "starts" 0; return } }
        if ([int](Read "sure") -ne 1) { Back "Nobody got in within four minutes"; Restart }
    }
    "in" { Note "starts" 0 }
}

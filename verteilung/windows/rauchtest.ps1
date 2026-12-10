# SPDX-License-Identifier: MIT
# Copyright (C) 2026 Patrick Weppelmann
#
# Rauchtest für den Autostart unter Windows — für den Wegwerf-Läufer der CI.
#
# Was auf einem Entwicklerrechner nicht zu prüfen ist, steht hier:
#
#   1. `quiver.exe --background` läuft und zeigt **kein** Fenster.
#   2. Ein zweiter Start übergibt an die laufende Instanz — und **jetzt** ist
#      ein sichtbares Fenster mit dem Titel `mcp-quiver` da.
#   3. `--autostart-an` schreibt `"<pfad>" --background` unter
#      `HKCU\…\CurrentVersion\Run` und schaltet unseren Eintrag unter
#      `…\Explorer\StartupApproved\Run` wieder auf „an“ (`02`).
#   4. `--autostart-aus` räumt den Run-Wert weg.
#
# Benutzt wird das **echte** HKCU des Läufers: der ist ein Wegwerfsystem. Das
# Profil liegt in einem temporären Ordner, der Tresor im Arbeitsspeicher, der
# MCP-Endpunkt auf einem eigenen Port — auf dem Läufer läuft nichts anderes,
# aber ein zweiter Client soll nicht am selben Profil hängen.
#
#   pwsh -File verteilung/windows/rauchtest.ps1 -Exe .\quiver.exe -Profil $env:TEMP\quiver-rauchtest
#
# Aufruf ohne `pwsh` (Windows PowerShell 5.1) geht auch; gebraucht wird nur
# `Add-Type` und die Registry.
#
# Zum Programm: `quiver.exe` zeichnet über OpenGL und braucht dafür 2.0. Ein
# Läufer ohne Grafikkarte hat nur den GDI-Treiber mit OpenGL 1.1 und endet mit
# Exitcode 1. Deshalb legt der Workflow vor diesem Test Mesa (llvmpipe) **neben**
# `quiver.exe` — `opengl32.dll` und `libgallium_wgl.dll`, dazu
# `GALLIUM_DRIVER=llvmpipe`. Hier wird nichts geladen: auf einem Rechner mit
# Grafiktreiber braucht es das nicht, und ein Test, der sich seine Abhängigkeiten
# selbst aus dem Netz holt, prüft etwas anderes als das, was ausgeliefert wird.

[CmdletBinding()]
param(
    [Parameter(Mandatory = $true)][string]$Exe,
    [Parameter(Mandatory = $true)][string]$Profil
)

$ErrorActionPreference = 'Stop'

$Exe = (Resolve-Path $Exe).Path
$Profil = [System.IO.Path]::GetFullPath($Profil)
$Protokoll = Join-Path $Profil 'quiver.log'
$Run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$Genehmigt = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run'

# Die Umgebung für diesen Lauf: eigenes Profil, Tresor im Speicher, eigener
# Port. `QUIVER_AUTOSTART_DIR` bleibt **weg** — sonst schriebe der Client in
# eine Datei statt in die Registry, und genau die soll hier geprüft werden.
$env:QUIVER_PROFILE = $Profil
$env:QUIVER_VAULT = 'memory'
$env:QUIVER_MCP_ADDRESS = '127.0.0.1:18741'
Remove-Item Env:\QUIVER_AUTOSTART_DIR -ErrorAction SilentlyContinue

New-Item -ItemType Directory -Path $Profil -Force | Out-Null

# Fenster des Prozesses über `user32` — `MainWindowHandle` nennt nur *ein*
# Fenster und meldet 0, wenn es versteckt ist. Gebraucht wird beides: „kein
# sichtbares Fenster“ und „ein Fenster mit diesem Titel ist da“.
#
# `IsWindowVisible` allein reicht dafür nicht: winit legt für die Ereignisschleife
# ein eigenes 0×0-Fenster an, das `WS_VISIBLE` **hat** (sonst bekäme es kein
# `WM_PAINT`), aber wegen `WS_EX_LAYERED` nie zu sehen ist — und ohne Titel.
# Gezählt wird deshalb, was ein Benutzer sehen würde: sichtbar, mit Titel, kein
# Werkzeugfenster (die stehen nicht in der Taskleiste).
Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.Runtime.InteropServices;
using System.Text;

public static class QuiverFenster
{
    delegate bool Rueckruf(IntPtr hWnd, IntPtr lParam);

    const int GWL_EXSTYLE = -20;
    const long WS_EX_TOOLWINDOW = 0x00000080;

    [DllImport("user32.dll")] static extern bool EnumWindows(Rueckruf rueckruf, IntPtr lParam);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint prozess);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr hWnd);
    [DllImport("user32.dll")] static extern IntPtr GetWindowLongPtrW(IntPtr hWnd, int index);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetWindowTextW(IntPtr hWnd, StringBuilder text, int laenge);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr hWnd, StringBuilder name, int laenge);

    static string Titel(IntPtr hWnd)
    {
        var text = new StringBuilder(512);
        GetWindowTextW(hWnd, text, 512);
        return text.ToString();
    }

    static string Klasse(IntPtr hWnd)
    {
        var name = new StringBuilder(256);
        GetClassNameW(hWnd, name, 256);
        return name.ToString();
    }

    static bool IstWerkzeugfenster(IntPtr hWnd)
    {
        return (GetWindowLongPtrW(hWnd, GWL_EXSTYLE).ToInt64() & WS_EX_TOOLWINDOW) != 0;
    }

    /// Alle Fenster des Prozesses: "sichtbar:<titel>" bzw. "versteckt:<titel>".
    public static List<string> Alle(int prozess)
    {
        var gefunden = new List<string>();
        EnumWindows((hWnd, lParam) =>
        {
            uint besitzer;
            GetWindowThreadProcessId(hWnd, out besitzer);
            if (besitzer == (uint)prozess)
            {
                gefunden.Add((IsWindowVisible(hWnd) ? "sichtbar:" : "versteckt:") + Titel(hWnd));
            }
            return true;
        }, IntPtr.Zero);
        return gefunden;
    }

    /// Nur die Fenster, die ein Benutzer sehen würde (Titel, ohne Werkzeugfenster).
    public static List<string> Sichtbare(int prozess)
    {
        var sichtbar = new List<string>();
        EnumWindows((hWnd, lParam) =>
        {
            uint besitzer;
            GetWindowThreadProcessId(hWnd, out besitzer);
            if (besitzer != (uint)prozess) { return true; }
            if (!IsWindowVisible(hWnd) || IstWerkzeugfenster(hWnd)) { return true; }
            var titel = Titel(hWnd);
            if (titel.Length == 0) { return true; }
            sichtbar.Add(titel);
            return true;
        }, IntPtr.Zero);
        return sichtbar;
    }

    /// Jedes Fenster des Prozesses mit Klasse und Art — für den Fall, dass ein
    /// Test scheitert: dann steht im Protokoll, *welches* Fenster gestört hat.
    public static List<string> Bericht(int prozess)
    {
        var zeilen = new List<string>();
        EnumWindows((hWnd, lParam) =>
        {
            uint besitzer;
            GetWindowThreadProcessId(hWnd, out besitzer);
            if (besitzer != (uint)prozess) { return true; }
            zeilen.Add(string.Format(
                "{0,-9} {1,-22} titel='{2}'",
                IsWindowVisible(hWnd) ? "sichtbar" : "versteckt",
                Klasse(hWnd),
                Titel(hWnd)));
            return true;
        }, IntPtr.Zero);
        return zeilen;
    }
}
'@

function Zeige-Protokoll {
    if (Test-Path $Protokoll) {
        Write-Host '--- Protokoll des Clients (letzte 40 Zeilen) ---'
        Get-Content $Protokoll -Tail 40 | ForEach-Object { Write-Host "    $_" }
        Write-Host '--- Ende des Protokolls ---'
    }
    else {
        Write-Host "Kein Protokoll unter $Protokoll — der Client kam nicht bis zum Anmelden des Protokolls."
    }
}

# Die letzte Zeile des Clients, die den Autostart betrifft (`Autostart an` bzw.
# `Autostart aus`). Genau die schreibt `--autostart-stand`.
function Letzte-Autostartzeile {
    if (-not (Test-Path $Protokoll)) { return '' }
    $treffer = Get-Content $Protokoll | Select-String -Pattern 'Autostart (an|aus)' | Select-Object -Last 1
    if ($null -eq $treffer) { return '' }
    return $treffer.Line.Trim()
}

# `quiver.exe` mit Argumenten aufrufen und auf das Ende warten. Ein eigener
# Aufruf statt `& $Exe …`, weil ein Programm ohne Konsole (so wird es unter
# Windows ausgeliefert) sonst nicht zuverlässig abgewartet wird.
function Aufrufen {
    param([string[]]$Argumente)
    $prozess = Start-Process -FilePath $Exe -ArgumentList $Argumente -PassThru -Wait -NoNewWindow
    if ($prozess.ExitCode -ne 0) {
        Zeige-Protokoll
        throw "quiver.exe $($Argumente -join ' ') endet mit $($prozess.ExitCode)."
    }
}

# ---------------------------------------------------------------------------
# Voraussetzung: ein Infobereich. Ohne `explorer.exe` gibt es keinen, und dann
# zeigt der Client sein Fenster (er hat ja keinen anderen Weg) — der Test wäre
# nicht aussagekräftig.
# ---------------------------------------------------------------------------
if (-not (Get-Process -Name explorer -ErrorAction SilentlyContinue)) {
    throw 'Auf diesem System läuft kein explorer.exe: es gibt keinen Infobereich, damit auch kein Tray-Symbol. Ohne Tray zeigt der Client sein Fenster — dieser Test braucht eine angemeldete, interaktive Sitzung.'
}

# ---------------------------------------------------------------------------
# 1. Start im Hintergrund: Prozess läuft, kein sichtbares Fenster.
# ---------------------------------------------------------------------------
Write-Host '1/4  quiver.exe --background starten'
$laufend = Start-Process -FilePath $Exe -ArgumentList '--background' -PassThru
Start-Sleep -Seconds 10
if ($laufend.HasExited) {
    Zeige-Protokoll
    throw "quiver.exe ist nach 10 s beendet (Exitcode $($laufend.ExitCode)) — es sollte im Hintergrund weiterlaufen."
}
$alle = [QuiverFenster]::Alle($laufend.Id)
$sichtbar = [QuiverFenster]::Sichtbare($laufend.Id)
Write-Host '    Fenster des Prozesses:'
foreach ($zeile in [QuiverFenster]::Bericht($laufend.Id)) { Write-Host "      $zeile" }
if ($sichtbar.Count -gt 0) {
    Zeige-Protokoll
    throw "Der Start mit --background zeigt ein Fenster ($($sichtbar -join ', ')) — quiver soll nur im Tray sitzen."
}
if (-not ($alle -contains 'versteckt:mcp-quiver')) {
    Zeige-Protokoll
    throw "Es gibt kein verstecktes Fenster mit dem Titel 'mcp-quiver' (gefunden: $($alle -join ', '))."
}
if (-not (Test-Path $Protokoll)) {
    throw "Der Client hat kein Protokoll geschrieben ($Protokoll) — beim Anmelden ohne Konsole ist das die einzige Spur."
}
Write-Host '    in Ordnung: Prozess läuft, kein sichtbares Fenster.'

# ---------------------------------------------------------------------------
# 2. Zweiter Start: er übergibt und endet — das Fenster ist jetzt da.
# ---------------------------------------------------------------------------
Write-Host '2/4  quiver.exe ein zweites Mal starten'
$zweit = Start-Process -FilePath $Exe -PassThru
if (-not $zweit.WaitForExit(30000)) {
    Zeige-Protokoll
    throw 'Der zweite Start endet nicht — er sollte an die laufende Instanz übergeben und sich selbst beenden.'
}
if ($zweit.ExitCode -ne 0) {
    Zeige-Protokoll
    throw "Der zweite Start endet mit $($zweit.ExitCode) statt mit 0."
}
$gefunden = $false
for ($i = 0; $i -lt 20; $i++) {
    Start-Sleep -Milliseconds 500
    if ([QuiverFenster]::Sichtbare($laufend.Id) -contains 'mcp-quiver') { $gefunden = $true; break }
}
if (-not $gefunden) {
    Zeige-Protokoll
    throw "Nach dem zweiten Start ist kein sichtbares Fenster 'mcp-quiver' da (Fenster: $(([QuiverFenster]::Alle($laufend.Id)) -join ', '))."
}
Write-Host '    in Ordnung: das Fenster der laufenden Instanz ist sichtbar.'

# ---------------------------------------------------------------------------
# 3. Autostart: Run-Wert und StartupApproved.
# ---------------------------------------------------------------------------
Write-Host '3/4  Autostart setzen'
# Auf einem frischen Profil fehlt `…\CurrentVersion\Run`, bis ein Programm
# dort etwas einträgt. Ob der Runner ihn mitbringt, war Zufall – und ohne ihn
# endete `--autostart-an` mit `os error 2`. Auf der Wegwerf-VM der CI wird er
# deshalb vorher entfernt: so ist genau dieser Fall jedes Mal geprüft. Lokal
# bleibt die Registry, wie sie ist.
if ($env:GITHUB_ACTIONS -eq 'true' -and (Test-Path $Run)) {
    Remove-Item -Path $Run -Recurse -Force
    Write-Host '    (CI) Run-Schlüssel entfernt: geprüft wird der Fall ohne ihn.'
}
New-Item -Path $Genehmigt -Force | Out-Null
# Windows merkt sich unter `StartupApproved`, ob der Benutzer den Eintrag
# abgeschaltet hat: 12 Bytes, erstes Byte 02 = an, 03 = aus. Hier wird der
# abgeschaltete Fall vorgelegt — genau der aus der Meldung.
$aus = [byte[]](3, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0)
Set-ItemProperty -Path $Genehmigt -Name 'mcp-quiver' -Value $aus

Aufrufen '--autostart-an'

$wert = (Get-ItemProperty -Path $Run -Name 'mcp-quiver').'mcp-quiver'
$erwartet = '"' + $Exe + '" --background'
if ($wert -ne $erwartet) {
    throw "Der Run-Wert lautet '$wert', erwartet wurde '$erwartet'."
}
Write-Host "    Run-Wert: $wert"

$freigabe = (Get-ItemProperty -Path $Genehmigt -Name 'mcp-quiver').'mcp-quiver'
if ($freigabe.Length -ne 12) {
    throw "StartupApproved hat $($freigabe.Length) Bytes statt 12."
}
if ($freigabe[0] -ne 2) {
    throw "StartupApproved steht auf $($freigabe[0]) statt auf 2 — Windows würde den Eintrag nicht starten."
}
Write-Host '    in Ordnung: Run-Wert und Freigabe stehen, wie Windows sie liest.'

# Der Fall aus der Meldung: der Benutzer schaltet den Eintrag im Task-Manager
# ab. Der Run-Wert bleibt stehen — „an“ wäre jetzt eine Lüge.
Set-ItemProperty -Path $Genehmigt -Name 'mcp-quiver' -Value $aus
Aufrufen '--autostart-stand'
$zeile = Letzte-Autostartzeile
if ($zeile -notmatch 'Autostart aus') {
    throw "Nach dem Abschalten meldet der Client nicht 'aus': $zeile"
}
Write-Host '    in Ordnung: abgeschaltet erkennt der Client als „aus“.'

# … und er kann es wieder einschalten, ohne den Run-Wert anzufassen.
Aufrufen '--autostart-an'
$freigabe = (Get-ItemProperty -Path $Genehmigt -Name 'mcp-quiver').'mcp-quiver'
if ($freigabe[0] -ne 2) {
    throw "StartupApproved steht nach dem Einschalten auf $($freigabe[0]) statt auf 2."
}
Aufrufen '--autostart-stand'
$zeile = Letzte-Autostartzeile
if ($zeile -notmatch 'Autostart an') {
    throw "Nach dem Einschalten meldet der Client nicht 'an': $zeile"
}
Write-Host '    in Ordnung: eingeschaltet ist der Eintrag wieder „an“.'

# ---------------------------------------------------------------------------
# 4. Aufräumen und beenden.
# ---------------------------------------------------------------------------
Write-Host '4/4  Autostart entfernen und quiver beenden'
Aufrufen '--autostart-aus'
if ($null -ne (Get-ItemProperty -Path $Run -Name 'mcp-quiver' -ErrorAction SilentlyContinue)) {
    throw 'Der Run-Wert steht nach --autostart-aus noch da.'
}
Write-Host '    Run-Wert entfernt.'

# Erst höflich (Fenster schließen), dann hart: das Fenster zu schließen ist
# ausdrücklich **kein** Beenden — der Client lebt im Tray weiter.
$null = $laufend.CloseMainWindow()
Start-Sleep -Seconds 3
if (-not $laufend.HasExited) {
    Stop-Process -Id $laufend.Id -Force
    Write-Host '    quiver.exe beendet (hart — das Fenster zu schließen beendet ihn nicht).'
}
else {
    Write-Host '    quiver.exe beendet.'
}

Zeige-Protokoll
Write-Host 'Rauchtest bestanden.'

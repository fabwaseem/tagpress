# SPDX-License-Identifier: AGPL-3.0-only
# Copyright (C) 2026 Waseem Anjum

# Asks the running release window what lies under its maximise button. 9 is HTMAXBUTTON, which brings up snap layouts.
# Messages go to the window directly: the mouse is not touched.
$exe = "$(Split-Path $PSScriptRoot)\src-tauri\target\release\tagpress.exe"
$p = Get-CimInstance Win32_Process -Filter "Name='tagpress.exe'" | Where-Object ExecutablePath -eq $exe | Select-Object -First 1
if (-not $p) { 'The release program is not running.'; exit 1 }
Add-Type @'
using System; using System.Collections.Generic; using System.Runtime.InteropServices; using System.Text;
public static class Snap { public struct R { public int L, T, Rt, B; } delegate bool Each(IntPtr h, IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumWindows(Each e, IntPtr l);
 [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr w, Each e, IntPtr l);
 [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, out uint p);
 [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r);
 [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h);
 [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
 [DllImport("user32.dll")] static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
 public static List<string> Ask(uint pid) { var o = new List<string>(); EnumWindows((w, x) => { uint q; GetWindowThreadProcessId(w, out q);
  if (q != pid || !IsWindowVisible(w)) return true;
  EnumChildWindows(w, (h, y) => { R r; GetWindowRect(h, out r); var s = new StringBuilder(99); GetClassNameW(h, s, 99);
   if (s.ToString().IndexOf("chrome", StringComparison.OrdinalIgnoreCase) >= 0 || !IsWindowVisible(h) || r.Rt - r.L > 80) return true;
   int cx = (r.L + r.Rt) / 2, cy = (r.T + r.B) / 2;
   o.Add(s + " " + (r.Rt - r.L) + "x" + (r.B - r.T) + " answers " + SendMessageW(h, 0x84, IntPtr.Zero, (IntPtr)((cy << 16) | (cx & 0xffff)))); return true; }, IntPtr.Zero);
  return true; }, IntPtr.Zero); return o; } }
'@
[Snap]::Ask($p.ProcessId)

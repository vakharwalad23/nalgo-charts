# Loads a library as an app on Windows does and asks it for its version: load.ps1 <file>
# Before that it lists every DLL and function the library needs, as Windows names none of the missing ones.
param([Parameter(Mandatory)] [string] $File)
$ErrorActionPreference = 'Stop'

Add-Type -TypeDefinition @'
using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Runtime.InteropServices;

public static class Library {
  [DllImport("kernel32", SetLastError = true, CharSet = CharSet.Unicode, ExactSpelling = true)]
  static extern IntPtr LoadLibraryExW(string file, IntPtr none, uint how);
  [DllImport("kernel32", SetLastError = true, CharSet = CharSet.Ansi, ExactSpelling = true)]
  static extern IntPtr GetProcAddress(IntPtr library, string name);
  [DllImport("kernel32", SetLastError = true, ExactSpelling = true, EntryPoint = "GetProcAddress")]
  static extern IntPtr GetProcAddressByNumber(IntPtr library, IntPtr number);
  [DllImport("kernel32")]
  static extern uint SetErrorMode(uint mode);
  [UnmanagedFunctionPointer(CallingConvention.Cdecl)]
  delegate uint Version();

  // LOAD_LIBRARY_AS_IMAGE_RESOURCE: to read only. It does not count as loaded, so the real try loads it anew
  const uint ToRead = 0x20;

  static string Reason(int code) {
    return "Windows error " + code + " (0x" + code.ToString("X") + "): " + new Win32Exception(code).Message;
  }

  static IntPtr Open(string file, uint how, out string reason) {
    // No window that waits for a click
    SetErrorMode(1);
    IntPtr library = LoadLibraryExW(file, IntPtr.Zero, how);
    reason = library == IntPtr.Zero ? Reason(Marshal.GetLastWin32Error()) : null;
    return library;
  }

  // Walks the import table: 20 bytes a DLL, with the list of names at 0 and the name of the DLL at 12
  public static List<string> Needs(string file, out int missing) {
    var lines = new List<string>();
    string reason;
    missing = 0;
    IntPtr start = Open(file, ToRead, out reason);
    if (start == IntPtr.Zero) throw new Exception(file + " is no library: " + reason);
    // The lowest bits say how it was opened
    start = (IntPtr)((long)start & ~0xffffL);
    int header = Marshal.ReadInt32(start, 0x3c);
    int table = Marshal.ReadInt32(start, header + 24 + 112 + 8);
    for (int at = table; table != 0 && Marshal.ReadInt32(start, at + 12) != 0; at += 20) {
      string name = Marshal.PtrToStringAnsi(IntPtr.Add(start, Marshal.ReadInt32(start, at + 12)));
      IntPtr needed = Open(name, 0, out reason);
      if (needed == IntPtr.Zero) {
        missing++;
        lines.Add("NOT FOUND " + name + ": " + reason);
        continue;
      }
      int count = 0;
      var gone = new List<string>();
      int names = Marshal.ReadInt32(start, at) != 0 ? Marshal.ReadInt32(start, at) : Marshal.ReadInt32(start, at + 16);
      for (int one = names; Marshal.ReadInt64(start, one) != 0; one += 8, count++) {
        long entry = Marshal.ReadInt64(start, one);
        string function = entry < 0 ? "number " + (entry & 0xffff) : Marshal.PtrToStringAnsi(IntPtr.Add(start, (int)entry + 2));
        IntPtr found = entry < 0 ? GetProcAddressByNumber(needed, (IntPtr)(entry & 0xffff)) : GetProcAddress(needed, function);
        if (found == IntPtr.Zero) gone.Add(function);
      }
      lines.Add("found " + name + ", " + (count - gone.Count) + " of " + count + " functions");
      foreach (string function in gone) lines.Add("NOT FOUND " + function + " in " + name);
      missing += gone.Count;
    }
    return lines;
  }

  public static uint Ask(string file, string function) {
    string reason;
    IntPtr library = Open(file, 0, out reason);
    if (library == IntPtr.Zero) throw new Exception("not loaded, " + reason);
    IntPtr address = GetProcAddress(library, function);
    if (address == IntPtr.Zero) throw new Exception(function + ": " + Reason(Marshal.GetLastWin32Error()));
    return Marshal.GetDelegateForFunctionPointer<Version>(address)();
  }
}
'@

$path = (Resolve-Path $File).Path
"$path, $((Get-Item $path).Length) bytes"
"sha256 $((Get-FileHash $path -Algorithm SHA256).Hash.ToLower())"
$missing = 0
[Library]::Needs($path, [ref] $missing)
$abi = [Library]::Ask($path, 'nalgo_chart_abi')
if ($abi -ne 1) { throw "the library answers $abi" }
if ($missing -ne 0) { throw "$missing of the things it needs were not found" }
"loaded, version $abi of the C interface"

# Runs a program on a Windows desktop of its own, so that none of its windows can ever show up in front of somebody.
# Prints its process id and stays until it is over.
param([Parameter(Mandatory)][string]$Program)
Add-Type @'
using System; using System.ComponentModel; using System.Runtime.InteropServices;
public static class Unseen {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Start { public int cb; public string a, desktop, title; public int x, y, w, h, cw, ch, fill, flags; public short show, b; public IntPtr c, input, output, error; }
  [StructLayout(LayoutKind.Sequential)] struct Made { public IntPtr process, thread; public int id, threadId; }
  [DllImport("user32", CharSet = CharSet.Unicode, SetLastError = true)] static extern IntPtr CreateDesktopW(string name, IntPtr a, IntPtr b, int flags, uint access, IntPtr security);
  [DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcessW(string program, string line, IntPtr a, IntPtr b, bool inherit, int flags, IntPtr env, string folder, ref Start start, out Made made);
  [DllImport("kernel32")] static extern int WaitForSingleObject(IntPtr what, int ms);
  public static void Run(string program) {
    string name = "waveline-test-" + System.Diagnostics.Process.GetCurrentProcess().Id;
    if (CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero) == IntPtr.Zero) throw new Win32Exception();
    var start = new Start { desktop = "WinSta0\\" + name }; start.cb = Marshal.SizeOf(start); Made made;
    if (!CreateProcessW(program, null, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero, null, ref start, out made)) throw new Win32Exception();
    Console.WriteLine(made.id); Console.Out.Flush();
    WaitForSingleObject(made.process, -1);
  }
}
'@
[Unseen]::Run((Resolve-Path $Program).Path)

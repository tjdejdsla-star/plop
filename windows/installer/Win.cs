// 확인 스크립트(lib.ps1)가 부르는 윈도우 함수들.
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;

public static class Win {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int L, T, Rt, B; }
  [StructLayout(LayoutKind.Sequential)] struct P { public int X, Y; }
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string t);
  [DllImport("user32")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
  [DllImport("user32")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32")] public static extern bool ShowWindow(IntPtr h, int how);
  [DllImport("user32")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr SendMessageTimeout(IntPtr h, uint m, IntPtr w, string l, uint f, uint t, out IntPtr r);
  [DllImport("dwmapi")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out R r, int n);
  [DllImport("user32")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32")] public static extern uint GetDpiForWindow(IntPtr h);
  [DllImport("user32")] public static extern bool SetWindowPos(IntPtr h, IntPtr z, int x, int y, int w, int t, uint f);

  // ---- 그 자리에 있는 창
  [DllImport("user32")] static extern IntPtr WindowFromPoint(P p);
  [DllImport("user32")] static extern IntPtr GetAncestor(IntPtr h, uint f);
  [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr h, out int pid);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder s, int n);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetWindowText(IntPtr h, StringBuilder s, int n);
  public static IntPtr At(int x, int y) { return GetAncestor(WindowFromPoint(new P { X = x, Y = y }), 2); }
  public static int Owner(IntPtr h) { int pid; GetWindowThreadProcessId(h, out pid); return pid; }
  public static string Kind(IntPtr h) { var s = new StringBuilder(200); GetClassName(h, s, 200); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowText(h, s, 200); return s.ToString(); }

  // ---- 스레드
  [DllImport("kernel32")] static extern IntPtr OpenThread(uint a, bool b, int id);
  [DllImport("kernel32")] static extern int GetThreadDescription(IntPtr h, out IntPtr name);
  [DllImport("ntdll")] static extern int NtQueryInformationThread(IntPtr h, int what, out IntPtr to, int n, IntPtr got);
  [DllImport("kernel32")] static extern IntPtr LocalFree(IntPtr p);
  [DllImport("kernel32")] static extern bool CloseHandle(IntPtr h);
  public static string ThreadName(int id) {
    var h = OpenThread(0x800, false, id);
    if (h == IntPtr.Zero) return "";
    IntPtr p; GetThreadDescription(h, out p); CloseHandle(h);
    var s = Marshal.PtrToStringUni(p); LocalFree(p);
    return s;
  }
  // 시작한 함수가 든 부품: "ntdll.dll+1f2a0"
  public static string ThreadFrom(Process of, int id) {
    var h = OpenThread(0x40, false, id);
    if (h == IntPtr.Zero) return "?";
    IntPtr at; NtQueryInformationThread(h, 9, out at, IntPtr.Size, IntPtr.Zero); CloseHandle(h);
    foreach (ProcessModule m in of.Modules) {
      long gap = at.ToInt64() - m.BaseAddress.ToInt64();
      if (gap >= 0 && gap < m.ModuleMemorySize) return m.ModuleName + "+" + gap.ToString("x");
    }
    return "?";
  }

  // ---- 화면 크기
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct Mode {
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device;
    public short Spec, Driver, Size, Extra; public int Fields, X, Y, Turn, Fixed; public short Color, Duplex, Fine, Font, Collate;
    [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
    public short Ink; public int Bits, Wide, Tall, Flags, Hz, A, B, C, D, E, F, G, H;
  }
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern bool EnumDisplaySettings(string device, int n, ref Mode m);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int ChangeDisplaySettings(ref Mode m, int f);
  // 이 기계가 낼 수 있는 것 가운데 w x h 를 넘지 않는 가장 큰 것으로. 바꾼 뒤의 크기를 돌려준다
  public static string Size(int w, int h) {
    var best = new Mode(); var m = new Mode { Size = (short)Marshal.SizeOf(typeof(Mode)) };
    for (int i = 0; EnumDisplaySettings(null, i, ref m); i++)
      if (m.Bits == 32 && m.Wide <= w && m.Tall <= h && (long)m.Wide * m.Tall > (long)best.Wide * best.Tall) best = m;
    if (best.Wide == 0) return "고를 것이 없어요";
    best.Fields = 0x180000;
    return best.Wide + "x" + best.Tall + (ChangeDisplaySettings(ref best, 0) == 0 ? "" : " 로 바꾸지 못했어요");
  }

  // ---- 화면 배율. 설정 앱이 쓰는 길(문서에 없는 -3, -4 번)
  [StructLayout(LayoutKind.Sequential)] struct Dpi { public int Kind, Size; public uint Low; public int High; public uint Id; public int A, B, C; }
  [DllImport("user32")] static extern int GetDisplayConfigBufferSizes(uint f, out uint paths, out uint modes);
  [DllImport("user32")] static extern int QueryDisplayConfig(uint f, ref uint paths, IntPtr p, ref uint modes, IntPtr m, IntPtr top);
  [DllImport("user32")] static extern int DisplayConfigGetDeviceInfo(ref Dpi d);
  [DllImport("user32")] static extern int DisplayConfigSetDeviceInfo(ref Dpi d);
  static readonly int[] Steps = { 100, 125, 150, 175, 200, 225, 250, 300, 350, 400, 450, 500 };
  // 안 됐으면 까닭, 됐으면 ""
  public static string Scale(int percent) {
    uint paths, modes;
    int e = GetDisplayConfigBufferSizes(2, out paths, out modes);
    if (e != 0) return "sizes " + e;
    IntPtr p = Marshal.AllocHGlobal((int)paths * 72), m = Marshal.AllocHGlobal((int)modes * 64);
    try {
      e = QueryDisplayConfig(2, ref paths, p, ref modes, m, IntPtr.Zero);
      if (e != 0 || paths == 0) return "query " + e;
      var d = new Dpi { Kind = -3, Size = 32, Low = (uint)Marshal.ReadInt32(p, 0), High = Marshal.ReadInt32(p, 4), Id = (uint)Marshal.ReadInt32(p, 8) };
      e = DisplayConfigGetDeviceInfo(ref d);
      if (e != 0) return "get " + e;
      // A 는 가장 작은 것이 권하는 배율에서 몇 칸 아래인지, C 는 몇 칸 위까지인지
      int want = Array.IndexOf(Steps, percent) + d.A;
      if (want > d.C) return "most " + Steps[d.C - d.A] + "%";
      d.Kind = -4; d.Size = 24; d.A = want;
      e = DisplayConfigSetDeviceInfo(ref d);
      return e == 0 ? "" : "set " + e;
    } finally { Marshal.FreeHGlobal(p); Marshal.FreeHGlobal(m); }
  }

  // ---- 알림을 눌렀을 때 윈도우가 하는 일과 같다: 이름(CLSID)으로 plop 을 찾아(없으면 켜서) 무엇을 눌렀는지 알린다
  [ComImport, Guid("53E31837-6600-4A81-9395-75CFFE746F94"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
  interface IEar { void Activate([MarshalAs(UnmanagedType.LPWStr)] string app, [MarshalAs(UnmanagedType.LPWStr)] string args, IntPtr data, uint count); }
  public static void Press(string args) {
    var ear = (IEar)Activator.CreateInstance(Type.GetTypeFromCLSID(new Guid("5D0F6C3A-7E0B-4A58-9B63-2F1C8A47E911")));
    ear.Activate("plop.app", args, IntPtr.Zero, 0);
    Marshal.ReleaseComObject(ear);
  }
}

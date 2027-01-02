// 확인 스크립트(lib.ps1)가 부르는 윈도우 함수들.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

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
  // 그 자리를 덮은 콘솔 창을 작업 표시줄로 내린다
  public static void Lower(int x, int y) { var h = At(x, y); if (Kind(h).StartsWith("CASCADIA")) ShowWindow(h, 6); }
  public static int Owner(IntPtr h) { int pid; GetWindowThreadProcessId(h, out pid); return pid; }
  public static string Kind(IntPtr h) { var s = new StringBuilder(200); GetClassName(h, s, 200); return s.ToString(); }
  public static string Title(IntPtr h) { var s = new StringBuilder(200); GetWindowText(h, s, 200); return s.ToString(); }

  // ---- 창의 속과 꼴
  [DllImport("user32", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr p, IntPtr after, string c, string t);
  [DllImport("user32")] public static extern IntPtr GetDlgItem(IntPtr h, int id);
  [DllImport("user32")] public static extern bool IsWindowEnabled(IntPtr h);
  [DllImport("user32")] public static extern bool IsZoomed(IntPtr h);
  [DllImport("user32")] public static extern bool IsIconic(IntPtr h);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern IntPtr SendMessage(IntPtr h, uint m, IntPtr w, StringBuilder s);
  // 그 종류의 맨 바깥 창 모두
  public static IntPtr[] Tops(string kind) {
    var all = new List<IntPtr>();
    for (var h = IntPtr.Zero; (h = FindWindowEx(IntPtr.Zero, h, kind, null)) != IntPtr.Zero;) all.Add(h);
    return all.ToArray();
  }
  // 그 창 안(안쪽 창의 속까지)에서 그 글이 적힌, 보이는 것
  delegate bool Each(IntPtr h, IntPtr l);
  [DllImport("user32")] static extern bool EnumChildWindows(IntPtr p, Each f, IntPtr l);
  public static IntPtr Inner(IntPtr h, string text) {
    var found = IntPtr.Zero;
    EnumChildWindows(h, (c, l) => { if (Title(c) == text && IsWindowVisible(c)) found = c; return found == IntPtr.Zero; }, IntPtr.Zero);
    return found;
  }
  // 고르는 칸(체크 상자)이 켜져 있나
  public static bool Ticked(IntPtr h) { return SendMessage(h, 0xF0, IntPtr.Zero, null) == (IntPtr)1; }
  // 글 칸에 적힌 것. 남의 프로그램의 칸은 이렇게 물어야 준다
  public static string Text(IntPtr h) { var s = new StringBuilder(40000); SendMessage(h, 0xD, (IntPtr)s.Capacity, s); return s.ToString(); }
  public static R Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r; }

  // ---- 오른쪽 단추 메뉴. 펼쳐진 메뉴 창에게 제 메뉴가 무엇인지 물어 줄을 읽는다
  public class Line { public string Text; public bool Ticked; public R At; }
  [DllImport("user32")] static extern int GetMenuItemCount(IntPtr m);
  [DllImport("user32", CharSet = CharSet.Unicode)] static extern int GetMenuString(IntPtr m, uint i, StringBuilder s, int n, uint f);
  [DllImport("user32")] static extern uint GetMenuState(IntPtr m, uint i, uint f);
  [DllImport("user32")] static extern bool GetMenuItemRect(IntPtr h, IntPtr m, uint i, out R r);
  // 가르는 줄은 뺀다. 글은 "열기" 나 "한 줄 보내기\tCtrl+Shift+Space" 꼴이다
  public static Line[] Menu(IntPtr h) {
    var m = SendMessage(h, 0x1E1, IntPtr.Zero, null);
    var all = new List<Line>();
    for (uint i = 0; i < GetMenuItemCount(m); i++) {
      var s = new StringBuilder(200);
      GetMenuString(m, i, s, 200, 0x400);
      if (s.Length == 0) continue;
      var line = new Line { Text = s.ToString(), Ticked = (GetMenuState(m, i, 0x400) & 8) != 0 };
      GetMenuItemRect(IntPtr.Zero, m, i, out line.At);
      all.Add(line);
    }
    return all.ToArray();
  }

  // ---- 마우스와 글자판
  [StructLayout(LayoutKind.Explicit, Size = 40)] struct Stroke {
    [FieldOffset(0)] public int Kind; [FieldOffset(10)] public ushort Letter; [FieldOffset(12)] public uint Flags;
  }
  [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
  [DllImport("user32")] static extern bool GetCursorPos(out P at);
  [DllImport("user32")] static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32")] static extern uint SendInput(uint n, Stroke[] all, int size);
  // 사람처럼 누른다: 그 자리로 가서 누르고 뗀다. 다른 창에 덮여 있으면 누르지 않고 까닭을 준다. 됐으면 ""
  public static string Click(IntPtr on, int x, int y, bool right, int times) {
    Move(x, y);
    var top = At(x, y);
    if (on != IntPtr.Zero && top != on) return "다른 창에 덮여 있어요: [" + Kind(top) + "] " + Title(top);
    for (int i = 0; i < times; i++) {
      Hold(true, right); Thread.Sleep(40); Hold(false, right); Thread.Sleep(60);
    }
    return "";
  }
  // 손으로 옮기듯 지나간다. 한 번에 건너뛰면 떠난 자리의 창(알림)이 마우스가 아직 얹혀 있는 줄 안다
  public static void Move(int x, int y) {
    P from; GetCursorPos(out from);
    for (int i = 1; i <= 10; i++) {
      SetCursorPos(from.X + (x - from.X) * i / 10, from.Y + (y - from.Y) * i / 10);
      mouse_event(1, 0, 0, 0, UIntPtr.Zero);
      Thread.Sleep(8);
    }
    Thread.Sleep(80);
  }
  public static bool CursorAt(int x, int y) {
    P pos;
    return GetCursorPos(out pos) && pos.X == x && pos.Y == y;
  }
  public static void Hold(bool down, bool right) { mouse_event(down ? (right ? 8u : 2u) : (right ? 16u : 4u), 0, 0, 0, UIntPtr.Zero); }
  // 위로 한 칸이 120
  public static void Wheel(int by) { mouse_event(0x800, 0, 0, by, UIntPtr.Zero); }
  // 글자를 하나씩 친다(한글도 다 된 글자로 들어간다)
  public static void Write(string text) {
    foreach (var c in text) {
      SendInput(2, new[] { new Stroke { Kind = 1, Letter = c, Flags = 4 }, new Stroke { Kind = 1, Letter = c, Flags = 6 } }, 40);
      Thread.Sleep(8);
    }
  }

  // ---- 잠금. 잠기면 글자판과 마우스가 로그인 화면으로 가서, 보통 프로그램은 그 바탕 화면을 열지 못한다
  [DllImport("user32")] static extern IntPtr OpenInputDesktop(uint f, bool inherit, uint access);
  [DllImport("user32")] static extern bool CloseDesktop(IntPtr d);
  [DllImport("user32")] public static extern bool LockWorkStation();
  public static bool Locked() {
    var d = OpenInputDesktop(0, false, 1);
    if (d == IntPtr.Zero) return true;
    CloseDesktop(d);
    return false;
  }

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

  // ---- 두 그림에서 밝기가 by 보다 더 다른 점의 몫(0~1). 점마다 네 바이트
  public static double Apart(byte[] a, byte[] b, int by) {
    int n = 0;
    for (int i = 0; i + 3 < a.Length; i += 4) if (Math.Abs(a[i + 1] - b[i + 1]) > by) n++;
    return n * 4.0 / a.Length;
  }
}

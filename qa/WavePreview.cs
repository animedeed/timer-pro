// Проверка окна eframe на отдельном невидимом рабочем столе Windows.
// Никакого переключения рабочего стола и резервного запуска на основном.
using System;
using System.ComponentModel;
using System.IO;
using System.Runtime.InteropServices;
using System.Text;

public static class WavePreview {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    struct Startup {
        public int size;
        public string reserved, desktop, title;
        public uint x, y, width, height, columns, rows, fill, flags;
        public short show, length;
        public IntPtr bytes, input, output, error;
    }
    [StructLayout(LayoutKind.Sequential)]
    struct ProcessInfo {
        public IntPtr process, thread;
        public uint id, threadId;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern IntPtr CreateDesktopW(string name, IntPtr device, IntPtr mode, uint flags, uint access, IntPtr security);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr desktop);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
    static extern bool CreateProcessW(string exe, StringBuilder line, IntPtr processSecurity, IntPtr threadSecurity,
        bool inherit, uint flags, IntPtr environment, string directory, ref Startup startup, out ProcessInfo info);
    [DllImport("kernel32.dll", SetLastError = true)] static extern uint WaitForSingleObject(IntPtr h, uint ms);
    [DllImport("kernel32.dll", SetLastError = true)] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
    [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool TerminateProcess(IntPtr h, uint code);

    [StructLayout(LayoutKind.Sequential)] struct Rect { public int l,t,r,b; }
    delegate bool EnumWindow(IntPtr window, IntPtr data);
    [DllImport("user32.dll")] static extern bool EnumDesktopWindows(IntPtr desktop, EnumWindow callback, IntPtr user);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
    [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr window);
    [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern bool GetClientRect(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern int GetWindowRgnBox(IntPtr window, out Rect rect);
    [DllImport("user32.dll")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr dpi);

    // Замеры извне, только у собственного окна на изолированном столе. Позиция
    // и размер HWND отличаются от рамки видимой части. Мышь не используется.
    static uint Observe(IntPtr desktop, ProcessInfo child, string profile) {
        var clock = System.Diagnostics.Stopwatch.StartNew();
        var rows = new StringBuilder("ms,x,y,width,height,region,left,top,right,bottom\n");
        IntPtr window = IntPtr.Zero;
        string previous = null;
        var dpi = SetThreadDpiAwarenessContext(new IntPtr(-4));
        try {
            uint result;
            while ((result = WaitForSingleObject(child.process, 8)) == 258 && clock.ElapsedMilliseconds < 80000) {
                if (window == IntPtr.Zero) {
                    EnumDesktopWindows(desktop, (hwnd, data) => {
                        uint pid; Rect bounds;
                        GetWindowThreadProcessId(hwnd, out pid);
                        if (pid != child.id || !IsWindowVisible(hwnd) || !GetClientRect(hwnd, out bounds) || bounds.r < 160) return true;
                        window = hwnd;
                        return false;
                    }, IntPtr.Zero);
                    if (window == IntPtr.Zero) continue;
                }
                Rect p, c, r;
                if (!GetWindowRect(window, out p) || !GetClientRect(window, out c) || c.r <= 0 || c.b <= 0) continue;
                int region = GetWindowRgnBox(window, out r);
                string row = String.Join(",", p.l, p.t, c.r, c.b, region, r.l, r.t, r.r, r.b);
                if (row == previous) continue;
                rows.Append(clock.ElapsedMilliseconds).Append(',').AppendLine(row);
                previous = row;
            }
            if (result == 0 && Directory.Exists(profile)) File.WriteAllText(Path.Combine(profile, "window.csv"), rows.ToString());
            return result;
        } finally {
            if (dpi != IntPtr.Zero) SetThreadDpiAwarenessContext(dpi);
        }
    }

    public static void Run(string exe, string profile) {
        if (!Path.IsPathRooted(exe) || !File.Exists(exe) || !Path.IsPathRooted(profile) ||
            Directory.Exists(profile) || profile.IndexOf('"') >= 0) throw new ArgumentException("Expected a build and a new test profile.");
        string name = "TimerProWave_QA_" + Guid.NewGuid().ToString("N");
        // Доступ только к объектам тестового стола, без DESKTOP_SWITCHDESKTOP.
        IntPtr desktop = CreateDesktopW(name, IntPtr.Zero, IntPtr.Zero, 0, 0xC7, IntPtr.Zero);
        if (desktop == IntPtr.Zero) throw new Win32Exception();
        try {
            var start = new Startup {size = Marshal.SizeOf(typeof(Startup)), desktop = name, flags = 1, show = 0};
            var args = new StringBuilder("\"" + exe + "\" --test-profile \"" + profile + "\" --wave-preview");
            ProcessInfo child;
            if (!CreateProcessW(exe, args, IntPtr.Zero, IntPtr.Zero, false, 0, IntPtr.Zero,
                Path.GetDirectoryName(exe), ref start, out child)) throw new Win32Exception();
            try {
                uint result = Observe(desktop, child, profile);
                if (result == 258) {
                    // Только принадлежащий этой проверке процесс с отдельными тестовыми данными.
                    TerminateProcess(child.process, 124);
                    throw new TimeoutException("Wave preview timed out.");
                }
                uint code;
                if (result != 0 || !GetExitCodeProcess(child.process, out code)) throw new Win32Exception();
                if (code != 0) throw new InvalidOperationException("Wave preview exit " + code);
            } finally { CloseHandle(child.thread); CloseHandle(child.process); }
        } finally { CloseDesktop(desktop); }
    }
}

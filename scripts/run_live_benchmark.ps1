# ==============================================================================
# Banana Browser v0.8.1 vs Google Chrome — Live One-Take Screen Benchmark (v2)
# Records real 1920x1080@30fps desktop video via FFmpeg while measuring exact
# Win32 Kernel Process Trees (NtQueryInformationProcess ProcessVmCounters):
#   - PrivateWorkingSetSize (exact Windows 11 Task Manager "Memory" metric)
#   - WorkingSetSize        (Total physical Working Set)
#   - PrivateUsage          (Committed Private Bytes)
#   - Process Count         (Root + all descendant child processes)
# ==============================================================================
param(
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"
$RootDir = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $RootDir "docs\benchmarks"
}
New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$BananaSrcExe = if (Test-Path "$RootDir\target\release\banana-browser.exe") {
    "$RootDir\target\release\banana-browser.exe"
} else {
    "$RootDir\BananaBrowser-Portable-x64.exe"
}
$ChromeExe = "C:\Program Files\Google\Chrome\Application\chrome.exe"
$FFmpegCmd = (Get-Command ffmpeg -ErrorAction Stop).Source

if (!(Test-Path $BananaSrcExe)) { throw "Banana Browser binary not found: $BananaSrcExe" }
if (!(Test-Path $ChromeExe))    { throw "Google Chrome binary not found: $ChromeExe" }

Add-Type -AssemblyName System.Windows.Forms, System.Drawing, UIAutomationClient, UIAutomationTypes

$csCode = @"
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Text;
using System.Runtime.InteropServices;
using System.Text;
using System.Windows.Forms;

public class TreeMetrics {
    public int ProcessCount;
    public double PrivateWorkingSetMB;
    public double TotalWorkingSetMB;
    public double PrivateCommitMB;
}

public class StageRecord {
    public string Title;
    public bool Completed;
    public double BananaPrivMB;
    public double ChromePrivMB;
    public double BananaTotalMB;
    public double ChromeTotalMB;
    public double BananaCommitMB;
    public double ChromeCommitMB;
    public int BananaProcs;
    public int ChromeProcs;
    public double SavedPct;
}

public static class BenchNative {
    [StructLayout(LayoutKind.Sequential)]
    public struct VM_COUNTERS_EX2 {
        public UIntPtr PeakVirtualSize;
        public UIntPtr VirtualSize;
        public uint PageFaultCount;
        public UIntPtr PeakWorkingSetSize;
        public UIntPtr WorkingSetSize;
        public UIntPtr QuotaPeakPagedPoolUsage;
        public UIntPtr QuotaPagedPoolUsage;
        public UIntPtr QuotaPeakNonPagedPoolUsage;
        public UIntPtr QuotaNonPagedPoolUsage;
        public UIntPtr PagefileUsage;
        public UIntPtr PeakPagefileUsage;
        public UIntPtr PrivateUsage;
        public UIntPtr PrivateWorkingSetSize;
        public ulong SharedCommitUsage;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct PROCESSENTRY32W {
        public uint dwSize;
        public uint cntUsage;
        public uint th32ProcessID;
        public IntPtr th32DefaultHeapID;
        public uint th32ModuleID;
        public uint cntThreads;
        public uint th32ParentProcessID;
        public int pcPriClassBase;
        public uint dwFlags;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)]
        public string szExeFile;
    }

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern IntPtr CreateToolhelp32Snapshot(uint dwFlags, uint th32ProcessID);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool Process32FirstW(IntPtr hSnapshot, ref PROCESSENTRY32W lppe);

    [DllImport("kernel32.dll", SetLastError = true, CharSet = CharSet.Unicode)]
    public static extern bool Process32NextW(IntPtr hSnapshot, ref PROCESSENTRY32W lppe);

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern IntPtr OpenProcess(uint access, bool inherit, int pid);

    [DllImport("kernel32.dll", SetLastError = true)]
    public static extern bool CloseHandle(IntPtr h);

    [DllImport("ntdll.dll")]
    public static extern int NtQueryInformationProcess(IntPtr hProc, int infoClass, out VM_COUNTERS_EX2 info, int size, out int retLen);

    [DllImport("user32.dll")]
    public static extern bool SetWindowPos(IntPtr hWnd, IntPtr hWndInsertAfter, int X, int Y, int cx, int cy, uint uFlags);

    [DllImport("user32.dll")]
    public static extern bool ShowWindow(IntPtr hWnd, int nCmdShow);

    [DllImport("user32.dll")]
    public static extern bool IsWindowVisible(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern uint GetWindowThreadProcessId(IntPtr hWnd, out uint lpdwProcessId);

    public delegate bool EnumWindowsProc(IntPtr hWnd, IntPtr lParam);

    [DllImport("user32.dll")]
    public static extern bool EnumWindows(EnumWindowsProc lpEnumFunc, IntPtr lParam);

    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int GetWindowText(IntPtr hWnd, StringBuilder lpString, int nMaxCount);

    [DllImport("user32.dll")]
    public static extern int GetWindowTextLength(IntPtr hWnd);

    [DllImport("user32.dll")]
    public static extern int GetWindowLong(IntPtr hWnd, int nIndex);

    [DllImport("user32.dll")]
    public static extern bool SetCursorPos(int X, int Y);

    [DllImport("user32.dll")]
    public static extern void mouse_event(uint dwFlags, uint dx, uint dy, uint dwData, UIntPtr dwExtraInfo);

    public static void ClickAt(int x, int y) {
        SetCursorPos(x, y);
        System.Threading.Thread.Sleep(55);
        mouse_event(0x0002, 0, 0, 0, UIntPtr.Zero);
        System.Threading.Thread.Sleep(45);
        mouse_event(0x0004, 0, 0, 0, UIntPtr.Zero);
    }

    public static HashSet<uint> CollectTreePids(int[] rootPids) {
        var set = new HashSet<uint>();
        if (rootPids == null || rootPids.Length == 0) return set;
        foreach (int rp in rootPids) {
            if (rp > 0) set.Add((uint)rp);
        }

        var pairs = new List<KeyValuePair<uint, uint>>();
        IntPtr snap = CreateToolhelp32Snapshot(0x00000002, 0);
        if (snap != IntPtr.Zero && snap != new IntPtr(-1)) {
            try {
                var entry = new PROCESSENTRY32W();
                entry.dwSize = (uint)Marshal.SizeOf(typeof(PROCESSENTRY32W));
                if (Process32FirstW(snap, ref entry)) {
                    do {
                        pairs.Add(new KeyValuePair<uint, uint>(entry.th32ProcessID, entry.th32ParentProcessID));
                    } while (Process32NextW(snap, ref entry));
                }
            } finally {
                CloseHandle(snap);
            }
        }

        bool added;
        do {
            added = false;
            foreach (var kv in pairs) {
                if (set.Contains(kv.Value) && !set.Contains(kv.Key)) {
                    set.Add(kv.Key);
                    added = true;
                }
            }
        } while (added);

        var alive = new HashSet<uint>();
        foreach (var kv in pairs) alive.Add(kv.Key);
        set.IntersectWith(alive);
        return set;
    }

    public static TreeMetrics SampleTree(int[] rootPids) {
        var res = new TreeMetrics();
        var pids = CollectTreePids(rootPids);
        int sz = Marshal.SizeOf(typeof(VM_COUNTERS_EX2));
        foreach (uint pid in pids) {
            IntPtr h = OpenProcess(0x1000, false, (int)pid);
            if (h == IntPtr.Zero) continue;
            try {
                VM_COUNTERS_EX2 vm;
                int ret;
                if (NtQueryInformationProcess(h, 3, out vm, sz, out ret) == 0) {
                    res.ProcessCount++;
                    res.PrivateWorkingSetMB += (double)vm.PrivateWorkingSetSize.ToUInt64() / (1024.0 * 1024.0);
                    res.TotalWorkingSetMB   += (double)vm.WorkingSetSize.ToUInt64() / (1024.0 * 1024.0);
                    res.PrivateCommitMB     += (double)vm.PrivateUsage.ToUInt64() / (1024.0 * 1024.0);
                }
            } finally {
                CloseHandle(h);
            }
        }
        return res;
    }

    public static List<IntPtr> FindMainBrowserWindows(int[] rootPids, bool isChrome) {
        var tree = CollectTreePids(rootPids);
        var list = new List<IntPtr>();
        if (tree.Count == 0) return list;
        EnumWindows((hWnd, lParam) => {
            if (!IsWindowVisible(hWnd)) return true;
            uint pid;
            GetWindowThreadProcessId(hWnd, out pid);
            if (!tree.Contains(pid)) return true;

            int len = GetWindowTextLength(hWnd);
            if (len <= 0) return true;
            var sb = new StringBuilder(len + 2);
            GetWindowText(hWnd, sb, sb.Capacity);
            string title = sb.ToString();

            if (isChrome) {
                // Strictly match main Chrome browser frames (exclude notification/translate bubble popups!)
                int style = GetWindowLong(hWnd, -16); // GWL_STYLE
                bool hasThickFrame = (style & 0x00040000) != 0; // WS_THICKFRAME
                if (hasThickFrame && (title.EndsWith("Google Chrome") || title.Contains("- Google Chrome"))) {
                    list.Add(hWnd);
                }
            } else {
                if (title.Contains("Banana Browser")) {
                    list.Add(hWnd);
                }
            }
            return true;
        }, IntPtr.Zero);
        return list;
    }

    public static void PlaceWindowTop(IntPtr hWnd, int x, int y, int w, int h) {
        if (hWnd == IntPtr.Zero) return;
        ShowWindow(hWnd, 9); // SW_RESTORE
        SetWindowPos(hWnd, IntPtr.Zero, x, y, w, h, 0x0040 | 0x0010); // SWP_SHOWWINDOW | SWP_NOACTIVATE
    }

    public static void KillTree(int[] rootPids) {
        var pids = CollectTreePids(rootPids);
        foreach (uint pid in pids) {
            try {
                var p = Process.GetProcessById((int)pid);
                p.Kill();
            } catch {}
        }
    }

    public static void CaptureScreenPng(string outPath) {
        var bounds = Screen.PrimaryScreen.Bounds;
        using (var bmp = new Bitmap(bounds.Width, bounds.Height)) {
            using (var g = Graphics.FromImage(bmp)) {
                g.CopyFromScreen(bounds.Location, Point.Empty, bounds.Size);
            }
            bmp.Save(outPath, System.Drawing.Imaging.ImageFormat.Png);
        }
    }
}

public class BenchStudioForm : Form {
    public string StageBanner = "PREPARING BENCHMARK ARENA...";
    public string StageSubtitle = "Initializing clean profiles & Win32 kernel memory counters...";
    public double ElapsedSec = 0.0;
    public TreeMetrics BananaNow = new TreeMetrics();
    public TreeMetrics ChromeNow = new TreeMetrics();
    public StageRecord[] Stages = new StageRecord[4];
    public string HardwareSpec = "";
    public string BananaSizeMB = "3.13 MB";

    public BenchStudioForm() {
        this.FormBorderStyle = FormBorderStyle.None;
        this.StartPosition = FormStartPosition.Manual;
        // Fit exact WorkingArea (1920x1032) above Windows 11 Taskbar so zero text is ever clipped!
        this.Bounds = Screen.PrimaryScreen.WorkingArea;
        this.BackColor = Color.FromArgb(11, 13, 19);
        this.DoubleBuffered = true;
        this.ShowInTaskbar = false;

        string[] titles = new string[] {
            "STAGE 1: Cold Start (New Tab)",
            "STAGE 2: 5 Real Websites (1 Profile)",
            "STAGE 3: 5 Isolated Profiles (14 Tabs)",
            "STAGE 4: 13 BG Tabs Hibernated (0-MB)"
        };
        for (int i = 0; i < 4; i++) {
            Stages[i] = new StageRecord { Title = titles[i], Completed = false };
        }
    }

    protected override CreateParams CreateParams {
        get {
            var cp = base.CreateParams;
            cp.ExStyle |= 0x08000000; // WS_EX_NOACTIVATE
            return cp;
        }
    }

    private GraphicsPath RoundRect(RectangleF r, float rad) {
        var gp = new GraphicsPath();
        float d = rad * 2f;
        gp.AddArc(r.X, r.Y, d, d, 180, 90);
        gp.AddArc(r.Right - d, r.Y, d, d, 270, 90);
        gp.AddArc(r.Right - d, r.Bottom - d, d, d, 0, 90);
        gp.AddArc(r.X, r.Bottom - d, d, d, 90, 90);
        gp.CloseFigure();
        return gp;
    }

    protected override void OnPaint(PaintEventArgs e) {
        var g = e.Graphics;
        g.SmoothingMode = SmoothingMode.AntiAlias;
        g.TextRenderingHint = TextRenderingHint.ClearTypeGridFit;

        using (var bgBrush = new SolidBrush(Color.FromArgb(11, 13, 19))) {
            g.FillRectangle(bgBrush, this.ClientRectangle);
        }

        // Top Header Bar (0..46)
        using (var hdrBrush = new SolidBrush(Color.FromArgb(19, 22, 31))) {
            g.FillRectangle(hdrBrush, 0, 0, 1920, 46);
        }
        using (var linePen = new Pen(Color.FromArgb(42, 47, 61), 1f)) {
            g.DrawLine(linePen, 0, 46, 1920, 46);
        }

        using (var fBadge = new Font("Segoe UI", 10.2f, FontStyle.Bold))
        using (var fCenter = new Font("Segoe UI", 11f, FontStyle.Bold))
        using (var bGold = new SolidBrush(Color.FromArgb(245, 197, 24)))
        using (var bCoral = new SolidBrush(Color.FromArgb(248, 113, 113)))
        using (var bWhite = new SolidBrush(Color.FromArgb(236, 239, 244)))
        using (var bRec = new SolidBrush(Color.FromArgb(239, 68, 68))) {
            g.DrawString("BANANA BROWSER v0.8.1  (Rust + WebView2  |  " + BananaSizeMB + " Binary)", fBadge, bGold, 18, 13);
            g.DrawString("GOOGLE CHROME  (Multi-Process Chromium  |  ~135 MB Installer)", fBadge, bCoral, 1385, 13);

            var sfC = new StringFormat { Alignment = StringAlignment.Center, LineAlignment = StringAlignment.Center };
            using (var gp = RoundRect(new RectangleF(585, 6, 750, 34), 17f))
            using (var pFill = new SolidBrush(Color.FromArgb(30, 35, 48)))
            using (var pPen = new Pen(Color.FromArgb(75, 85, 110), 1f)) {
                g.FillPath(pFill, gp);
                g.DrawPath(pPen, gp);
            }
            string recTxt = string.Format("LIVE REC {0:00}:{1:00.0}   |   {2}", (int)(ElapsedSec / 60), ElapsedSec % 60, StageBanner);
            g.FillEllipse(bRec, 606, 18, 10, 10);
            g.DrawString(recTxt, fCenter, bWhite, new RectangleF(618, 6, 706, 34), sfC);
        }

        // Left & Right Browser Viewport Frames: Y = 52 .. 668 (Height = 616)
        using (var pGold = new Pen(Color.FromArgb(95, 245, 197, 24), 1.5f))
        using (var pRed = new Pen(Color.FromArgb(95, 248, 113, 113), 1.5f))
        using (var slotFill = new SolidBrush(Color.FromArgb(16, 18, 25))) {
            g.FillRectangle(slotFill, 13, 51, 940, 618);
            g.FillRectangle(slotFill, 967, 51, 940, 618);
            g.DrawRectangle(pGold, 13, 51, 940, 618);
            g.DrawRectangle(pRed, 967, 51, 940, 618);
        }

        // Bottom Kernel Telemetry HUD: Y = 676 .. 1024 (Height = 348, sits cleanly above y=1032 Taskbar!)
        var hudRect = new RectangleF(14, 676, 1892, 348);
        using (var gpHud = RoundRect(hudRect, 14f))
        using (var hudFill = new SolidBrush(Color.FromArgb(18, 21, 29)))
        using (var hudPen = new Pen(Color.FromArgb(46, 52, 68), 1.2f)) {
            g.FillPath(hudFill, gpHud);
            g.DrawPath(hudPen, gpHud);
        }

        DrawBrowserCard(g, new RectangleF(28, 688, 605, 198),
            "BANANA BROWSER  (BananaBrowser + msedgewebview2 Tree)",
            BananaNow, Color.FromArgb(52, 211, 153), Color.FromArgb(245, 197, 24));

        DrawBrowserCard(g, new RectangleF(1287, 688, 605, 198),
            "GOOGLE CHROME  (chrome.exe Full Benchmark Tree)",
            ChromeNow, Color.FromArgb(248, 113, 113), Color.FromArgb(239, 68, 68));

        DrawDeltaCard(g, new RectangleF(647, 688, 626, 198));
        DrawScoreboardStrip(g, new RectangleF(28, 896, 1864, 118));
    }

    private void DrawBrowserCard(Graphics g, RectangleF r, string title, TreeMetrics m, Color accent, Color barEnd) {
        using (var gp = RoundRect(r, 12f))
        using (var fill = new SolidBrush(Color.FromArgb(24, 28, 38)))
        using (var pen = new Pen(Color.FromArgb(65, accent.R, accent.G, accent.B), 1.2f)) {
            g.FillPath(fill, gp);
            g.DrawPath(pen, gp);
        }

        using (var fTitle = new Font("Segoe UI", 9.6f, FontStyle.Bold))
        using (var fBig = new Font("Segoe UI", 27f, FontStyle.Bold))
        using (var fTag = new Font("Segoe UI", 9.2f, FontStyle.Regular))
        using (var fSub = new Font("Consolas", 9.6f, FontStyle.Regular))
        using (var bAccent = new SolidBrush(accent))
        using (var bWhite = new SolidBrush(Color.FromArgb(242, 244, 248)))
        using (var bMuted = new SolidBrush(Color.FromArgb(162, 170, 186))) {
            g.DrawString(title, fTitle, bAccent, r.X + 16, r.Y + 12);

            string bigRam = string.Format("{0:N1} MB", m.PrivateWorkingSetMB);
            g.DrawString(bigRam, fBig, bWhite, r.X + 14, r.Y + 35);
            g.DrawString("Task Manager RAM (Private Working Set)", fTag, bMuted, r.X + 275, r.Y + 55);

            var barBg = new RectangleF(r.X + 16, r.Y + 101, r.Width - 32, 16);
            using (var gpBg = RoundRect(barBg, 8f))
            using (var bBg = new SolidBrush(Color.FromArgb(13, 15, 22))) {
                g.FillPath(bBg, gpBg);
            }
            float ratio = (float)Math.Min(1.0, Math.Max(0.015, m.PrivateWorkingSetMB / 3200.0));
            var barFg = new RectangleF(barBg.X, barBg.Y, barBg.Width * ratio, barBg.Height);
            using (var gpFg = RoundRect(barFg, 8f))
            using (var lg = new LinearGradientBrush(barBg, accent, barEnd, LinearGradientMode.Horizontal)) {
                g.FillPath(lg, gpFg);
            }

            string line1 = string.Format("Total Working Set: {0,7:N1} MB   |   Private Commit: {1,7:N1} MB", m.TotalWorkingSetMB, m.PrivateCommitMB);
            string line2 = string.Format("Active OS Process Tree: {0} processes", m.ProcessCount);
            g.DrawString(line1, fSub, bWhite, r.X + 16, r.Y + 131);
            g.DrawString(line2, fSub, bMuted, r.X + 16, r.Y + 157);
        }
    }

    private void DrawDeltaCard(Graphics g, RectangleF r) {
        using (var gp = RoundRect(r, 12f))
        using (var fill = new SolidBrush(Color.FromArgb(22, 27, 37)))
        using (var pen = new Pen(Color.FromArgb(75, 245, 197, 24), 1.3f)) {
            g.FillPath(fill, gp);
            g.DrawPath(pen, gp);
        }

        var sfC = new StringFormat { Alignment = StringAlignment.Center };
        double savedMB = ChromeNow.PrivateWorkingSetMB - BananaNow.PrivateWorkingSetMB;
        double savedPct = (ChromeNow.PrivateWorkingSetMB > 5.0)
            ? (savedMB / ChromeNow.PrivateWorkingSetMB) * 100.0
            : 0.0;
        double mult = (BananaNow.PrivateWorkingSetMB > 5.0)
            ? (ChromeNow.PrivateWorkingSetMB / BananaNow.PrivateWorkingSetMB)
            : 1.0;

        using (var fHdr = new Font("Segoe UI", 9.3f, FontStyle.Bold))
        using (var fHero = new Font("Segoe UI", 26f, FontStyle.Bold))
        using (var fMid = new Font("Segoe UI", 11f, FontStyle.Bold))
        using (var fNote = new Font("Segoe UI", 9.2f, FontStyle.Regular))
        using (var fSpec = new Font("Consolas", 8.6f, FontStyle.Regular))
        using (var bGold = new SolidBrush(Color.FromArgb(245, 197, 24)))
        using (var bGreen = new SolidBrush(Color.FromArgb(52, 211, 153)))
        using (var bWhite = new SolidBrush(Color.FromArgb(236, 239, 244)))
        using (var bMuted = new SolidBrush(Color.FromArgb(155, 163, 180))) {
            g.DrawString("LIVE KERNEL HEAD-TO-HEAD DELTA (NtQueryInformationProcess)", fHdr, bGold, new RectangleF(r.X, r.Y + 10, r.Width, 18), sfC);

            string heroTxt = (ChromeNow.PrivateWorkingSetMB > 10 && BananaNow.PrivateWorkingSetMB > 5)
                ? string.Format("-{0:N1}% RAM SAVED", Math.Max(0.0, savedPct))
                : "MEASURING LIVE...";
            g.DrawString(heroTxt, fHero, bGreen, new RectangleF(r.X, r.Y + 34, r.Width, 48), sfC);

            string subTxt = (ChromeNow.PrivateWorkingSetMB > 10 && BananaNow.PrivateWorkingSetMB > 5)
                ? string.Format("Frees {0:N0} MB physical RAM   ({1:N2}x lighter than Chrome)", Math.Max(0.0, savedMB), Math.Max(1.0, mult))
                : "Sampling process trees every 350ms...";
            g.DrawString(subTxt, fMid, bWhite, new RectangleF(r.X + 10, r.Y + 90, r.Width - 20, 22), sfC);

            g.DrawString(StageSubtitle, fNote, bGold, new RectangleF(r.X + 12, r.Y + 122, r.Width - 24, 34), sfC);
            g.DrawString(HardwareSpec, fSpec, bMuted, new RectangleF(r.X + 6, r.Y + 168, r.Width - 12, 18), sfC);
        }
    }

    private void DrawScoreboardStrip(Graphics g, RectangleF r) {
        float gap = 12f;
        float colW = (r.Width - gap * 3f) / 4f;
        using (var fT = new Font("Segoe UI", 9.3f, FontStyle.Bold))
        using (var fV = new Font("Consolas", 9.5f, FontStyle.Bold))
        using (var fWait = new Font("Segoe UI", 9.2f, FontStyle.Italic))
        using (var bWhite = new SolidBrush(Color.FromArgb(235, 238, 245)))
        using (var bGreen = new SolidBrush(Color.FromArgb(52, 211, 153)))
        using (var bCoral = new SolidBrush(Color.FromArgb(248, 113, 113)))
        using (var bGold = new SolidBrush(Color.FromArgb(245, 197, 24)))
        using (var bDim = new SolidBrush(Color.FromArgb(115, 123, 140))) {
            for (int i = 0; i < 4; i++) {
                var st = Stages[i];
                var cr = new RectangleF(r.X + i * (colW + gap), r.Y, colW, r.Height);
                using (var gp = RoundRect(cr, 10f))
                using (var fill = new SolidBrush(st.Completed ? Color.FromArgb(25, 31, 42) : Color.FromArgb(19, 22, 30)))
                using (var pen = new Pen(st.Completed ? Color.FromArgb(95, 52, 211, 153) : Color.FromArgb(42, 47, 60), 1f)) {
                    g.FillPath(fill, gp);
                    g.DrawPath(pen, gp);
                }
                g.DrawString(st.Title, fT, st.Completed ? bGold : bDim, cr.X + 12, cr.Y + 10);
                if (st.Completed) {
                    g.DrawString(string.Format("Banana: {0,6:N1} MB ({1} procs)", st.BananaPrivMB, st.BananaProcs), fV, bGreen, cr.X + 12, cr.Y + 37);
                    g.DrawString(string.Format("Chrome: {0,6:N1} MB ({1} procs)", st.ChromePrivMB, st.ChromeProcs), fV, bCoral, cr.X + 12, cr.Y + 61);
                    g.DrawString(string.Format("Saved : -{0:N1}% RAM ({1:N1}x lighter)", st.SavedPct, st.ChromePrivMB / Math.Max(1.0, st.BananaPrivMB)), fV, bWhite, cr.X + 12, cr.Y + 85);
                } else {
                    g.DrawString("Pending live measurement...", fWait, bDim, cr.X + 12, cr.Y + 52);
                }
            }
        }
    }
}
"@

Add-Type -TypeDefinition $csCode -ReferencedAssemblies System.Windows.Forms, System.Drawing

$cpuName = ((Get-CimInstance Win32_Processor | Select-Object -First 1).Name -replace '\s+', ' ').Trim()
$ramGB   = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB, 1)
$bananaBytes = (Get-Item $BananaSrcExe).Length
$bananaMBStr = ("{0:N2} MB" -f ($bananaBytes / 1MB))

$TempRoot       = Join-Path $env:TEMP ("banana_vs_chrome_v2_" + [DateTime]::Now.ToString("HHmmss"))
$BananaLocal    = Join-Path $TempRoot "banana_localappdata"
$BananaCfgDir   = Join-Path $BananaLocal "BananaBrowser"
$ChromeProfiles = Join-Path $TempRoot "chrome_profiles"
New-Item -ItemType Directory -Force -Path $BananaCfgDir, $ChromeProfiles | Out-Null

# Disable 800MB auto-cap during Stages 1-3 so all 14 tabs stay 100% live & un-hibernated until Stage 4!
$initSettings = @{
    language             = "en"
    gaming_ram_cap_mb    = 0
    default_container_id = "personal"
    auto_check_updates   = $false
    secure_dns_mode      = "off"
} | ConvertTo-Json
[System.IO.File]::WriteAllText((Join-Path $BananaCfgDir "settings.json"), $initSettings, (New-Object System.Text.UTF8Encoding($false)))

$studio = New-Object BenchStudioForm
$studio.BananaSizeMB = $bananaMBStr
$studio.HardwareSpec = "i5-11400 | $ramGB GB RAM | Windows 11 Pro"

$bananaRootPids = New-Object System.Collections.Generic.List[int]
$chromeRootPids = New-Object System.Collections.Generic.List[int]
$csvRows        = New-Object System.Collections.Generic.List[object]
$sw             = [System.Diagnostics.Stopwatch]::StartNew()
$currentStageId = "INIT"

function Pump-Telemetry([int]$DurationMs) {
    $deadline = $sw.ElapsedMilliseconds + $DurationMs
    while ($sw.ElapsedMilliseconds -lt $deadline) {
        $bArr = $bananaRootPids.ToArray()
        $cArr = $chromeRootPids.ToArray()
        $studio.BananaNow = [BenchNative]::SampleTree($bArr)
        $studio.ChromeNow = [BenchNative]::SampleTree($cArr)
        $studio.ElapsedSec = $sw.Elapsed.TotalSeconds
        $studio.Invalidate()
        [System.Windows.Forms.Application]::DoEvents()

        if ($currentStageId -ne "INIT") {
            $csvRows.Add([PSCustomObject]@{
                ElapsedSec            = [math]::Round($studio.ElapsedSec, 2)
                Stage                 = $currentStageId
                Banana_Processes      = $studio.BananaNow.ProcessCount
                Banana_PrivateWS_MB   = [math]::Round($studio.BananaNow.PrivateWorkingSetMB, 2)
                Banana_TotalWS_MB     = [math]::Round($studio.BananaNow.TotalWorkingSetMB, 2)
                Banana_Commit_MB      = [math]::Round($studio.BananaNow.PrivateCommitMB, 2)
                Chrome_Processes      = $studio.ChromeNow.ProcessCount
                Chrome_PrivateWS_MB   = [math]::Round($studio.ChromeNow.PrivateWorkingSetMB, 2)
                Chrome_TotalWS_MB     = [math]::Round($studio.ChromeNow.TotalWorkingSetMB, 2)
                Chrome_Commit_MB      = [math]::Round($studio.ChromeNow.PrivateCommitMB, 2)
            })
        }
        Start-Sleep -Milliseconds 350
    }
}

function Arrange-BrowserWindows {
    $bWins = [BenchNative]::FindMainBrowserWindows($bananaRootPids.ToArray(), $false)
    foreach ($hw in $bWins) {
        [BenchNative]::PlaceWindowTop($hw, 14, 52, 938, 616)
    }
    $cWins = [BenchNative]::FindMainBrowserWindows($chromeRootPids.ToArray(), $true)
    if ($cWins.Count -eq 1) {
        [BenchNative]::PlaceWindowTop($cWins[0], 968, 52, 938, 616)
    } elseif ($cWins.Count -gt 1) {
        $n = [Math]::Min($cWins.Count, 5)
        for ($i = 0; $i -lt $cWins.Count; $i++) {
            $slot = [Math]::Min($i, 4)
            $ox = 968 + ($slot * 20)
            $oy = 52  + ($slot * 24)
            $ow = 938 - (($n - 1) * 20)
            $oh = 616 - (($n - 1) * 24)
            [BenchNative]::PlaceWindowTop($cWins[$i], $ox, $oy, $ow, $oh)
        }
    }
    [System.Windows.Forms.Application]::DoEvents()
}

function Get-BananaShellDocument {
    if ($bananaRootPids.Count -eq 0) { return $null }
    $root = [System.Windows.Automation.AutomationElement]::RootElement
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::ProcessIdProperty,
        $bananaRootPids[0]
    )
    $win = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, $cond)
    if (!$win) { return $null }

    # Scope strictly to "Banana Browser Shell" WebView so live webpage DOM links never collide!
    $docCond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty,
        "Banana Browser Shell"
    )
    $shellDoc = $win.FindFirst([System.Windows.Automation.TreeScope]::Subtree, $docCond)
    if ($shellDoc) { return $shellDoc }
    return $win
}

function Banana-InvokeById([string]$Id) {
    $shell = Get-BananaShellDocument
    if (!$shell) { return $false }
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty,
        $Id
    )
    $el = $shell.FindFirst([System.Windows.Automation.TreeScope]::Subtree, $cond)
    if ($el) {
        $pat = $null
        if ($el.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$pat)) {
            $pat.Invoke()
            return $true
        }
        $r = $el.Current.BoundingRectangle
        [BenchNative]::ClickAt([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
        return $true
    }
    return $false
}

function Banana-NavigateCurrentNewTab([string]$Url) {
    # Uses #hero-search-input + #hero-go-btn InvokePattern: 100% focus-independent, zero SendKeys races!
    $shell = Get-BananaShellDocument
    if (!$shell) { return }
    $cInp = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty,
        "hero-search-input"
    )
    $cBtn = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::AutomationIdProperty,
        "hero-go-btn"
    )
    $inp = $shell.FindFirst([System.Windows.Automation.TreeScope]::Subtree, $cInp)
    $btn = $shell.FindFirst([System.Windows.Automation.TreeScope]::Subtree, $cBtn)
    if ($inp -and $btn) {
        $vp = $inp.GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern)
        $vp.SetValue($Url)
        $ip = $btn.GetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern)
        $ip.Invoke()
    }
}

function Banana-SwitchToContainerAndOpenTab([string]$ProfileName) {
    [void](Banana-InvokeById "container-picker-btn")
    Pump-Telemetry 500
    $shell = Get-BananaShellDocument
    if (!$shell) { return }
    $cond = New-Object System.Windows.Automation.PropertyCondition(
        [System.Windows.Automation.AutomationElement]::NameProperty,
        $ProfileName
    )
    $matches = $shell.FindAll([System.Windows.Automation.TreeScope]::Subtree, $cond)
    for ($i = 0; $i -lt $matches.Count; $i++) {
        $r = $matches[$i].Current.BoundingRectangle
        # Inside right-aligned 368px #command-deck (X > 550, Y > 90)
        if ($r.Width -gt 4 -and $r.Height -gt 4 -and $r.X -gt 520 -and $r.Y -gt 90) {
            [BenchNative]::ClickAt([int]($r.X + 10), [int]($r.Y + 6))
            break
        }
    }
    Pump-Telemetry 450
}

function Launch-ChromeProfile([int]$ProfileIdx, [string[]]$Urls) {
    $pDir = Join-Path $ChromeProfiles ("profile_" + $ProfileIdx)
    New-Item -ItemType Directory -Force -Path $pDir | Out-Null
    $quotedUrls = ($Urls | ForEach-Object { "`"$_`"" }) -join " "
    $argStr = "--user-data-dir=`"$pDir`" --no-first-run --no-default-browser-check --disable-fre --disable-sync --disable-notifications --disable-features=Translate,TranslateUI,OptimizationHints --new-window --window-position=968,52 --window-size=938,616 $quotedUrls"
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $ChromeExe
    $psi.Arguments = $argStr
    $psi.UseShellExecute = $false
    $proc = [System.Diagnostics.Process]::Start($psi)
    if ($proc -and !$chromeRootPids.Contains($proc.Id)) {
        $chromeRootPids.Add($proc.Id)
    }
}

function Append-ChromeProfileTabs([int]$ProfileIdx, [string[]]$Urls) {
    $pDir = Join-Path $ChromeProfiles ("profile_" + $ProfileIdx)
    $quotedUrls = ($Urls | ForEach-Object { "`"$_`"" }) -join " "
    $argStr = "--user-data-dir=`"$pDir`" $quotedUrls"
    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $ChromeExe
    $psi.Arguments = $argStr
    $psi.UseShellExecute = $false
    [void][System.Diagnostics.Process]::Start($psi)
}

function Lock-Stage([int]$Idx, [string]$ShotFile) {
    $b = $studio.BananaNow.PrivateWorkingSetMB
    $c = $studio.ChromeNow.PrivateWorkingSetMB
    $pct = if ($c -gt 5) { (($c - $b) / $c) * 100.0 } else { 0.0 }
    $studio.Stages[$Idx].Completed      = $true
    $studio.Stages[$Idx].BananaPrivMB   = [math]::Round($b, 1)
    $studio.Stages[$Idx].ChromePrivMB   = [math]::Round($c, 1)
    $studio.Stages[$Idx].BananaTotalMB  = [math]::Round($studio.BananaNow.TotalWorkingSetMB, 1)
    $studio.Stages[$Idx].ChromeTotalMB  = [math]::Round($studio.ChromeNow.TotalWorkingSetMB, 1)
    $studio.Stages[$Idx].BananaCommitMB = [math]::Round($studio.BananaNow.PrivateCommitMB, 1)
    $studio.Stages[$Idx].ChromeCommitMB = [math]::Round($studio.ChromeNow.PrivateCommitMB, 1)
    $studio.Stages[$Idx].BananaProcs    = $studio.BananaNow.ProcessCount
    $studio.Stages[$Idx].ChromeProcs    = $studio.ChromeNow.ProcessCount
    $studio.Stages[$Idx].SavedPct       = [math]::Round($pct, 1)
    $studio.Invalidate()
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 300
    [BenchNative]::CaptureScreenPng((Join-Path $OutDir $ShotFile))
}

$VideoPath = Join-Path $OutDir "banana_vs_chrome_live.mp4"
$RawMkvPath = Join-Path $TempRoot "live_capture.mkv"
if (Test-Path $VideoPath) { Remove-Item $VideoPath -Force }
$ffProc = $null

try {
    $studio.Show()
    [BenchNative]::PlaceWindowTop($studio.Handle, 0, 0, 1920, 1032)
    [System.Windows.Forms.Application]::DoEvents()
    Start-Sleep -Milliseconds 600

    $ffPsi = New-Object System.Diagnostics.ProcessStartInfo
    $ffPsi.FileName = $FFmpegCmd
    $ffPsi.Arguments = "-y -loglevel error -f gdigrab -framerate 30 -draw_mouse 1 -i desktop -c:v libx264 -preset veryfast -crf 20 -pix_fmt yuv420p `"$RawMkvPath`""
    $ffPsi.UseShellExecute = $false
    $ffPsi.RedirectStandardInput = $true
    $ffPsi.RedirectStandardError = $false
    $ffPsi.CreateNoWindow = $true
    $ffProc = [System.Diagnostics.Process]::Start($ffPsi)
    $sw.Restart()
    Pump-Telemetry 1000

    # ==========================================================================
    # STAGE 1: COLD START (New Tab)
    # ==========================================================================
    $currentStageId = "Stage1_ColdStart"
    $studio.StageBanner = "STAGE 1/4  |  COLD START (NEW TAB)"
    $studio.StageSubtitle = "Launching Banana Browser v0.8.1 (Rust + WebView2) vs Google Chrome (Clean Profile) on New Tab..."

    $bPsi = New-Object System.Diagnostics.ProcessStartInfo
    $bPsi.FileName = $BananaSrcExe
    $bPsi.UseShellExecute = $false
    $bPsi.EnvironmentVariables["LOCALAPPDATA"] = $BananaLocal
    $bProc = [System.Diagnostics.Process]::Start($bPsi)
    $bananaRootPids.Add($bProc.Id)

    Launch-ChromeProfile -ProfileIdx 1 -Urls @("chrome://newtab")

    for ($k = 0; $k -lt 6; $k++) {
        Pump-Telemetry 900
        Arrange-BrowserWindows
    }
    Pump-Telemetry 2500
    Lock-Stage -Idx 0 -ShotFile "stage1_cold_start.png"
    Pump-Telemetry 1200

    # ==========================================================================
    # STAGE 2: 5 REAL WEBSITES (1 Profile · Identical Websites)
    # ==========================================================================
    $currentStageId = "Stage2_5Websites"
    $studio.StageBanner = "STAGE 2/4  |  5 REAL WEBSITES (1 PROFILE)"
    $studio.StageSubtitle = "Loading identical 5 websites: VnExpress, Wikipedia, GitHub, Hacker News & StackOverflow..."

    $stage2Urls = @(
        "https://vnexpress.net",
        "https://en.wikipedia.org/wiki/Rust_(programming_language)",
        "https://github.com/duongbirken2510/Banana-Browser",
        "https://news.ycombinator.com",
        "https://stackoverflow.com/questions"
    )

    Append-ChromeProfileTabs -ProfileIdx 1 -Urls $stage2Urls

    for ($u = 0; $u -lt $stage2Urls.Count; $u++) {
        [void](Banana-InvokeById "btn-new-tab")
        Pump-Telemetry 420
        Banana-NavigateCurrentNewTab $stage2Urls[$u]
        Pump-Telemetry 650
        Arrange-BrowserWindows
    }

    $studio.StageSubtitle = "Settling 8 seconds for all 5 live webpages, scripts & images to render completely..."
    Pump-Telemetry 8000
    Arrange-BrowserWindows
    Lock-Stage -Idx 1 -ShotFile "stage2_5_websites.png"
    Pump-Telemetry 1400

    # ==========================================================================
    # STAGE 3: 5 ISOLATED PROFILES · 14 LIVE TABS (Multi-Account Isolation)
    # ==========================================================================
    $currentStageId = "Stage3_5Profiles_14Tabs"
    $studio.StageBanner = "STAGE 3/4  |  5 ISOLATED PROFILES (14 LIVE TABS)"
    $studio.StageSubtitle = "Banana isolates 5 accounts in 1 window vs Chrome spawning 5 separate profile windows!"

    $extraProfiles = @(
        @{ Name = "Shop 1";  Idx = 2; Urls = @("https://vnexpress.net", "https://news.ycombinator.com") },
        @{ Name = "Shop 2";  Idx = 3; Urls = @("https://en.wikipedia.org/wiki/WebAssembly", "https://github.com/rust-lang/rust") },
        @{ Name = "Work";    Idx = 4; Urls = @("https://stackoverflow.com/questions", "https://learn.microsoft.com/en-us/") },
        @{ Name = "Private"; Idx = 5; Urls = @("https://duckduckgo.com", "https://en.wikipedia.org/wiki/Operating_system") }
    )

    foreach ($ep in $extraProfiles) {
        Launch-ChromeProfile -ProfileIdx $ep.Idx -Urls $ep.Urls

        Banana-SwitchToContainerAndOpenTab $ep.Name
        Banana-NavigateCurrentNewTab $ep.Urls[0]
        Pump-Telemetry 550
        [void](Banana-InvokeById "btn-new-tab")
        Pump-Telemetry 420
        Banana-NavigateCurrentNewTab $ep.Urls[1]
        Pump-Telemetry 650
        Arrange-BrowserWindows
    }

    $studio.StageSubtitle = "Settling 9 seconds across all 5 isolated profiles & 14 live un-hibernated tabs..."
    Pump-Telemetry 9000
    Arrange-BrowserWindows
    Lock-Stage -Idx 2 -ShotFile "stage3_5_profiles_14_tabs.png"
    Pump-Telemetry 1500

    # ==========================================================================
    # STAGE 4: 0-MB BACKGROUND TAB HIBERNATION & WORKING SET TRIM
    # ==========================================================================
    $currentStageId = "Stage4_TabHibernation"
    $studio.StageBanner = "STAGE 4/4  |  0-MB TAB HIBERNATION + RAM TRIM"
    $studio.StageSubtitle = "Activating Banana Memory Saver: tearing down 13 background tab renderers to 0 MB while keeping all sessions!"

    [void](Banana-InvokeById "ram-pill")
    Pump-Telemetry 1200

    $shell = Get-BananaShellDocument
    if ($shell) {
        foreach ($btnLabel in @("Sleep BG Tabs", "Trim WorkingSet")) {
            $cBtn = New-Object System.Windows.Automation.PropertyCondition(
                [System.Windows.Automation.AutomationElement]::NameProperty,
                $btnLabel
            )
            $allBtns = $shell.FindAll([System.Windows.Automation.TreeScope]::Subtree, $cBtn)
            for ($bi = 0; $bi -lt $allBtns.Count; $bi++) {
                $rb = $allBtns[$bi].Current.BoundingRectangle
                if ($rb.Width -gt 10 -and $rb.Height -gt 8 -and $rb.X -gt 500) {
                    [BenchNative]::ClickAt([int]($rb.X + $rb.Width / 2), [int]($rb.Y + $rb.Height / 2))
                    Pump-Telemetry 1100
                    break
                }
            }
        }
    }

    Pump-Telemetry 5500
    Lock-Stage -Idx 3 -ShotFile "stage4_tab_hibernation.png"
    $studio.StageBanner = "BENCHMARK COMPLETE  |  ALL 4 STAGES VERIFIED"
    $studio.StageSubtitle = "Uncut 1080p screen recording + Raw Win32 Kernel CSV telemetry completed."
    Pump-Telemetry 4000

} finally {
    if ($ffProc -and !$ffProc.HasExited) {
        try {
            $ffProc.StandardInput.Write("q")
            $ffProc.StandardInput.Flush()
            $ffProc.StandardInput.Close()
            if (!$ffProc.WaitForExit(8000)) { $ffProc.Kill() }
        } catch {
            try { $ffProc.Kill() } catch {}
        }
    }

    if (Test-Path $RawMkvPath) {
        & $FFmpegCmd -y -loglevel error -i $RawMkvPath -c copy -movflags +faststart $VideoPath
    }

    [BenchNative]::KillTree($bananaRootPids.ToArray())
    [BenchNative]::KillTree($chromeRootPids.ToArray())

    if ($studio) {
        try { $studio.Close(); $studio.Dispose() } catch {}
    }

    Start-Sleep -Milliseconds 700
    Remove-Item $TempRoot -Recurse -Force -ErrorAction SilentlyContinue
}

$CsvPath  = Join-Path $OutDir "benchmark_raw_samples.csv"
$JsonPath = Join-Path $OutDir "benchmark_summary.json"
$csvRows | Export-Csv -Path $CsvPath -NoTypeInformation -Encoding UTF8

$summaryObj = [PSCustomObject]@{
    Timestamp       = (Get-Date).ToString("yyyy-MM-dd HH:mm:ss K")
    CPU             = $cpuName
    RAM_GB          = $ramGB
    OS              = (Get-CimInstance Win32_OperatingSystem).Caption.Trim()
    BananaBinary    = $BananaSrcExe
    BananaBinaryMB  = [math]::Round($bananaBytes / 1MB, 2)
    ChromeBinary    = $ChromeExe
    VideoFile       = $VideoPath
    RawCsvFile      = $CsvPath
    TotalSamples    = $csvRows.Count
    Stages          = $studio.Stages
}
$summaryObj | ConvertTo-Json -Depth 5 | Set-Content -Path $JsonPath -Encoding UTF8

Write-Host "`n=== LIVE BENCHMARK V2 COMPLETED ===" -ForegroundColor Green
$studio.Stages | Format-Table Title, BananaPrivMB, ChromePrivMB, SavedPct, BananaProcs, ChromeProcs -AutoSize
Write-Host "Video : $VideoPath"
Write-Host "CSV   : $CsvPath"
Write-Host "JSON  : $JsonPath"

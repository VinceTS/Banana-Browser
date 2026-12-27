"""
Banana Browser v0.8.1 vs Google Chrome — Timestamp-Synced Bilingual Benchmark Narrator
Builds two narrated + subtitled 1080p MP4 editions from the uncut live recording
`docs/benchmarks/banana_vs_chrome_live.mp4` (while keeping the raw video untouched):
  1. docs/benchmarks/banana_vs_chrome_benchmark_vi.mp4 (Vietnamese Technical Breakdown)
  2. docs/benchmarks/banana_vs_chrome_benchmark_en.mp4 (English Technical Breakdown)
Guarantees ZERO audio overlap between consecutive segments and clean non-occluding ASS subtitles.
"""
import math
import os
import shutil
import struct
import subprocess
import wave
from gtts import gTTS

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
BENCH_DIR = os.path.join(ROOT, "docs", "benchmarks")
RAW_VIDEO = os.path.join(BENCH_DIR, "banana_vs_chrome_live.mp4")
WORK_DIR = os.path.join(ROOT, "scripts", ".tmp_bench_audio_v2")
os.makedirs(WORK_DIR, exist_ok=True)

FFMPEG = shutil.which("ffmpeg") or "ffmpeg"
FFPROBE = shutil.which("ffprobe") or "ffprobe"
SAMPLE_RATE = 44100

# Exact stage-lock chimes matched to `benchmark_raw_samples.csv`
CHIME_TIMES = [11.27, 30.47, 67.82, 82.43]

EDITIONS = {
    "vi": {
        "lang": "vi",
        "base_tempo": 1.22,
        "out_mp4": os.path.join(BENCH_DIR, "banana_vs_chrome_benchmark_vi.mp4"),
        "segments": [
            {
                "start": 0.30,
                "max_end": 6.80,
                "tts": "Bài đo thực nghiệm một cú máy trên Windows 11, cộng đủ một trăm phần trăm cây tiến trình con của hai trình duyệt.",
                "sub": "Đo thực nghiệm One-Take trên Windows 11 (i5-11400 · 16GB RAM) — cộng đủ 100% cây tiến trình con.",
            },
            {
                "start": 7.05,
                "max_end": 13.80,
                "tts": "Chặng một khởi động lạnh. Banana chỉ dùng ba mươi sáu phẩy năm mê ga bai ram, nhẹ hơn Chrome bảy phẩy sáu lần.",
                "sub": "Chặng 1 (Cold Start): Banana 36.5 MB (7 tiến trình) vs Chrome 277.4 MB (14 tiến trình) — Nhẹ hơn 7.6 lần (-86.8%).",
            },
            {
                "start": 14.15,
                "max_end": 23.20,
                "tts": "Chặng hai cùng mở năm trang web nặng gồm VnExpress, Wikipedia, GitHub, Hacker News và Stack Overflow với một trăm phần trăm thẻ thức.",
                "sub": "Chặng 2: Cùng mở 5 website nặng (VnExpress, Wikipedia, GitHub, Hacker News, StackOverflow) — 100% tab thức.",
            },
            {
                "start": 23.55,
                "max_end": 33.15,
                "tts": "Chrome dính banner quảng cáo lớn nên sinh năm mươi sáu tiến trình ngốn một phẩy năm ghi ram, còn Banana chặn ngay từ tầng mạng, tiết kiệm bốn trăm bốn mươi ba mê.",
                "sub": "adblock-rust chặn quảng cáo ngay biên mạng COM: Banana 1,069 MB (32 procs) vs Chrome 1,512 MB (56 procs · -29.3%).",
            },
            {
                "start": 33.55,
                "max_end": 46.20,
                "tts": "Chặng ba kiểm thử năm hồ sơ tài khoản độc lập cookie với mười bốn thẻ đang mở sống. Hãy nhìn sang khung bên phải và dưới thanh Taskbar.",
                "sub": "Chặng 3 (Đa tài khoản): Vận hành cùng lúc 5 Hồ sơ độc lập Cookie với 14 tab web sống 100%.",
            },
            {
                "start": 46.80,
                "max_end": 58.60,
                "tts": "Để tách riêng năm tài khoản, Chrome bắt buộc mở năm cửa sổ trình duyệt rời rạc, đẩy tổng tiến trình vọt lên tới hai trăm lẻ hai tiến trình.",
                "sub": "Chrome bắt buộc mở 5 cửa sổ Profile tách rời (5 icon dưới Taskbar), phình lên 202 tiến trình!",
            },
            {
                "start": 59.10,
                "max_end": 71.05,
                "tts": "Ngược lại bên trái, Banana cô lập cả năm hồ sơ ngay trong một cửa sổ duy nhất, chỉ tốn một phẩy tám chín ghi so với ba phẩy chín ghi của Chrome, tiết kiệm hơn hai ghi ram!",
                "sub": "Banana cô lập 5 Hồ sơ trong 1 cửa sổ duy nhất: 1,893.8 MB vs Chrome 3,906.5 MB — Tiết kiệm >2.0 GB RAM (-51.5%)!",
            },
            {
                "start": 71.40,
                "max_end": 79.75,
                "tts": "Chặng bốn bấm ngủ đông thẻ nền. Lập tức sáu mươi tám tiến trình nền được đóng hoàn toàn, giải phóng thực hơn hai phẩy hai ghi bộ nhớ Commit.",
                "sub": "Chặng 4: Bấm Sleep BG Tabs -> Hủy thật 68 tiến trình nền (81 -> 13 procs), giải phóng 2.21 GB Private Commit!",
            },
            {
                "start": 80.05,
                "max_end": 87.45,
                "tts": "Mười ba thẻ nền về không mê nhưng vẫn giữ nguyên năm phiên đăng nhập. Banana chỉ còn tám mươi chín phẩy bốn mê, nhẹ hơn Chrome ba mươi ba lần!",
                "sub": "Kết quả: Banana 89.4 MB (giữ nguyên 14 tab & 5 phiên đăng nhập) vs Chrome 2,968.9 MB — Tiết kiệm 97.0% RAM (33.2x)!",
            },
        ],
    },
    "en": {
        "lang": "en",
        "base_tempo": 1.18,
        "out_mp4": os.path.join(BENCH_DIR, "banana_vs_chrome_benchmark_en.mp4"),
        "segments": [
            {
                "start": 0.30,
                "max_end": 6.80,
                "tts": "This uncut Windows 11 kernel benchmark measures Banana Browser and Chrome across full parent-child process trees.",
                "sub": "Uncut One-Take Windows 11 Kernel Benchmark (i5-11400 · 16GB RAM) — 100% full parent-child process trees.",
            },
            {
                "start": 7.05,
                "max_end": 13.80,
                "tts": "Stage one, cold start: Banana uses just 36.5 megabytes across seven processes, 7.6 times lighter than Chrome.",
                "sub": "Stage 1 (Cold Start): Banana 36.5 MB (7 procs) vs Chrome 277.4 MB (14 procs) — 7.6x lighter (-86.8% RAM).",
            },
            {
                "start": 14.15,
                "max_end": 23.20,
                "tts": "Stage two loads five identical sites—VnExpress, Wikipedia, GitHub, Hacker News, and Stack Overflow—with all tabs awake.",
                "sub": "Stage 2: Loading 5 identical live websites (Hard RAM Cap = Off so 100% of tabs stay fully active).",
            },
            {
                "start": 23.55,
                "max_end": 33.15,
                "tts": "Ad iframes push Chrome to 56 processes and 1.51 gigabytes, while Banana blocks ads at the network boundary, saving 443 megabytes.",
                "sub": "Native adblock-rust drops ad iframes at COM boundary: Banana 1,069 MB (32 procs) vs Chrome 1,512 MB (56 procs · -29.3%).",
            },
            {
                "start": 33.55,
                "max_end": 46.20,
                "tts": "Stage three tests multi-account isolation: five separate cookie profiles running 14 live tabs. Watch the right pane and taskbar.",
                "sub": "Stage 3 (Multi-Account Isolation): 5 isolated cookie profiles running 14 live, un-hibernated tabs.",
            },
            {
                "start": 46.80,
                "max_end": 58.60,
                "tts": "To isolate five accounts, Chrome must spawn five separate browser windows, multiplying overhead up to 202 OS processes.",
                "sub": "Chrome requires 5 separate profile windows (5 taskbar icons), multiplying overhead to 202 OS processes!",
            },
            {
                "start": 59.10,
                "max_end": 71.05,
                "tts": "On the left, Banana isolates all five profiles inside one single window—using 1.89 gigabytes versus Chrome's 3.91, saving over two gigabytes!",
                "sub": "Banana isolates 5 profiles in 1 single window: 1,893.8 MB vs Chrome 3,906.5 MB — Saves >2.0 GB RAM (-51.5%)!",
            },
            {
                "start": 71.40,
                "max_end": 79.75,
                "tts": "Stage four: clicking Sleep Background Tabs tears down 68 background processes and frees 2.21 gigabytes of committed memory.",
                "sub": "Stage 4: 1-Click Sleep BG Tabs tears down 68 processes (81 -> 13) & frees 2.21 GB of Private Commit!",
            },
            {
                "start": 80.05,
                "max_end": 87.45,
                "tts": "Thirteen background tabs drop to zero megabytes with logins intact—bringing Banana to 89.4 megabytes, 33 times lighter than Chrome!",
                "sub": "Final Result: Banana 89.4 MB (all 14 tabs & 5 logins preserved) vs Chrome 2,968.9 MB — 97.0% RAM Saved (33.2x lighter)!",
            },
        ],
    },
}


def get_media_duration(path: str) -> float:
    out = subprocess.check_output(
        [
            FFPROBE,
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            path,
        ],
        text=True,
    ).strip()
    return float(out)


def synth_and_fit_wav(text: str, lang: str, base_tempo: float, max_dur: float, mp3_path: str, out_wav: str) -> float:
    if not (os.path.exists(mp3_path) and os.path.getsize(mp3_path) > 400):
        tts = gTTS(text=text, lang=lang, slow=False)
        tts.save(mp3_path)

    trimmed_wav = out_wav + ".trim.wav"
    # Trim both leading AND trailing dead silence + warm broadcast EQ
    af_trim = (
        f"atempo={base_tempo:.3f},"
        "equalizer=f=175:width_type=o:width=1.2:g=2.2,"
        "silenceremove=start_periods=1:start_silence=0.03:start_threshold=-42dB,"
        "areverse,"
        "silenceremove=start_periods=1:start_silence=0.04:start_threshold=-42dB,"
        "areverse"
    )
    subprocess.check_call(
        [
            FFMPEG,
            "-y",
            "-loglevel",
            "error",
            "-i",
            mp3_path,
            "-af",
            af_trim,
            "-ar",
            str(SAMPLE_RATE),
            "-ac",
            "1",
            trimmed_wav,
        ]
    )
    dur = get_media_duration(trimmed_wav)
    if dur > max_dur and max_dur > 0.5:
        extra_tempo = min(1.45, (dur / max_dur) * 1.03)
        subprocess.check_call(
            [
                FFMPEG,
                "-y",
                "-loglevel",
                "error",
                "-i",
                trimmed_wav,
                "-af",
                f"atempo={extra_tempo:.4f}",
                "-ar",
                str(SAMPLE_RATE),
                "-ac",
                "1",
                out_wav,
            ]
        )
    else:
        shutil.copyfile(trimmed_wav, out_wav)
    return get_media_duration(out_wav)


def read_mono_wav(path: str):
    with wave.open(path, "rb") as wf:
        n = wf.getnframes()
        raw = wf.readframes(n)
        return list(struct.unpack(f"<{n}h", raw))


def build_master_soundtrack(total_dur: float, placed_clips, out_wav: str):
    total_samples = int(total_dur * SAMPLE_RATE) + SAMPLE_RATE
    mix = [0.0] * total_samples

    # 1. Subtle calm technical ambient pad (-27 dB)
    freqs = [110.0, 164.81, 220.0, 277.18]
    for i in range(total_samples):
        t = i / SAMPLE_RATE
        env = 1.0
        if t < 1.2:
            env = t / 1.2
        elif t > total_dur - 1.8:
            env = max(0.0, (total_dur - t) / 1.8)
        pulse = 0.78 + 0.22 * math.sin(2.0 * math.pi * 1.5 * t)
        val = 0.0
        for idx, f in enumerate(freqs):
            val += math.sin(2.0 * math.pi * f * t) * (0.45 / (idx + 1))
        mix[i] += val * pulse * env * 0.030

    # 2. Soft stage-lock confirmation chimes
    for ct in CHIME_TIMES:
        base_idx = int(ct * SAMPLE_RATE)
        chime_len = int(0.55 * SAMPLE_RATE)
        for j in range(chime_len):
            k = base_idx + j
            if 0 <= k < total_samples:
                lt = j / SAMPLE_RATE
                decay = math.exp(-lt * 7.5)
                tone = (
                    0.6 * math.sin(2.0 * math.pi * 880.0 * lt)
                    + 0.4 * math.sin(2.0 * math.pi * 1318.5 * lt)
                )
                mix[k] += tone * decay * 0.11

    # 3. Overlay voiceover clips (strictly non-overlapping)
    fade_n = int(0.015 * SAMPLE_RATE)
    for start_sec, wav_path in placed_clips:
        s_idx = int(start_sec * SAMPLE_RATE)
        pcm = read_mono_wav(wav_path)
        plen = len(pcm)
        for j, sv in enumerate(pcm):
            k = s_idx + j
            if 0 <= k < total_samples:
                gain = 0.94
                if j < fade_n:
                    gain *= j / fade_n
                elif j > plen - fade_n:
                    gain *= (plen - j) / fade_n
                mix[k] += (sv / 32768.0) * gain

    final_n = int(total_dur * SAMPLE_RATE)
    out_bytes = bytearray(final_n * 4)
    for i in range(final_n):
        v = max(-0.97, min(0.97, mix[i]))
        iv = int(v * 32767.0)
        struct.pack_into("<hh", out_bytes, i * 4, iv, iv)

    with wave.open(out_wav, "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        wf.writeframes(out_bytes)


def fmt_ass_time(sec: float) -> str:
    cs = int(round(sec * 100))
    h = cs // 360000
    cs %= 360000
    m = cs // 6000
    cs %= 6000
    s = cs // 100
    c = cs % 100
    return f"{h}:{m:02d}:{s:02d}.{c:02d}"


def write_ass_subtitles(segments_with_end, ass_path: str):
    header = """[Script Info]
Title: Banana Browser vs Google Chrome Live Benchmark
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080
WrapStyle: 0
ScaledBorderAndShadow: yes

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: BenchBar,Segoe UI,22,&H00F8FAFC,&H0000FFFF,&H280B0E16,&H280B0E16,1,0,0,0,100,100,0.2,0,3,10,0,2,40,40,416,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
    lines = [header]
    for seg in segments_with_end:
        st = fmt_ass_time(seg["start"])
        en = fmt_ass_time(seg["actual_end"])
        txt = seg["sub"].replace("\n", " ")
        lines.append(f"Dialogue: 0,{st},{en},BenchBar,,0,0,0,,{txt}")
    with open(ass_path, "w", encoding="utf-8-sig") as f:
        f.write("\n".join(lines) + "\n")


def build_edition(key: str, cfg: dict, video_dur: float):
    print(f"\n=== Building [{key.upper()}] Narrated Benchmark Video ===", flush=True)
    placed_clips = []
    timed_segments = []
    prev_end = 0.0

    for idx, seg in enumerate(cfg["segments"]):
        mp3_path = os.path.join(WORK_DIR, f"{key}_seg_{idx:02d}.mp3")
        wav_path = os.path.join(WORK_DIR, f"{key}_seg_{idx:02d}.wav")

        eff_start = max(seg["start"], prev_end + 0.18)
        slot_budget = seg["max_end"] - eff_start - 0.12
        actual_dur = synth_and_fit_wav(
            seg["tts"], cfg["lang"], cfg["base_tempo"], slot_budget, mp3_path, wav_path
        )
        actual_end = eff_start + actual_dur
        prev_end = actual_end
        print(
            f"  [{key.upper()} #{idx+1}] {eff_start:5.2f}s -> {actual_end:5.2f}s (window_end={seg['max_end']:5.2f}s, dur={actual_dur:4.2f}s, gap_ok={actual_end <= seg['max_end'] + 0.05})",
            flush=True,
        )
        placed_clips.append((eff_start, wav_path))
        timed_segments.append(
            {
                "start": eff_start,
                "actual_end": min(seg["max_end"], actual_end + 0.15),
                "sub": seg["sub"],
            }
        )

    master_wav = os.path.join(WORK_DIR, f"master_{key}.wav")
    build_master_soundtrack(video_dur, placed_clips, master_wav)

    ass_path = os.path.join(WORK_DIR, f"subs_{key}.ass")
    write_ass_subtitles(timed_segments, ass_path)

    ass_ff = ass_path.replace("\\", "/").replace(":", "\\:")
    out_mp4 = cfg["out_mp4"]

    subprocess.check_call(
        [
            FFMPEG,
            "-y",
            "-loglevel",
            "error",
            "-i",
            RAW_VIDEO,
            "-i",
            master_wav,
            "-vf",
            f"ass='{ass_ff}'",
            "-c:v",
            "libx264",
            "-preset",
            "fast",
            "-crf",
            "20",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-b:a",
            "160k",
            "-shortest",
            "-movflags",
            "+faststart",
            out_mp4,
        ]
    )
    size_mb = os.path.getsize(out_mp4) / (1024 * 1024)
    out_dur = get_media_duration(out_mp4)
    print(f"  -> Saved {out_mp4} ({size_mb:.2f} MB, {out_dur:.2f}s)", flush=True)


def main():
    video_dur = get_media_duration(RAW_VIDEO)
    print(f"Raw benchmark video duration: {video_dur:.3f}s", flush=True)
    for key, cfg in EDITIONS.items():
        build_edition(key, cfg, video_dur)


if __name__ == "__main__":
    main()

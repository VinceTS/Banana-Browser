"""
Banana Browser v0.8.1 — Bilingual (Vietnamese & English) Neural Voiceover + 124 BPM Copyright-Safe Groove + SFX Builder
Generates:
  - scripts/.tmp_tiktok/tts/timeline_vi.json + master_vi.wav
  - scripts/.tmp_tiktok/tts/timeline_en.json + master_en.wav
Zero external copyrighted music: 100% procedural 124 BPM modern tech-house groove + crisp whoosh/slam/chime SFX!
"""
import asyncio
import json
import math
import os
import struct
import subprocess
import wave
import edge_tts

ROOT = os.path.abspath(os.path.join(os.path.dirname(__file__), ".."))
TMP_DIR = os.path.join(ROOT, "scripts", ".tmp_tiktok")
TTS_DIR = os.path.join(TMP_DIR, "tts")
os.makedirs(TTS_DIR, exist_ok=True)

SAMPLE_RATE = 44100

SCRIPTS = {
    "vi": {
        "voice": "vi-VN-HoaiMyNeural",
        "rate": "+16%",
        "segments": [
            # Scene 1 (seg 0, 1)
            {
                "scene": 1,
                "tts": "Mở năm cửa sổ Chrome ngốn gần bốn ghi ram, hay tốn tiền thuê trình duyệt nuôi tài khoản mỗi tháng, giờ cho nghỉ việc luôn được rồi!",
                "subtitle": "Mở 5 cửa sổ Chrome ngốn gần 4 GB RAM, hay thuê trình duyệt trả phí mỗi tháng — cho nghỉ việc luôn!",
            },
            {
                "scene": 1,
                "tts": "Trình duyệt máy tính siêu nhẹ viết bằng Rust mang tên Banana Browser vừa ra mắt giao diện Menu dọc chuẩn Chrome cực sang!",
                "subtitle": "Trình duyệt máy tính siêu nhẹ viết bằng Rust — Banana Browser với giao diện Menu dọc chuẩn Chrome cực gọn!",
            },
            # Scene 2 (seg 2, 3)
            {
                "scene": 2,
                "tts": "Mở toàn bộ một trăm phần trăm mã nguồn chuẩn M I T hoàn toàn miễn phí ngay trên GitHub.",
                "subtitle": "Công khai 100% mã nguồn chuẩn MIT hoàn toàn miễn phí ngay trên GitHub.",
            },
            {
                "scene": 2,
                "tts": "Bộ cài độc lập chỉ vỏn vẹn ba mê ga bai, nhẹ hơn năm mươi lần so với trình duyệt truyền thống!",
                "subtitle": "Bộ cài độc lập chỉ vỏn vẹn 3 MB — nhẹ hơn 50 lần trình duyệt truyền thống!",
            },
            # Scene 3 (seg 4, 5, 6)
            {
                "scene": 3,
                "tts": "Bấm một chạm góc phải để mở tới hai mươi bốn Hồ sơ độc lập, mỗi Hồ sơ gắn Cookie và đường truyền Proxy riêng ngay trên một cửa sổ.",
                "subtitle": "Mở tới 24 Hồ sơ độc lập ở Menu dọc góc phải — mỗi Hồ sơ có Cookie và Proxy riêng trên 1 cửa sổ.",
            },
            {
                "scene": 3,
                "tts": "Hỗ trợ đủ H T T P và Sốc năm có mật khẩu, khóa rò rỉ Web R T C và đo tốc độ I P trực tiếp mà không hiện bảng hỏi đăng nhập.",
                "subtitle": "Hỗ trợ đủ HTTP & SOCKS5 có user:pass, khóa rò rỉ WebRTC và đo IP trực tiếp không hiện popup.",
            },
            {
                "scene": 3,
                "tts": "Cách ly hoàn toàn môi trường giữa nhiều gian hàng ngay từ gốc, không lo đụng phiên hay lộ I P chéo.",
                "subtitle": "Cách ly hoàn toàn môi trường giữa nhiều gian hàng ngay từ gốc, không lo lộ IP chéo.",
            },
            # Scene 4 (seg 7, 8)
            {
                "scene": 4,
                "tts": "Khiên lọc tầng mạng Brave adblock-rust nay tích hợp thêm một chạm Secure D N S một chấm một chấm một chấm một và E C H, vượt chặn web tức thì không cần V P N!",
                "subtitle": "Khiên Brave adblock-rust + 1-Click Secure DNS 1.1.1.1 & ECH vượt chặn web tức thì không cần VPN!",
            },
            {
                "scene": 4,
                "tts": "Đi kèm tự bắt link tải video TikTok, YouTube bốn luồng kiểu I D M và dịch song ngữ từng đoạn với phím tắt An A.",
                "subtitle": "Tự bắt link tải video TikTok, YouTube 4 luồng kiểu IDM và dịch song ngữ từng đoạn với Alt + A.",
            },
            # Scene 5 (seg 9, 10)
            {
                "scene": 5,
                "tts": "Khởi động thực tế chỉ bảy mươi mốt phẩy bốn mê ga bai ram, các thẻ nền tự động ngủ đông về đúng không mê ga bai.",
                "subtitle": "Khởi động thực tế chỉ 71.4 MB RAM, các thẻ nền chưa dùng tự ngủ đông về đúng 0 MB.",
            },
            {
                "scene": 5,
                "tts": "Giúp máy luôn mát và mượt vượt trội kể cả khi bạn vừa mở chục tài khoản vừa livestream hay chơi game.",
                "subtitle": "Giúp máy luôn mát và mượt vượt trội kể cả khi mở chục tài khoản, livestream hay chơi game.",
            },
            # Scene 6 (seg 11)
            {
                "scene": 6,
                "tts": "Hỗ trợ mượt mà cả Windows mười, mười một lẫn MacBook chip Apple Silicon và Intel với trang thẻ mới tinh gọn tuyệt đối.",
                "subtitle": "Hỗ trợ đầy đủ cả Windows 10/11 lẫn macOS (Apple Silicon M1–M4 & Intel) với giao diện tinh gọn.",
            },
            # Scene 7 (seg 12, 13)
            {
                "scene": 7,
                "tts": "Không cần cấu hình phức tạp, chỉ cần vào trang dương bơ cần chấm đê ta chấm vê en, mục banana browser.",
                "subtitle": "Không cần cài đặt phức tạp — chỉ cần vào duongbirken.deta.vn/banana-browser,",
            },
            {
                "scene": 7,
                "tts": "Tải một chạm chưa đầy một giây là tự tạo biểu tượng ngoài màn hình, mở ra dùng miễn phí ngay!",
                "subtitle": "tải 1 chạm chưa đầy 1 giây là tự tạo Icon ngoài Desktop, mở ra dùng miễn phí ngay!",
            },
        ],
    },
    "en": {
        "voice": "en-US-AndrewMultilingualNeural",
        "rate": "+12%",
        "segments": [
            # Scene 1 (seg 0, 1)
            {
                "scene": 1,
                "tts": "Burning four gigabytes of RAM across five Chrome windows, or paying thirty dollars a month for multi-account browsers? Consider them retired!",
                "subtitle": "Burning 4 GB RAM across 5 Chrome windows or paying $29/mo for multi-login browsers? Consider them retired!",
            },
            {
                "scene": 1,
                "tts": "Meet Banana Browser — the ultra-lightweight native Rust desktop browser featuring a sleek, clutter-free Chrome popover interface!",
                "subtitle": "Meet Banana Browser — the ultra-light native Rust browser with a sleek Chrome right-popover UI!",
            },
            # Scene 2 (seg 2, 3)
            {
                "scene": 2,
                "tts": "It is one hundred percent open-source under the M I T license, completely free forever right on GitHub.",
                "subtitle": "100% MIT Open Source and free forever on GitHub — zero hidden telemetry, zero paywalls.",
            },
            {
                "scene": 2,
                "tts": "And the standalone installer is just three megabytes — fifty times smaller than traditional Chromium browsers!",
                "subtitle": "Standalone installer is just 3 MB — 50× smaller than traditional bloated browsers!",
            },
            # Scene 3 (seg 4, 5, 6)
            {
                "scene": 3,
                "tts": "Click the top-right profile ring to run up to twenty-four isolated profiles in one window, each with its own cookies and dedicated proxy.",
                "subtitle": "Run up to 24 isolated profiles in one window — each with independent cookies & dedicated Proxy.",
            },
            {
                "scene": 3,
                "tts": "Paste authenticated H T T P or SOCKS5 proxies with zero login popups, full Web R T C leak protection, and a one-click live exit I P tester.",
                "subtitle": "Supports HTTP & SOCKS5 user:pass proxies with zero popups, WebRTC leak guard & 1-click IP tester.",
            },
            {
                "scene": 3,
                "tts": "Every storefront and workspace stays hardware-isolated from the ground up — zero session collisions or cross-account I P leaks.",
                "subtitle": "Every storefront stays isolated from the ground up — zero cookie collisions or cross-account IP leaks.",
            },
            # Scene 4 (seg 7, 8)
            {
                "scene": 4,
                "tts": "Native Brave adblock-rust blocks ads at the network layer, paired with one-click Secure D N S one dot one dot one dot one and T L S E C H to bypass I S P blocks instantly!",
                "subtitle": "Native Brave adblock-rust + 1-Click Secure DNS 1.1.1.1 & ECH bypasses ISP blocks with 0 MB RAM!",
            },
            {
                "scene": 4,
                "tts": "Plus a built-in four-thread video and audio grabber for TikTok and YouTube, and instant inline bilingual translation with Alt A.",
                "subtitle": "Built-in 4-thread TikTok & YouTube media grabber plus instant inline translation with Alt + A.",
            },
            # Scene 5 (seg 9, 10)
            {
                "scene": 5,
                "tts": "Banana Browser cold-starts at just seventy-one point four megabytes of RAM, while idle background tabs hibernate down to zero megabytes.",
                "subtitle": "Cold-starts at just 71.4 MB RAM, while idle background tabs hibernate to 0 MB renderer memory.",
            },
            {
                "scene": 5,
                "tts": "Lock in a Hard Gaming RAM Cap so your PC stays cool and responsive while gaming, coding, or streaming.",
                "subtitle": "Enforce a Hard Gaming RAM Cap so your machine stays cool and fast while gaming or streaming.",
            },
            # Scene 6 (seg 11)
            {
                "scene": 6,
                "tts": "Available natively for both Windows ten and eleven, and macOS Universal on Apple Silicon and Intel Macs.",
                "subtitle": "Runs natively on Windows 10/11 (.EXE) and macOS Universal (Apple Silicon M1–M4 & Intel .DMG).",
            },
            # Scene 7 (seg 12, 13)
            {
                "scene": 7,
                "tts": "Zero complex setup required — visit duongbirken dot deta dot v n slash banana dash browser, or grab it on GitHub.",
                "subtitle": "Zero complex setup — visit duongbirken.deta.vn/banana-browser or GitHub Releases,",
            },
            {
                "scene": 7,
                "tts": "Install in under one second with an automatic Desktop icon, and start browsing faster for free today!",
                "subtitle": "install in under 1 second with an auto Desktop shortcut, and browse faster for free today!",
            },
        ],
    },
}


async def synth_segment(text: str, voice: str, rate: str, mp3_out: str, wav_out: str):
    if os.path.exists(wav_out) and os.path.getsize(wav_out) > 1200:
        return

    for attempt in range(8):
        try:
            if os.path.exists(mp3_out):
                try:
                    os.remove(mp3_out)
                except OSError:
                    pass
            comm = edge_tts.Communicate(text, voice=voice, rate=rate)
            await comm.save(mp3_out)
            if os.path.exists(mp3_out) and os.path.getsize(mp3_out) > 400:
                break
        except Exception as exc:
            last_err = exc
            await asyncio.sleep(2.2 * (attempt + 1))
    else:
        raise RuntimeError(f"TTS failed after retries for '{text[:40]}...': {last_err}")

    # Convert to 44.1kHz mono WAV and trim leading/trailing dead silence cleanly
    subprocess.run(
        [
            "ffmpeg",
            "-y",
            "-i",
            mp3_out,
            "-af",
            "silenceremove=start_periods=1:start_silence=0.03:start_threshold=-45dB,areverse,silenceremove=start_periods=1:start_silence=0.05:start_threshold=-45dB,areverse",
            "-ar",
            str(SAMPLE_RATE),
            "-ac",
            "1",
            "-c:a",
            "pcm_s16le",
            wav_out,
        ],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        check=True,
    )
    await asyncio.sleep(0.9)


def read_wav_mono(path: str):
    with wave.open(path, "rb") as wf:
        n = wf.getnframes()
        raw = wf.readframes(n)
        samples = struct.unpack(f"<{n}h", raw)
        return [s / 32768.0 for s in samples]


def add_sfx_slam(buf_l, buf_r, t_sec: float, gain: float = 0.42):
    start = int(t_sec * SAMPLE_RATE)
    dur = int(0.28 * SAMPLE_RATE)
    for i in range(dur):
        idx = start + i
        if 0 <= idx < len(buf_l):
            t = i / SAMPLE_RATE
            env = math.exp(-t * 16.0)
            # Punchy sub thump + crisp paper stamp transient
            freq = 155.0 * math.exp(-t * 12.0) + 42.0
            noise = (((i * 1103515245 + 12345) & 0x7FFFFFFF) / 2147483647.0 - 0.5) * math.exp(-t * 38.0)
            v = (math.sin(2.0 * math.pi * freq * t) * 0.8 + noise * 0.55) * env * gain
            buf_l[idx] += v
            buf_r[idx] += v


def add_sfx_whoosh(buf_l, buf_r, t_sec: float, gain: float = 0.16):
    start = int(t_sec * SAMPLE_RATE)
    dur = int(0.24 * SAMPLE_RATE)
    state = 0.0
    for i in range(dur):
        idx = start + i
        if 0 <= idx < len(buf_l):
            p = i / dur
            env = math.sin(math.pi * p) ** 1.4
            white = (((i * 1664525 + 1013904223) & 0xFFFFFFFF) / 4294967295.0) - 0.5
            cutoff = 0.06 + 0.24 * math.sin(math.pi * p)
            state += cutoff * (white - state)
            pan = 0.3 + 0.4 * p
            buf_l[idx] += state * env * gain * (1.1 - pan * 0.4)
            buf_r[idx] += state * env * gain * (0.7 + pan * 0.4)


def add_sfx_chime(buf_l, buf_r, t_sec: float, gain: float = 0.20):
    start = int(t_sec * SAMPLE_RATE)
    dur = int(0.45 * SAMPLE_RATE)
    for i in range(dur):
        idx = start + i
        if 0 <= idx < len(buf_l):
            t = i / SAMPLE_RATE
            env = math.exp(-t * 8.5)
            v = (
                math.sin(2.0 * math.pi * 1046.5 * t) * 0.55
                + math.sin(2.0 * math.pi * 1318.5 * t) * 0.35
                + math.sin(2.0 * math.pi * 1567.98 * t) * 0.28
            ) * env * gain
            buf_l[idx] += v * 0.95
            buf_r[idx] += v * 1.05


def render_124bpm_groove(buf_l, buf_r, total_samples: int, duck_env):
    """Crisp, modern 124 BPM copyright-safe tech-house / startup explainer underscore."""
    bpm = 124.0
    beat_sec = 60.0 / bpm
    step_sec = beat_sec / 4.0  # 16th notes
    chord_roots = [110.0, 87.31, 130.81, 98.0]  # Am -> F -> C -> G uplifting progression

    for i in range(total_samples):
        t = i / SAMPLE_RATE
        beat_idx = int(t / beat_sec)
        beat_phase = (t % beat_sec) / beat_sec
        t_in_beat = t % beat_sec

        bar_idx = (beat_idx // 4) % 4
        root = chord_roots[bar_idx]

        # 1. Tight soft kick on every beat
        kick_f = 52.0 + 95.0 * math.exp(-t_in_beat * 28.0)
        kick_env = math.exp(-t_in_beat * 13.0)
        kick = math.sin(2.0 * math.pi * kick_f * t_in_beat) * kick_env * 0.28

        # 2. Crisp closed hi-hat on off-beats (8th notes)
        off_t = (t + beat_sec * 0.5) % beat_sec
        hat_noise = (((i * 22695477 + 1) & 0x7FFFFFFF) / 2147483647.0 - 0.5)
        hat = hat_noise * math.exp(-off_t * 55.0) * 0.08

        # 3. Warm sidechained analog pluck bass on 16th groove
        step_idx = int(t / step_sec) % 16
        t_in_step = t % step_sec
        bass_mult = 1.0 if step_idx in (2, 3, 6, 10, 14) else (2.0 if step_idx in (7, 15) else 0.0)
        bass = 0.0
        if bass_mult > 0.0:
            bf = root * (1.5 if bass_mult > 1.5 else 1.0)
            b_env = math.exp(-t_in_step * 18.0)
            bass = math.tanh(math.sin(2.0 * math.pi * bf * t) * 1.6) * b_env * 0.16

        # 4. Airy stereo chord pad
        sidechain = 0.35 + 0.65 * min(1.0, beat_phase * 2.2)
        pad_l = (
            math.sin(2.0 * math.pi * (root * 2.0) * t)
            + 0.6 * math.sin(2.0 * math.pi * (root * 2.5 if bar_idx != 0 else root * 2.4) * t)
        ) * 0.055 * sidechain
        pad_r = (
            math.sin(2.0 * math.pi * (root * 3.0) * t)
            + 0.6 * math.sin(2.0 * math.pi * (root * 2.003) * t)
        ) * 0.055 * sidechain

        # Fade out cleanly over final 0.8s
        rem = (total_samples - i) / SAMPLE_RATE
        master_fade = min(1.0, rem / 0.8) if rem < 0.8 else 1.0
        bg_gain = (0.30 if duck_env[i] > 0.1 else 0.62) * master_fade

        buf_l[i] += (kick + hat + bass + pad_l) * bg_gain
        buf_r[i] += (kick + hat * 0.9 + bass + pad_r) * bg_gain


async def build_language_edition(lang: str):
    cfg = SCRIPTS[lang]
    segs_cfg = cfg["segments"]
    lang_dir = os.path.join(TTS_DIR, lang)
    os.makedirs(lang_dir, exist_ok=True)

    print(f"[{lang.upper()}] Synthesizing {len(segs_cfg)} neural voiceover segments ({cfg['voice']})...")
    wav_paths = []
    for idx, item in enumerate(segs_cfg):
        mp3_p = os.path.join(lang_dir, f"seg_{idx:02d}.mp3")
        wav_p = os.path.join(lang_dir, f"seg_{idx:02d}.wav")
        await synth_segment(item["tts"], cfg["voice"], cfg["rate"], mp3_p, wav_p)
        print(f"  [{lang.upper()}] seg_{idx:02d} ready ({os.path.getsize(wav_p)} bytes)", flush=True)
        wav_paths.append(wav_p)

    # Assemble exact timeline with crisp 0.16s micro-pauses (0.24s between scenes)
    cursor = 0.22
    timeline_segments = []
    voice_clips = []
    prev_scene = 1
    for idx, (item, wav_p) in enumerate(zip(segs_cfg, wav_paths)):
        samples = read_wav_mono(wav_p)
        dur = len(samples) / SAMPLE_RATE
        if idx > 0:
            cursor += 0.24 if item["scene"] != prev_scene else 0.14
        start_t = round(cursor, 4)
        end_t = round(cursor + dur, 4)
        timeline_segments.append(
            {
                "index": idx,
                "scene": item["scene"],
                "start": start_t,
                "end": end_t,
                "subtitle": item["subtitle"],
            }
        )
        voice_clips.append((start_t, samples))
        cursor = end_t
        prev_scene = item["scene"]

    total_duration = round(cursor + 0.85, 3)

    # Compute scene boundaries seamlessly from first segment start to next scene start
    scenes = []
    for sc_num in range(1, 8):
        sc_segs = [s for s in timeline_segments if s["scene"] == sc_num]
        sc_start = 0.0 if sc_num == 1 else round(sc_segs[0]["start"] - 0.12, 4)
        next_segs = [s for s in timeline_segments if s["scene"] == sc_num + 1]
        sc_end = total_duration if not next_segs else round(next_segs[0]["start"] - 0.12, 4)
        scenes.append({"scene": sc_num, "start": sc_start, "end": sc_end})

    # Stamp slam lands right near the end of segment 0 ("cho nghỉ việc luôn!" / "Consider them retired!")
    t_stamp = round(max(1.2, timeline_segments[0]["end"] - 0.75), 3)

    total_samples = int(total_duration * SAMPLE_RATE) + 1
    buf_l = [0.0] * total_samples
    buf_r = [0.0] * total_samples
    duck_env = [0.0] * total_samples

    # 1. Lay down crystal-clear centered voiceover (+1.22x presence gain with soft-clip protection)
    for start_t, samples in voice_clips:
        base_i = int(start_t * SAMPLE_RATE)
        for j, s in enumerate(samples):
            idx = base_i + j
            if 0 <= idx < total_samples:
                v = s * 1.18
                buf_l[idx] += v
                buf_r[idx] += v
                duck_env[idx] = 1.0

    # Smooth ducking envelope (120ms release)
    hold = 0.0
    decay = math.exp(-1.0 / (0.14 * SAMPLE_RATE))
    for i in range(total_samples):
        if duck_env[i] > hold:
            hold = duck_env[i]
        else:
            hold *= decay
            duck_env[i] = hold

    # 2. Mix 124 BPM copyright-safe groove
    render_124bpm_groove(buf_l, buf_r, total_samples, duck_env)

    # 3. Mix synchronized Motion-Graphics SFX
    add_sfx_slam(buf_l, buf_r, t_stamp, gain=0.44)
    for sc in scenes[1:]:
        add_sfx_whoosh(buf_l, buf_r, sc["start"], gain=0.17)
    # Chimes on Shield/DoH popup (Scene 4 start + 0.45s) & Final 0.25s Install Checkmark (seg 13 start + 0.9s)
    add_sfx_chime(buf_l, buf_r, scenes[3]["start"] + 0.45, gain=0.20)
    add_sfx_chime(buf_l, buf_r, timeline_segments[13]["start"] + 0.90, gain=0.24)

    master_wav = os.path.join(TTS_DIR, f"master_{lang}.wav")
    with wave.open(master_wav, "wb") as wf:
        wf.setnchannels(2)
        wf.setsampwidth(2)
        wf.setframerate(SAMPLE_RATE)
        packed = bytearray(total_samples * 4)
        for i in range(total_samples):
            # Transparent soft limiter
            l_val = int(max(-1.0, min(1.0, math.tanh(buf_l[i] * 0.96))) * 32767.0)
            r_val = int(max(-1.0, min(1.0, math.tanh(buf_r[i] * 0.96))) * 32767.0)
            struct.pack_into("<hh", packed, i * 4, l_val, r_val)
        wf.writeframes(packed)

    timeline_obj = {
        "lang": lang,
        "total_duration": total_duration,
        "t_stamp": t_stamp,
        "master_audio": master_wav,
        "scenes": scenes,
        "segments": timeline_segments,
    }
    timeline_json = os.path.join(TTS_DIR, f"timeline_{lang}.json")
    with open(timeline_json, "w", encoding="utf-8") as f:
        json.dump(timeline_obj, f, ensure_ascii=False, indent=2)

    print(f"[{lang.upper()}] Done! Duration={total_duration:.2f}s -> {timeline_json}")


async def main():
    await build_language_edition("vi")
    await build_language_edition("en")


if __name__ == "__main__":
    asyncio.run(main())

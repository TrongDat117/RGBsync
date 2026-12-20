"""
Bo dieu khien trung tam RGBsync: cau hinh, che do den, vong cap nhat LED, cam bien.

Che do (cfg["mode"]):
  effect  - hieu ung phan cung cua chip (tinh, tho, nhay, doi mau, song). Chip tu chay, app khong ton CPU.
  direct  - app tu ve tung LED tren cong ARGB (cau vong, tho, mau tung cong...) ~20 khung/giay.
  temp    - mau doi theo nhiet do CPU/GPU (lanh -> nong).
  off     - tat den.
"""

import colorsys
import copy
import json
import math
import os
import sys
import threading
import time

import fusion2 as F
from sensors import SensorHub

APP_NAME = "RGBsync"
CFG_DIR = os.path.join(os.environ.get("APPDATA") or os.path.expanduser("~"), APP_NAME)
CFG_PATH = os.path.join(CFG_DIR, "config.json")
LOG_PATH = os.path.join(CFG_DIR, "rgbsync.log")

DEFAULT_CFG = {
    "mode": "effect",
    "brightness": 100,
    "effect": {"type": "static", "color": "#00A2FF", "speed": 5},
    "direct": {
        "anim": "rainbow",          # solid | rainbow | breathe | gradient | spectrum
        "color": "#00A2FF",
        "color2": "#FF2E63",
        "speed": 5,
        "rgb12v": "#00A2FF",
        "headers": {
            "d1": {"name": "D_LED1", "count": 30, "on": True, "color": ""},
            "d2": {"name": "D_LED2", "count": 30, "on": True, "color": ""},
            "d3": {"name": "D_LED3", "count": 30, "on": True, "color": ""},
            "d4": {"name": "D_LED4", "count": 30, "on": True, "color": ""},
        },
    },
    "ram": {"on": True},
    "gpu": {"on": True},
    "temp": {"source": "gpu", "low": 40, "high": 80, "cold": "#00A2FF", "hot": "#FF2000"},
    "close_to_tray": True,
    "ui_theme": "dark",
}


def hex2rgb(h, default=(255, 255, 255)):
    try:
        h = h.strip().lstrip("#")
        return tuple(int(h[i:i + 2], 16) for i in (0, 2, 4))
    except Exception:
        return default


def lerp(a, b, t):
    return tuple(int(round(a[i] + (b[i] - a[i]) * t)) for i in range(3))


def scale(c, k):
    return tuple(max(0, min(255, int(v * k))) for v in c)


def _merge(base, over):
    out = copy.deepcopy(base)
    for k, v in (over or {}).items():
        if isinstance(v, dict) and isinstance(out.get(k), dict):
            out[k] = _merge(out[k], v)
        else:
            out[k] = v
    return out


class Controller:
    def __init__(self):
        os.makedirs(CFG_DIR, exist_ok=True)
        self.cfg = self._load()
        self.dev = F.Fusion2()
        self.sensors = SensorHub()
        self.status = "Chưa kết nối"
        self.error = ""
        self.lock = threading.RLock()
        self._stop = threading.Event()
        self._dirty = threading.Event()
        self._thread = None
        self._last_12v = None
        self._last_12v_t = 0
        self._temp_val = None
        self.fps = 0.0
        self.admin = False
        self.on_tray_refresh = None
        # LED RAM (ENE qua SMBus) - luong rieng vi SMBus cham
        self.ram = None
        self.ram_devices = []
        self.ram_status = "Đang dò…"
        self._ram_dirty = threading.Event()
        self._ram_thread = None
        # LED card do hoa (Gigabyte RTX 50, I2C 0x75 qua NVAPI)
        self.gpu_status = "Đang tắt"
        self._gpu_dirty = threading.Event()
        self._gpu_thread = None

    # ---------------------------------------------------------- cau hinh --
    def _load(self):
        try:
            with open(CFG_PATH, encoding="utf-8") as f:
                return _merge(DEFAULT_CFG, json.load(f))
        except Exception:
            return copy.deepcopy(DEFAULT_CFG)

    def save(self):
        tmp = CFG_PATH + ".tmp"
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(self.cfg, f, ensure_ascii=False, indent=2)
        os.replace(tmp, CFG_PATH)

    def log(self, msg):
        try:
            with open(LOG_PATH, "a", encoding="utf-8") as f:
                f.write(time.strftime("%Y-%m-%d %H:%M:%S ") + str(msg) + "\n")
        except Exception:
            pass

    # ------------------------------------------------------------ vong lap --
    def start(self):
        self.sensors.start()
        t = threading.Timer(8, lambda: self.log(
            f"Admin={self.admin} cảm biến: {self.sensors.snapshot()} lhm_err={self.sensors.lhm and self.sensors.lhm.err}"))
        t.daemon = True
        t.start()
        self._thread = threading.Thread(target=self._run, daemon=True, name="LedLoop")
        self._thread.start()
        self._ram_thread = threading.Thread(target=self._ram_run, daemon=True, name="RamLed")
        self._ram_thread.start()
        self._gpu_thread = threading.Thread(target=self._gpu_run, daemon=True, name="GpuLed")
        self._gpu_thread.start()

    def shutdown(self):
        self._stop.set()
        self._dirty.set()
        self._ram_dirty.set()
        self._gpu_dirty.set()
        for th in (self._thread, self._ram_thread, self._gpu_thread):
            if th:
                th.join(3)
        self.sensors.stop()
        self.dev.close()

    def update(self, patch):
        """Giao dien gui thay doi cau hinh -> luu + ap dung."""
        with self.lock:
            self.cfg = _merge(self.cfg, patch)
            self.save()
        self._dirty.set()
        self._ram_dirty.set()
        self._gpu_dirty.set()
        if self.on_tray_refresh:
            try:
                self.on_tray_refresh()
            except Exception:
                pass
        return self.cfg

    def set_mode(self, mode):
        return self.update({"mode": mode})

    def _ensure_open(self):
        if self.dev.is_open:
            return True
        try:
            self.dev.open()
            self.status = "Đã kết nối"
            self.error = ""
            self.log(f"Kết nối {self.dev.info}")
            # dong bo ten cong co that tu chip
            return True
        except Exception as e:
            self.dev.close()
            self.status = "Chưa kết nối"
            self.error = str(e)
            return False

    def _run(self):
        applied_sig = None
        frame_t = []
        while not self._stop.is_set():
            if not self._ensure_open():
                self._stop.wait(3)
                continue
            with self.lock:
                cfg = copy.deepcopy(self.cfg)
            mode = cfg.get("mode", "effect")
            if mode == "effect" and cfg["effect"].get("type") == "wave":
                # Chip IT5711 tren main khong chay hieu ung song (den tat) -> app tu ve cau vong chay.
                dc = cfg["direct"]
                dc["anim"] = "rainbow"
                dc["speed"] = max(1, min(10, int(cfg["effect"].get("speed", 5)) + 1))
                for hc in dc["headers"].values():
                    hc["on"], hc["color"] = True, ""
                mode = "direct"
            try:
                if mode in ("effect", "off"):
                    sig = json.dumps([mode, cfg["effect"], cfg["brightness"]], sort_keys=True)
                    if sig != applied_sig:
                        self._apply_effect(cfg, off=(mode == "off"))
                        applied_sig = sig
                    self.fps = 0.0
                    self._dirty.wait(2.0)
                    self._dirty.clear()
                    continue
                applied_sig = None
                t0 = time.time()
                if mode == "temp":
                    self._frame_temp(cfg)
                    wait = 0.25
                else:
                    self._frame_direct(cfg, t0)
                    wait = 0.05 if cfg["direct"]["anim"] != "solid" else 0.5
                frame_t.append(t0)
                frame_t = [x for x in frame_t if t0 - x < 2.0]
                self.fps = round(len(frame_t) / 2.0, 1)
                self._dirty.wait(max(0.0, wait - (time.time() - t0)))
                self._dirty.clear()
            except Exception as e:
                self.error = f"Lỗi gửi lệnh LED: {e}"
                self.log(self.error)
                self.dev.close()
                applied_sig = None
                self._stop.wait(2)

    # ------------------------------------------------------- hieu ung chip --
    def _apply_effect(self, cfg, off=False):
        d = self.dev
        d.set_strip_direct(False)
        if off:
            d.set_effect(F.EFFECT_STATIC, (0, 0, 0), brightness=0)
        else:
            e = cfg["effect"]
            d.set_effect(F.EFFECTS.get(e.get("type"), F.EFFECT_STATIC), hex2rgb(e.get("color")),
                         speed=9 - int(e.get("speed", 5)),
                         brightness=int(cfg["brightness"] * 255 / 100))
        d.apply()
        self._last_12v = None

    # ------------------------------------------------------ ve tung LED ----
    def _headers(self, cfg):
        out = []
        for hid_, name, hdr, _mask, idx in self.dev.argb_headers():
            hc = cfg["direct"]["headers"].get(hid_, {})
            out.append((hid_, hdr, idx, max(1, min(300, int(hc.get("count", 30)))), hc))
        return out

    def _prepare_direct(self, cfg):
        d = self.dev
        d.set_strip_direct(True)
        counts = [30] * 6
        for hid_, _hdr, idx, n, _hc in self._headers(cfg):
            counts[idx] = n
        d.set_led_counts(counts)

    def _set_12v(self, color):
        now = time.time()
        if color == self._last_12v or now - self._last_12v_t < 0.2:
            return
        self._last_12v, self._last_12v_t = color, now
        self.dev.set_effect(F.EFFECT_STATIC, color, brightness=255)
        self.dev.apply()

    def _frame_direct(self, cfg, t):
        self._prepare_direct(cfg)
        dc = cfg["direct"]
        k = cfg["brightness"] / 100.0
        anim = dc.get("anim", "solid")
        speed = max(1, min(10, int(dc.get("speed", 5))))
        c1, c2 = hex2rgb(dc.get("color")), hex2rgb(dc.get("color2"))
        ph = t * speed / 10.0
        for hid_, hdr, idx, n, hc in self._headers(cfg):
            if not hc.get("on", True):
                cols = [(0, 0, 0)] * n
            elif hc.get("color") and anim == "solid":
                cols = [scale(hex2rgb(hc["color"]), k)] * n
            elif anim == "rainbow":
                cols = [scale(tuple(int(v * 255) for v in colorsys.hsv_to_rgb((i / n + ph * 0.5) % 1, 1, 1)), k)
                        for i in range(n)]
            elif anim == "spectrum":
                c = tuple(int(v * 255) for v in colorsys.hsv_to_rgb((ph * 0.15) % 1, 1, 1))
                cols = [scale(c, k)] * n
            elif anim == "breathe":
                b = 0.08 + 0.92 * (0.5 - 0.5 * math.cos(ph * 2.0))
                cols = [scale(c1, k * b)] * n
            elif anim == "gradient":
                cols = [scale(lerp(c1, c2, 0.5 - 0.5 * math.cos(2 * math.pi * (i / n) + ph * 2)), k)
                        for i in range(n)]
            else:
                cols = [scale(c1, k)] * n
            self.dev.send_strip(hdr, idx, cols)
        # cong 12V RGB (khong dieu khien tung LED) -> mau chung
        if anim == "rainbow" or anim == "spectrum":
            c = tuple(int(v * 255) for v in colorsys.hsv_to_rgb((ph * 0.15) % 1, 1, 1))
        elif anim == "breathe":
            c = scale(c1, 0.08 + 0.92 * (0.5 - 0.5 * math.cos(ph * 2.0)))
        else:
            c = hex2rgb(dc.get("rgb12v") or dc.get("color"))
        self._set_12v(scale(c, k))

    # ---------------------------------------------------- theo nhiet do ----
    def temp_value(self, cfg=None):
        cfg = cfg or self.cfg
        s = self.sensors.snapshot()
        src = cfg["temp"].get("source", "cpu")
        if src == "max":
            vals = [v for v in (s.get("cpu_temp"), s.get("gpu_temp")) if v is not None]
            return max(vals) if vals else None
        return s.get("cpu_temp" if src == "cpu" else "gpu_temp")

    def temp_color(self, v, cfg=None):
        tc = (cfg or self.cfg)["temp"]
        lo, hi = float(tc.get("low", 40)), float(tc.get("high", 80))
        t = 0.0 if v is None else max(0.0, min(1.0, (v - lo) / max(1.0, hi - lo)))
        return lerp(hex2rgb(tc.get("cold")), hex2rgb(tc.get("hot")), t)

    def _frame_temp(self, cfg):
        self._prepare_direct(cfg)
        v = self.temp_value(cfg)
        if v is not None:
            # lam muot de mau chuyen dan, khong giat
            self._temp_val = v if self._temp_val is None else self._temp_val + (v - self._temp_val) * 0.25
        c = scale(self.temp_color(self._temp_val, cfg), cfg["brightness"] / 100.0)
        for hid_, hdr, idx, n, hc in self._headers(cfg):
            self.dev.send_strip(hdr, idx, [c if hc.get("on", True) else (0, 0, 0)] * n)
        self._set_12v(c)

    # ------------------------------------------------------------ LED RAM --
    def ram_target(self, cfg):
        """Chon hieu ung co san cua chip ENE gan nhat voi che do hien tai -> (mode, mau, toc do 0..4)."""
        import ene_ram as E
        if not cfg.get("ram", {}).get("on", True) or cfg["mode"] == "off":
            return (E.MODE_OFF, (0, 0, 0), 2)
        k = cfg["brightness"] / 100.0
        if cfg["mode"] == "effect":
            e = cfg["effect"]
            m = {"static": E.MODE_STATIC, "pulse": E.MODE_BREATHING, "blink": E.MODE_FLASHING,
                 "cycle": E.MODE_SPECTRUM, "wave": E.MODE_RAINBOW}.get(e.get("type"), E.MODE_STATIC)
            sp = 4 - round(int(e.get("speed", 5)) * 4 / 9)
            return (m, scale(hex2rgb(e.get("color")), k), sp)
        if cfg["mode"] == "temp":
            c = scale(self.temp_color(self._temp_val, cfg), k)
            return (E.MODE_STATIC, tuple(v // 8 * 8 for v in c), 2)   # lam tron de khong ghi lien tuc
        d = cfg["direct"]
        m = {"rainbow": E.MODE_RAINBOW, "spectrum": E.MODE_SPECTRUM,
             "breathe": E.MODE_BREATHING}.get(d.get("anim"), E.MODE_STATIC)
        sp = 4 - round((int(d.get("speed", 5)) - 1) * 4 / 9)
        return (m, scale(hex2rgb(d.get("color")), k), sp)

    def _ram_run(self):
        import ene_ram as E
        self.sensors.ready.wait()
        # khong dung toi SMBus RAM (ke ca do/remap) khi nguoi dung chua bat LED RAM
        self.ram_status = "Đang tắt"
        while not self._stop.is_set() and not self.cfg.get("ram", {}).get("on", False):
            self._ram_dirty.wait(1.0)
            self._ram_dirty.clear()
        if self._stop.is_set():
            return
        self.ram_status = "Đang dò…"
        if not (self.sensors.lhm and self.sensors.lhm.ok):
            self.ram_status = "Cần thư viện LHM + quyền Admin"
            return
        try:
            self.ram = E.EneRam(log=self.log)
            self.ram_devices = self.ram.detect()
            self.ram_status = f"{len(self.ram_devices)} thanh" if self.ram_devices else "Không thấy LED RAM"
            self.log(f"RAM ENE: {self.ram_devices}")
        except Exception as e:
            self.ram_status = f"Lỗi dò RAM: {e}"
            self.log(self.ram_status)
            return
        applied = None
        last_t = 0
        while not self._stop.is_set() and self.ram.devices:
            with self.lock:
                cfg = copy.deepcopy(self.cfg)
            tgt = self.ram_target(cfg)
            now = time.time()
            # che do nhiet do: doi mau toi da 1 lan/2 giay (SMBus cham)
            if tgt != applied and (cfg["mode"] != "temp" or now - last_t > 2.0):
                try:
                    for dv in self.ram.devices:
                        dv.set_effect(*tgt)
                    applied, last_t = tgt, now
                except Exception as e:
                    self.log(f"Lỗi ghi LED RAM: {e}")
            self._ram_dirty.wait(1.0)
            self._ram_dirty.clear()

    # ----------------------------------------------------------- LED card --
    def gpu_target(self, cfg):
        """Hieu ung co san cua card gan nhat voi che do hien tai -> (mode, mau, toc do 1..6, do sang 1..10)."""
        import gpu_led as G
        if not cfg.get("gpu", {}).get("on", True) or cfg["mode"] == "off":
            return (G.MODE_STATIC, (0, 0, 0), 3, 10)   # tat = mau den (khong dung mode 0)
        br = max(1, round(cfg["brightness"] / 10))
        if cfg["mode"] == "effect":
            e = cfg["effect"]
            # card AORUS 5060: chua kiem tra mode song (0x06) -> dung chuyen mau cho Song
            m = {"static": G.MODE_STATIC, "pulse": G.MODE_BREATHING, "blink": G.MODE_FLASHING,
                 "cycle": G.MODE_CYCLE, "wave": G.MODE_CYCLE}.get(e.get("type"), G.MODE_STATIC)
            sp = 1 + round(int(e.get("speed", 5)) * 5 / 9)
            return (m, hex2rgb(e.get("color")), sp, br)
        if cfg["mode"] == "temp":
            c = self.temp_color(self._temp_val, cfg)
            return (G.MODE_STATIC, tuple(v // 8 * 8 for v in c), 3, br)
        d = cfg["direct"]
        m = {"rainbow": G.MODE_CYCLE, "spectrum": G.MODE_CYCLE,
             "breathe": G.MODE_BREATHING}.get(d.get("anim"), G.MODE_STATIC)
        sp = 1 + round((int(d.get("speed", 5)) - 1) * 5 / 9)
        return (m, hex2rgb(d.get("color")), sp, br)

    def _gpu_run(self):
        import gpu_led as G
        while not self._stop.is_set() and not self.cfg.get("gpu", {}).get("on", True):
            self._gpu_dirty.wait(1.0)
            self._gpu_dirty.clear()
        if self._stop.is_set():
            return
        try:
            self.gpu = G.GpuLed()
            name = self.gpu.open()
            self.gpu_status = name
            self.log(f"LED card: {name}")
        except Exception as e:
            self.gpu_status = f"Lỗi: {e}"
            self.log(f"LED card lỗi: {e}")
            return
        applied, last_t = None, 0
        while not self._stop.is_set():
            with self.lock:
                cfg = copy.deepcopy(self.cfg)
            tgt = self.gpu_target(cfg)
            now = time.time()
            if tgt != applied and (cfg["mode"] != "temp" or now - last_t > 1.0):
                try:
                    m, c, sp, br = tgt
                    self.gpu.set_all(m, c, sp, br)
                    applied, last_t = tgt, now
                    self.gpu_status = self.gpu.name
                except Exception as e:
                    self.gpu_status = f"Lỗi ghi: {e}"
                    self.log(f"Lỗi ghi LED card: {e}")
            self._gpu_dirty.wait(1.0)
            self._gpu_dirty.clear()

    # ------------------------------------------------------ cho giao dien --
    def save_to_board(self):
        """Luu hieu ung hien tai vao chip -> giu den ca khi tat app/khoi dong lai."""
        if self.cfg.get("mode") not in ("effect", "off"):
            raise RuntimeError("Chỉ lưu được ở chế độ Hiệu ứng (chip tự chạy).")
        if not self._ensure_open():
            raise RuntimeError(self.error)
        self.dev.save_to_flash()
        self.log("Lưu hiệu ứng vào bo mạch.")

    def state(self):
        s = self.sensors.snapshot()
        tv = self.temp_value()
        return {
            "status": self.status,
            "error": self.error,
            "connected": self.dev.is_open,
            "device": self.dev.info,
            "sensors": s,
            "cpu_temp_src": s.get("cpu_temp_src") or ("lhm" if "cpu_temp" in s else "none"),
            "admin": self.admin,
            "gpu": {"status": self.gpu_status},
            "ram": {"status": self.ram_status,
                    "devices": [{"addr": f"0x{a:02X}", "name": n, "leds": c} for a, n, c in self.ram_devices]},
            "lhm_err": self.sensors.lhm.err if self.sensors.lhm else "",
            "fps": self.fps,
            "temp_now": tv,
            "temp_color": "#%02X%02X%02X" % self.temp_color(tv),
        }

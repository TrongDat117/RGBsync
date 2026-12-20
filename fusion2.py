"""
Driver LED main Gigabyte RGB Fusion 2 qua USB (ITE IT5711 / IT5702, VID 048D).

Giao thuc theo OpenRGB (Controllers/GigabyteRGBFusion2USBController):
  - moi goi = HID feature report 64 byte, report id 0xCC, gui vao collection usage page 0xFF89 / usage 0xCC
  - 0x60: doc thong tin chip (IT8297Report), 0x61: doc hieu chinh D_LED3..6 (chi IT5711)
  - 0x20..0x27, 0x90..0x92: goi hieu ung (PktEffect) cho tung "khe" LED; 0x28: ap dung
  - 0x32: mat na tat hieu ung co san cua day ARGB (de day ARGB nhan mau tung LED)
  - 0x34: so LED tren moi cong ARGB; 0x58/0x59/0x62/0x63/0x64/0x65: mau tung LED (PktRGB)
  - 0x5E: luu trang thai den vao bo nho chip (giu khi tat app / khoi dong lai)
"""

import struct
import threading
import time

VID = 0x048D
PIDS = (0x5711, 0x5702, 0x8297)
REPORT_ID = 0xCC
PKT = 64

# Loai hieu ung (effect_type)
EFFECT_NONE = 0
EFFECT_STATIC = 1
EFFECT_PULSE = 2
EFFECT_BLINK = 3
EFFECT_CYCLE = 4
EFFECT_WAVE = 6
EFFECT_RANDOM = 8

EFFECTS = {
    "static": EFFECT_STATIC,
    "pulse": EFFECT_PULSE,
    "blink": EFFECT_BLINK,
    "cycle": EFFECT_CYCLE,
    "wave": EFFECT_WAVE,
    "off": EFFECT_NONE,
}

# Cong ARGB: header goi mau tung LED, bit mat na 0x32, truong hieu chinh thu tu mau
ARGB_HEADERS = [
    # id,    ten hien thi, header, bit 0x32, chi so dled
    ("d1", "D_LED1", 0x58, 0x01, 0),
    ("d2", "D_LED2", 0x59, 0x02, 1),
    ("d3", "D_LED3", 0x62, 0x08, 2),
    ("d4", "D_LED4", 0x63, 0x10, 3),
]
STRIP_MASK_ALL = 0x01 | 0x02 | 0x08 | 0x10 | 0x20 | 0x40


class Fusion2Error(RuntimeError):
    pass


def _byteorder(cal):
    """Gia tri hieu chinh -> vi tri (r, g, b) trong 3 byte. 0 = khong co cong / chua hieu chinh."""
    r, g, b = (cal >> 16) & 0xFF, (cal >> 8) & 0xFF, cal & 0xFF
    if sorted((r, g, b)) != [0, 1, 2]:
        return None
    return r, g, b


def find_device_path():
    import hid
    for pid in PIDS:
        for d in hid.enumerate(VID, pid):
            if d.get("usage_page") == 0xFF89 and d.get("usage") == 0xCC:
                return d["path"], pid
    return None, None


class Fusion2:
    def __init__(self):
        self.dev = None
        self.pid = None
        self.info = {}
        self.dled = [None] * 6          # thu tu mau tung cong ARGB (r,g,b vi tri) hoac None
        self.strip_mask = None          # gia tri 0x32 da gui
        self.led_counts = None          # gia tri 0x34 da gui
        self.lock = threading.RLock()

    # ------------------------------------------------------------ ket noi --
    def open(self):
        import hid
        path, pid = find_device_path()
        if not path:
            raise Fusion2Error("Không tìm thấy bộ điều khiển RGB Fusion 2 (ITE 048D:5711).")
        dev = hid.device()
        dev.open_path(path)
        self.dev, self.pid = dev, pid
        self.strip_mask = None
        self.led_counts = None
        self._read_info()
        self._cmd(0x31, 0)          # tat che do nhay theo nhac
        return self.info

    def close(self):
        with self.lock:
            if self.dev:
                try:
                    self.dev.close()
                except Exception:
                    pass
            self.dev = None

    @property
    def is_open(self):
        return self.dev is not None

    def _send(self, buf):
        if len(buf) < PKT:
            buf = bytes(buf) + bytes(PKT - len(buf))
        with self.lock:
            if not self.dev:
                raise Fusion2Error("Chưa kết nối bộ điều khiển.")
            n = self.dev.send_feature_report(bytes(buf[:PKT]))
        if n != PKT:
            raise Fusion2Error(f"Gửi lệnh LED lỗi ({n}).")

    def _cmd(self, a, b=0, c=0):
        self._send(bytes([REPORT_ID, a, b, c]))

    def _query(self, cmd):
        with self.lock:
            self._cmd(cmd, 0)
            return bytes(self.dev.get_feature_report(REPORT_ID, PKT))

    def _read_info(self):
        r = self._query(0x60)
        f = struct.unpack_from("<BBBBIBBBB28sIIIIII", r)
        name = f[9].split(b"\0")[0].decode("ascii", "replace")
        cal = [f[11], f[12], 0, 0, 0, 0]
        if self.pid == 0x5711:
            c = self._query(0x61)
            cal[2:6] = struct.unpack_from("<IIII", c, 4)
        self.dled = [_byteorder(x) for x in cal]
        self.info = {
            "pid": f"{self.pid:04X}",
            "product": name,
            "device_num": f[2],
            "fw": f"{f[4]:08X}",
            "rgb_cali": f"{f[13]:08X}",
            "chip_id": f"{f[14]:08X}",
            "headers": [
                {"id": hid_, "name": nm, "present": self.dled[i] is not None}
                for hid_, nm, _h, _m, i in ARGB_HEADERS
            ],
        }

    def argb_headers(self):
        return [(hid_, nm, h, m, i) for hid_, nm, h, m, i in ARGB_HEADERS if self.dled[i] is not None]

    # ----------------------------------------------------------- hieu ung --
    def set_effect(self, effect, color=(255, 0, 0), speed=5, brightness=255, led=-1):
        """Hieu ung phan cung. led=-1: moi khe (ca 12V RGB va cong ARGB neu bat hieu ung co san)."""
        if led == -1:
            # Goi rieng cho tung khe nhu OpenRGB: 1 goi header 0x20 + mat na chi ghi khe 0,
            # cac khe ARGB (D_LED) giu hieu ung cu (vd den) -> main khong sang o che do hieu ung.
            for i in range(11 if self.pid == 0x5711 else 8):
                self.set_effect(effect, color, speed, brightness, led=i)
            return
        buf = bytearray(PKT)
        buf[0] = REPORT_ID
        if led < 8:
            header, zone0 = 0x20 + led, 1 << led
        else:
            header, zone0 = 0x90 + (led - 8), 1 << led
        r, g, b = color
        speed = max(0, min(9, int(speed)))
        p = [0, 0, 0, 0]
        param = [0, 0, 0, 0]
        if effect == EFFECT_PULSE:
            p[0] = (400 + speed * 100) if speed <= 6 else (1000 + (speed - 6) * 200)
            p[1], p[2] = p[0], 200
        elif effect == EFFECT_BLINK:
            p[0], p[1], p[2] = 100, 100, speed * 200 + 700
        elif effect == EFFECT_CYCLE:
            p[0] = speed * 100 + 300 + (1300 * (speed - 8) if speed > 8 else 0)
            p[1] = p[0] - 200
            param[0] = 7
        elif effect == EFFECT_WAVE:
            p[0] = ((speed + 1) ** 2 + (speed + 1) + 10) * 5 // 2
            param[0], param[1] = 7, 1
        struct.pack_into("<BIIBBBBIIHHHHBBBB", buf, 1,
                         header, zone0, 0, 0, effect, max(0, min(255, int(brightness))), 0,
                         (r << 16) | (g << 8) | b, 0, p[0], p[1], p[2], p[3], *param)
        self._send(buf)

    def apply(self):
        self._cmd(0x28, 0xFF, 0x07 if self.pid == 0x5711 else 0x00)

    def save_to_flash(self):
        self._cmd(0x5E, 0)

    # -------------------------------------------------- mau tung LED ARGB --
    def set_strip_direct(self, enable):
        """enable=True: day ARGB nhan mau tung LED (tat hieu ung co san). False: theo hieu ung phan cung."""
        mask = STRIP_MASK_ALL if self.pid == 0x5711 else 0x03
        val = mask if enable else 0
        if val != self.strip_mask:
            self._cmd(0x32, val)
            self.strip_mask = val
            time.sleep(0.05)

    def set_led_counts(self, counts):
        """counts: so LED cho 6 cong (D_LED1..4, onboard1, onboard2)."""
        def enum(c):
            return 0 if c <= 32 else 1 if c <= 64 else 2 if c <= 256 else 3 if c <= 512 else 4
        e = [enum(c) for c in (list(counts) + [0] * 6)[:6]]
        if e == self.led_counts:
            return
        self._send(bytes([REPORT_ID, 0x34, (e[1] << 4) | e[0], (e[3] << 4) | e[2], (e[5] << 4) | e[4]]))
        self.led_counts = e

    def send_strip(self, header, dled_idx, colors):
        """colors: list (r,g,b) cho tung LED cua 1 cong ARGB."""
        bo = self.dled[dled_idx] or (1, 0, 2)
        sent = 0
        i = 0
        n = len(colors)
        while i < n:
            k = min(19, n - i)
            buf = bytearray(PKT)
            buf[0], buf[1] = REPORT_ID, header
            struct.pack_into("<HB", buf, 2, sent, k * 3)
            for j in range(k):
                r, g, b = colors[i + j]
                o = 5 + j * 3
                buf[o + bo[0]] = r
                buf[o + bo[1]] = g
                buf[o + bo[2]] = b
            self._send(buf)
            sent += k * 3
            i += k


if __name__ == "__main__":
    f = Fusion2()
    print(f.open())

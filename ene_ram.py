"""
Driver LED RAM chip ENE qua SMBus (ADATA XPG Spectrix DDR4 va cac RAM dung ENE).
Giao thuc theo OpenRGB (Controllers/ENESMBusController). Duong SMBus: LibreHardwareMonitor
(RAMSPDToolkit) + driver PawnIO, can quyen Admin.

  doc thanh ghi : write_word(dev, 0x00, reg byte-swap) -> read_byte_data(dev, 0x81)
  ghi thanh ghi : write_word(dev, 0x00, reg byte-swap) -> write_byte_data(dev, 0x01, val)
  ghi khoi 3 B  : write_word(dev, 0x00, reg byte-swap) -> write_block_data(dev, 0x03, ...)
  Mau tren day: R, B, G.
Luc bat may moi thanh RAM deu nghe o 0x77; app chuyen tung khe sang 0x70.. (mat khi tat nguon).
"""

import sys
import threading
import time

REG_DEVICE_NAME = 0x1000
REG_MICRON_CHECK = 0x1030
REG_CONFIG_TABLE = 0x1C00
REG_COLORS_DIRECT = 0x8000
REG_COLORS_EFFECT = 0x8010
REG_DIRECT = 0x8020
REG_MODE = 0x8021
REG_SPEED = 0x8022
REG_DIRECTION = 0x8023
REG_APPLY = 0x80A0
REG_SLOT_INDEX = 0x80F8
REG_I2C_ADDRESS = 0x80F9
REG_COLORS_DIRECT_V2 = 0x8100
REG_COLORS_EFFECT_V2 = 0x8160
APPLY_VAL = 0x01

MODE_OFF, MODE_STATIC, MODE_BREATHING, MODE_FLASHING, MODE_SPECTRUM, MODE_RAINBOW = 0, 1, 2, 3, 4, 5

RAM_ADDRESSES = [0x70, 0x71, 0x72, 0x73, 0x74, 0x75, 0x76, 0x77, 0x4F, 0x66, 0x67, 0x39, 0x3A, 0x3B, 0x3C, 0x3D]

# ten chip -> (thanh ghi direct, thanh ghi effect, o dem LED trong bang cau hinh)
VERSIONS = {
    "LED-0116": (REG_COLORS_DIRECT, REG_COLORS_EFFECT, 0x02),
    "DIMM_LED-0102": (REG_COLORS_DIRECT, REG_COLORS_EFFECT, 0x02),
    "DIMM_LED-0103": (REG_COLORS_DIRECT, REG_COLORS_EFFECT, 0x02),
    "AUMA0-E8K4-0101": (REG_COLORS_DIRECT, REG_COLORS_EFFECT, 0x02),
    "AUDA0-E6K5-0101": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x02),
    "AUMA0-E6K5-0008": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
    "AUMA0-E6K5-0104": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x02),
    "AUMA0-E6K5-0105": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x02),
    "AUMA0-E6K5-0106": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x02),
    "AUMA0-E6K5-0107": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
    "AUMA0-E6K5-1107": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
    "AUMA0-E6K5-1110": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
    "AUMA0-E6K5-1111": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
    "AUMA0-E6K5-1113": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
    "AUMA0-E6K5-1114": (REG_COLORS_DIRECT_V2, REG_COLORS_EFFECT_V2, 0x03),
}


def get_smbus():
    """Tra ve bus SMBus i801 cua RAMSPDToolkit (LHM phai da mo Computer voi IsMemoryEnabled)."""
    from RAMSPDToolkit.I2CSMBus import SMBusManager
    buses = list(SMBusManager.RegisteredSMBuses)
    return buses[0] if buses else None


class EneDevice:
    def __init__(self, bus, addr, name, led_count, direct_reg, effect_reg, lock):
        self.bus, self.addr, self.name, self.led_count = bus, addr, name, led_count
        self.direct_reg, self.effect_reg = direct_reg, effect_reg
        self.lock = lock
        self.direct = None
        self.last = None

    def _sel(self, reg):
        self.bus.i2c_smbus_write_word_data(self.addr, 0x00, ((reg << 8) & 0xFF00) | ((reg >> 8) & 0xFF))

    def read(self, reg):
        with self.lock:
            self._sel(reg)
            return self.bus.i2c_smbus_read_byte_data(self.addr, 0x81)

    def write(self, reg, val):
        with self.lock:
            self._sel(reg)
            self.bus.i2c_smbus_write_byte_data(self.addr, 0x01, val & 0xFF)

    def write_block(self, reg, data):
        with self.lock:
            self._sel(reg)
            arr = bytes(data)
            from System import Array, Byte
            if self.bus.i2c_smbus_write_block_data(self.addr, 0x03, len(arr), Array[Byte](list(arr))) < 0:
                for x in arr:
                    self.bus.i2c_smbus_write_byte_data(self.addr, 0x01, x)

    def _colors(self, reg, colors):
        buf = []
        for (r, g, b) in list(colors)[:self.led_count]:
            buf += [r, b, g]                      # ENE: R, B, G
        # Ghi tung byte, moi byte chon lai thanh ghi: bus i801 qua PawnIO tu choi lenh block
        # (tra ma loi am khac -1) nen block write khong dung duoc tren may nay.
        for i, v in enumerate(buf):
            self.write(reg + i, v)

    # Thanh ghi 0x8023..0x8027 luc den sang (doc tu RAM ADATA AUDA0-E6K5-0101): 00 00 05 00 00.
    # Sau khi chip nhan che do 0 (OFF) vung nay thanh FF va den tat han du doi che do khac.
    LIT_8023 = [0x00, 0x00, 0x05, 0x00, 0x00]

    def repair(self):
        """Neu vung 0x8023..0x8027 bi FF (den bi khoa tat) -> ghi lai gia tri luc sang."""
        if self.read(0x8025) == 0xFF:
            for i, v in enumerate(self.LIT_8023):
                self.write(0x8023 + i, v)
            self.write(REG_APPLY, APPLY_VAL)
            return True
        return False

    def set_direct(self, on):
        on = 1 if on else 0
        if self.direct != on:
            self.write(REG_DIRECT, on)
            self.write(REG_APPLY, APPLY_VAL)
            self.direct = on
            self.last = None

    def set_colors_direct(self, colors):
        colors = [tuple(int(v) for v in c) for c in colors]
        if colors == self.last:
            return
        self.set_direct(True)
        self._colors(self.direct_reg, colors)
        self.last = colors

    def set_effect(self, mode, color=(255, 0, 0), speed=2):
        """speed: 0 nhanh nhat .. 4 cham nhat."""
        if mode == MODE_OFF:
            # KHONG dung che do 0 (OFF): tren RAM ADATA AUDA0-E6K5-0101 ghi mode 0 lam den tat han,
            # khong che do nao bat lai duoc cho toi khi tat nguon. Tat = mau tinh mau den.
            mode, color = MODE_STATIC, (0, 0, 0)
        self.repair()
        self.set_direct(False)
        self._colors(self.effect_reg, [color] * self.led_count)
        self.write(REG_MODE, mode)
        self.write(REG_SPEED, max(0, min(4, int(speed))))
        self.write(REG_DIRECTION, 0)
        self.write(REG_APPLY, APPLY_VAL)
        self.last = None


class EneRam:
    def __init__(self, log=print):
        self.log = log
        self.bus = None
        self.devices = []
        self.lock = threading.RLock()

    def _ack(self, a):
        r = self.bus.i2c_smbus_read_byte(a)
        return r >= 0

    def _test(self, a):
        r = self.bus.i2c_smbus_read_byte(a)
        if r < 0:
            r = self.bus.i2c_smbus_read_byte_data(a, 0x00)
        if r < 0:
            return False
        for i in range(0xA0, 0xB0):
            if self.bus.i2c_smbus_read_byte_data(a, i) != i - 0xA0:
                return False
        return True

    def _remap(self):
        """Chuyen tung khe RAM dang o 0x77 sang dia chi rieng (giong OpenRGB)."""
        idx = -1
        tmp = EneDevice(self.bus, 0x77, "", 0, 0, 0, self.lock)
        for slot in range(8):
            if not self._ack(0x77):
                break
            while True:
                idx += 1
                if idx >= len(RAM_ADDRESSES) or not self._ack(RAM_ADDRESSES[idx]):
                    break
            if idx >= len(RAM_ADDRESSES):
                break
            tmp.write(REG_SLOT_INDEX, slot)
            tmp.write(REG_I2C_ADDRESS, RAM_ADDRESSES[idx] << 1)
            time.sleep(0.002)

    def detect(self):
        self.bus = get_smbus()
        if self.bus is None:
            raise RuntimeError("Không mở được SMBus (cần quyền Admin + PawnIO).")
        with self.lock:
            self._remap()
            found = []
            for a in RAM_ADDRESSES:
                if not self._test(a):
                    continue
                dev = EneDevice(self.bus, a, "", 0, 0, 0, self.lock)
                micron = bytes(dev.read(REG_MICRON_CHECK + i) & 0xFF for i in range(16))
                if micron.startswith(b"Micron"):
                    continue
                name = bytes(dev.read(REG_DEVICE_NAME + i) & 0xFF for i in range(16)).split(b"\0")[0]
                name = name.decode("ascii", "replace")
                v = VERSIONS.get(name)
                if not v:
                    self.log(f"RAM ENE 0x{a:02X}: chip lạ '{name}', bỏ qua")
                    continue
                cnt = dev.read(REG_CONFIG_TABLE + v[2]) & 0xFF
                if not 0 < cnt <= 16:
                    continue
                found.append(EneDevice(self.bus, a, name, cnt, v[0], v[1], self.lock))
                time.sleep(0.001)
            self.devices = found
        return [(d.addr, d.name, d.led_count) for d in found]

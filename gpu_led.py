"""
LED card Gigabyte RTX 50 (Blackwell, RGB Fusion 2) qua I2C noi bo cua GPU (NVAPI).
Giao thuc theo OpenRGB (GigabyteRGBFusion2BlackwellGPUController) va GLACIS (aorus_gpu.py):
  - dia chi 0x75, goi 64 byte, CHI GHI (GLACIS: doc tu 0x75 co the treo bus).
  - 0x12 0x01 mode speed(1-6) bright(1-10) R G B 0 zone ncolors ... : dat hieu ung 1 vung
  - 0x13 0x01 : luu vao bo nho card
Card may nay: GV-N5060AORUS E-8GD (subsystem 1458:41A7), chua co trong OpenRGB.
"""
import ctypes
import sys
import threading
import time

ADDR, PORT = 0x75, 1
SPEED_400K = 6
ZONES = 6

MODE_STATIC, MODE_BREATHING, MODE_FLASHING, MODE_DFLASH = 0x01, 0x02, 0x03, 0x04
MODE_CYCLE, MODE_WAVE, MODE_GRADIENT = 0x05, 0x06, 0x07


class GpuLedError(Exception):
    pass


class _I2C(ctypes.Structure):
    _fields_ = [
        ("version", ctypes.c_uint32), ("displayMask", ctypes.c_uint32), ("bIsDDCPort", ctypes.c_uint8),
        ("i2cDevAddress", ctypes.c_uint8), ("pbI2cRegAddress", ctypes.c_void_p), ("regAddrSize", ctypes.c_uint32),
        ("pbData", ctypes.c_void_p), ("cbSize", ctypes.c_uint32), ("i2cSpeed", ctypes.c_uint32),
        ("i2cSpeedKhz", ctypes.c_uint32), ("portId", ctypes.c_uint8), ("bIsPortIdSet", ctypes.c_uint32),
    ]


class _NvApi:
    ID_INIT, ID_ENUM, ID_NAME, ID_WRITE = 0x0150E828, 0xE5AC921F, 0xCEEE8E9F, 0x283AC65A

    def __init__(self):
        if sys.platform != "win32":
            raise GpuLedError("NVAPI chỉ có trên Windows.")
        try:
            dll = ctypes.CDLL("nvapi64.dll")
        except OSError:
            raise GpuLedError("Không load được nvapi64.dll (driver NVIDIA?).")
        qi = dll.nvapi_QueryInterface
        qi.restype, qi.argtypes = ctypes.c_void_p, [ctypes.c_uint32]

        def fn(fid, *args):
            p = qi(fid)
            if not p:
                raise GpuLedError(f"nvapi_QueryInterface(0x{fid:08X}) lỗi")
            return ctypes.CFUNCTYPE(ctypes.c_int, *args)(p)

        if fn(self.ID_INIT)() != 0:
            raise GpuLedError("NvAPI_Initialize lỗi")
        self._enum = fn(self.ID_ENUM, ctypes.POINTER(ctypes.c_void_p), ctypes.POINTER(ctypes.c_int))
        self._name = fn(self.ID_NAME, ctypes.c_void_p, ctypes.c_char_p)
        self._write = fn(self.ID_WRITE, ctypes.c_void_p, ctypes.POINTER(_I2C), ctypes.POINTER(ctypes.c_uint32))

    def gpus(self):
        arr, cnt = (ctypes.c_void_p * 64)(), ctypes.c_int(0)
        if self._enum(arr, ctypes.byref(cnt)) != 0:
            raise GpuLedError("NvAPI_EnumPhysicalGPUs lỗi")
        return [arr[i] for i in range(cnt.value)]

    def name(self, gpu):
        buf = ctypes.create_string_buffer(64)
        return buf.value.decode("ascii", "replace") if self._name(gpu, buf) == 0 else "?"

    def write(self, gpu, addr, data):
        buf = ctypes.create_string_buffer(bytes(data), len(data))
        i = _I2C()
        i.version = (3 << 16) | ctypes.sizeof(_I2C)
        i.i2cDevAddress = (addr << 1) & 0xFF
        i.pbData = ctypes.cast(buf, ctypes.c_void_p)
        i.cbSize = len(data)
        i.i2cSpeed = 0xFFFF
        i.i2cSpeedKhz = SPEED_400K
        i.portId = PORT
        i.bIsPortIdSet = 1
        unk = ctypes.c_uint32(0)
        return self._write(gpu, ctypes.byref(i), ctypes.byref(unk))


class GpuLed:
    def __init__(self):
        self.api = None
        self.gpu = None
        self.name = ""
        self.lock = threading.Lock()

    def open(self):
        self.api = _NvApi()
        g = self.api.gpus()
        if not g:
            raise GpuLedError("Không thấy GPU NVIDIA.")
        self.gpu = g[0]
        self.name = self.api.name(self.gpu)
        return self.name

    @property
    def is_open(self):
        return self.gpu is not None

    def _send(self, pkt):
        with self.lock:
            st = -1
            for _ in range(3):
                st = self.api.write(self.gpu, ADDR, bytes(pkt))
                if st == 0:
                    time.sleep(0.02)
                    return
                time.sleep(0.03)
        raise GpuLedError(f"Ghi LED card (0x75) lỗi, status {st}")

    def set_zone(self, zone, mode, color=(255, 255, 255), speed=3, brightness=10):
        p = bytearray(64)
        p[0], p[1], p[2] = 0x12, 0x01, mode
        p[3] = max(1, min(6, int(speed)))
        p[4] = 10 if mode == MODE_BREATHING else max(1, min(10, int(brightness)))
        p[5:8] = bytes(int(max(0, min(255, c))) for c in color)
        p[9] = zone
        self._send(p)

    def set_all(self, mode, color=(255, 255, 255), speed=3, brightness=10, zones=ZONES):
        for z in range(zones):
            self.set_zone(z, mode, color, speed, brightness)

    def save(self):
        p = bytearray(64)
        p[0], p[1] = 0x13, 0x01
        self._send(p)

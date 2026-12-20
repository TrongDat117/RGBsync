"""Doc (chi doc) thanh ghi chip LED RAM ENE de so sanh trang thai sang/tat.
Chay voi quyen Admin:  python -I tools\\ram_dump.py [dia_chi_hex ...]   (mac dinh 0x77)
Ghi ket qua ra tools\\ram_dump_<gio>.txt"""
import os
import sys
import time

HERE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
addrs = [int(x, 16) for x in sys.argv[1:]] or [0x77]
out_path = os.path.join(HERE, "tools", time.strftime("ram_dump_%H%M%S.txt"))
out = open(out_path, "w", encoding="utf-8")

import pythonnet
pythonnet.load("netfx")
import clr
d = os.path.join(HERE, "lhm")
sys.path.append(d)
clr.AddReference(os.path.join(d, "LibreHardwareMonitorLib.dll"))
clr.AddReference(os.path.join(d, "RAMSPDToolkit-NDD.dll"))
from LibreHardwareMonitor.Hardware import Computer
c = Computer(); c.IsMemoryEnabled = True; c.Open()
from RAMSPDToolkit.I2CSMBus import SMBusManager
b = list(SMBusManager.RegisteredSMBuses)[0]


def rd(a, reg):
    # ghi con tro thanh ghi (khong doi trang thai den) roi doc
    b.i2c_smbus_write_word_data(a, 0x00, ((reg << 8) & 0xFF00) | ((reg >> 8) & 0xFF))
    return b.i2c_smbus_read_byte_data(a, 0x81)


out.write("ack: " + str({hex(a): b.i2c_smbus_read_byte(a) for a in (0x70, 0x71, 0x72, 0x73, 0x77)}) + "\n")
for a in addrs:
    for base, size in ((0x1000, 0x40), (0x1C00, 0x40), (0x8000, 0x100), (0x8100, 0x100)):
        out.write(f"dev 0x{a:02X} base {base:04X}\n")
        for row in range(0, size, 16):
            vals = [rd(a, base + row + i) for i in range(16)]
            out.write(f"  {base + row:04X}: " + " ".join("--" if v < 0 else f"{v:02X}" for v in vals) + "\n")
c.Close()
out.close()
print(out_path)

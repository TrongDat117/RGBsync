"""
Cam bien: CPU (tai, xung, nhiet), RAM, GPU NVIDIA (nhiet, tai, quat, cong suat, VRAM).
  - psutil: tai CPU, RAM
  - NVML (nvidia-ml-py / pynvml): GPU
  - Nhiet CPU: LibreHardwareMonitorLib neu co thu muc lhm\\ canh app (can driver PawnIO),
    khong co thi thu vung nhiet ACPI (WMI) - kem chinh xac hon.
"""

import os
import subprocess
import sys
import threading
import time
import warnings

HERE = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
_NOWIN = 0x08000000 if sys.platform == "win32" else 0


class _Nvml:
    def __init__(self):
        self.ok = False
        self.h = None
        self.name = ""
        try:
            with warnings.catch_warnings():
                warnings.simplefilter("ignore")
                import pynvml as N
            N.nvmlInit()
            self.N = N
            self.h = N.nvmlDeviceGetHandleByIndex(0)
            n = N.nvmlDeviceGetName(self.h)
            self.name = n.decode() if isinstance(n, bytes) else n
            self.ok = True
        except Exception:
            self.ok = False

    def read(self):
        if not self.ok:
            return {}
        N, h, out = self.N, self.h, {}

        def g(key, fn):
            try:
                out[key] = fn()
            except Exception:
                pass
        g("gpu_temp", lambda: N.nvmlDeviceGetTemperature(h, N.NVML_TEMPERATURE_GPU))
        g("gpu_load", lambda: N.nvmlDeviceGetUtilizationRates(h).gpu)
        g("gpu_fan", lambda: N.nvmlDeviceGetFanSpeed(h))
        g("gpu_power", lambda: round(N.nvmlDeviceGetPowerUsage(h) / 1000.0, 1))
        g("gpu_clock", lambda: N.nvmlDeviceGetClockInfo(h, N.NVML_CLOCK_GRAPHICS))

        def mem():
            m = N.nvmlDeviceGetMemoryInfo(h)
            return [round(m.used / 2**30, 1), round(m.total / 2**30, 1)]
        g("gpu_mem", mem)
        return out


class _Lhm:
    """LibreHardwareMonitorLib qua pythonnet (tuy chon)."""

    def __init__(self):
        self.ok = False
        self.err = ""
        self.comp = None
        d = os.path.join(HERE, "lhm")
        dll = os.path.join(d, "LibreHardwareMonitorLib.dll")
        if not os.path.exists(dll):
            self.err = "chưa có thư viện LHM"
            return
        try:
            import pythonnet
            if pythonnet.get_runtime_info() is None:
                pythonnet.load("netfx")
            import clr
            sys.path.append(d)
            clr.AddReference(dll)
            from LibreHardwareMonitor.Hardware import Computer
            c = Computer()
            c.IsCpuEnabled = True
            c.IsMotherboardEnabled = True
            c.IsMemoryEnabled = True        # mo SMBus (RAMSPDToolkit + PawnIO) cho LED RAM
            try:
                clr.AddReference(os.path.join(d, "RAMSPDToolkit-NDD.dll"))
            except Exception:
                pass
            c.Open()
            self.comp = c
            self.ok = True
        except Exception as e:
            self.err = str(e)

    def read(self):
        if not self.ok:
            return {}
        out = {}
        try:
            from LibreHardwareMonitor.Hardware import HardwareType, SensorType
            for hw in self.comp.Hardware:
                if hw.HardwareType != HardwareType.Cpu:
                    continue
                hw.Update()
                best = None
                for s in hw.Sensors:
                    if s.SensorType == SensorType.Temperature and s.Value is not None:
                        n = str(s.Name)
                        v = float(s.Value)
                        if n in ("CPU Package", "Core (Tctl/Tdie)", "Core Max"):
                            if best is None or n == "CPU Package":
                                best = v
                    if s.SensorType == SensorType.Power and str(s.Name) == "CPU Package" and s.Value is not None:
                        out["cpu_power"] = round(float(s.Value), 1)
                if best is not None and best > 0:
                    out["cpu_temp"] = round(best, 1)
        except Exception:
            pass
        return out

    def close(self):
        try:
            if self.comp:
                self.comp.Close()
        except Exception:
            pass


def _acpi_temp():
    """Nhiet vung ACPI (can admin). Tra ve do C hoac None."""
    try:
        r = subprocess.run(
            ["powershell", "-NoProfile", "-NonInteractive", "-Command",
             "(Get-CimInstance -Namespace root/wmi -ClassName MSAcpi_ThermalZoneTemperature -ErrorAction Stop |"
             " Measure-Object -Property CurrentTemperature -Maximum).Maximum"],
            capture_output=True, text=True, timeout=10, creationflags=_NOWIN)
        v = float(r.stdout.strip())
        c = v / 10.0 - 273.15
        return round(c, 1) if 5 < c < 120 else None
    except Exception:
        return None


class SensorHub:
    def __init__(self, interval=1.0):
        self.interval = interval
        self.data = {}
        self.lock = threading.Lock()
        self._stop = threading.Event()
        self.nvml = None
        self.lhm = None
        self.cpu_source = "none"
        self.cpu_name = ""
        self._acpi_t = 0
        self._acpi_v = None
        self._thread = None
        self.ready = threading.Event()      # LHM da mo xong (SMBus san sang)

    def start(self):
        self._thread = threading.Thread(target=self._run, daemon=True, name="Sensors")
        self._thread.start()

    def stop(self):
        self._stop.set()
        if self.lhm:
            self.lhm.close()

    def snapshot(self):
        with self.lock:
            return dict(self.data)

    def _init(self):
        import psutil
        psutil.cpu_percent(None)
        self.nvml = _Nvml()
        self.lhm = _Lhm()
        self.cpu_source = "lhm" if self.lhm.ok else "acpi"
        try:
            import winreg
            k = winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
            self.cpu_name = winreg.QueryValueEx(k, "ProcessorNameString")[0].strip()
        except Exception:
            self.cpu_name = "CPU"

    def _run(self):
        import psutil
        try:
            self._init()
        finally:
            self.ready.set()
        while not self._stop.is_set():
            d = {}
            try:
                d["cpu_load"] = round(psutil.cpu_percent(None), 1)
                f = psutil.cpu_freq()
                if f:
                    d["cpu_clock"] = int(f.current)
                vm = psutil.virtual_memory()
                d["ram_load"] = round(vm.percent, 1)
                d["ram"] = [round(vm.used / 2**30, 1), round(vm.total / 2**30, 1)]
            except Exception:
                pass
            d.update(self.nvml.read())
            if self.lhm.ok:
                d.update(self.lhm.read())
            if "cpu_temp" not in d:
                now = time.time()
                if now - self._acpi_t > 5:
                    self._acpi_t = now
                    self._acpi_v = _acpi_temp()
                if self._acpi_v is not None:
                    d["cpu_temp"] = self._acpi_v
                    d["cpu_temp_src"] = "acpi"
            d["cpu_name"] = self.cpu_name
            d["gpu_name"] = self.nvml.name if self.nvml else ""
            d["t"] = time.time()
            with self.lock:
                self.data = d
            self._stop.wait(self.interval)


if __name__ == "__main__":
    h = SensorHub()
    h.start()
    time.sleep(3)
    print(h.snapshot(), h.cpu_source, h.lhm.err)
    h.stop()

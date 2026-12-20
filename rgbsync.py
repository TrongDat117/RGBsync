#!/usr/bin/env python3
"""
RGBsync - dieu khien LED main Gigabyte B760M AORUS ELITE (RGB Fusion 2, ITE IT5711)
+ theo doi cam bien CPU/GPU. Khung lay tu GLACIS (pywebview + khay + 1 instance).
"""

import argparse
import ctypes
import os
import socket
import subprocess
import sys
import threading

HERE = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.dirname(os.path.abspath(__file__))
if SRC not in sys.path:
    sys.path.insert(0, SRC)

IPC_PORT = 47417
TASK_NAME = "RGBsync"
_NOWIN = 0x08000000


def _safe_std_streams():
    for name in ("stdout", "stderr"):
        st = getattr(sys, name, None)
        try:
            st.reconfigure(encoding="utf-8", errors="replace")
        except Exception:
            try:
                setattr(sys, name, open(os.devnull, "w", encoding="utf-8"))
            except Exception:
                pass


def is_admin():
    try:
        return bool(ctypes.windll.shell32.IsUserAnAdmin())
    except Exception:
        return False


def relaunch_as_admin(argv):
    """Chay lai chinh minh voi quyen Admin (UAC). True neu da gui yeu cau."""
    if getattr(sys, "frozen", False):
        exe, params = sys.executable, subprocess.list2cmdline(argv)
    else:
        exe = sys.executable
        pyw = os.path.join(os.path.dirname(exe), "pythonw.exe")
        exe = pyw if os.path.exists(pyw) else exe
        params = subprocess.list2cmdline([os.path.join(SRC, "rgbsync.py")] + argv)
    r = ctypes.windll.shell32.ShellExecuteW(None, "runas", exe, params, SRC, 1)
    return r > 32


def init_clr():
    """Nap .NET (pythonnet netfx) 1 lan o luong chinh, truoc khi mo luong nao
    (pywebview va LHM dung chung; nap song song o 2 luong se loi - kinh nghiem tu GLACIS)."""
    try:
        import pythonnet
        if pythonnet.get_runtime_info() is None:
            pythonnet.load("netfx")
        import clr  # noqa: F401
        return ""
    except Exception as e:
        return str(e)


def icon_path():
    p = os.path.join(HERE, "assets", "icon.ico")
    return p if os.path.exists(p) else None


# ---------------------------------------------------------------- 1 instance --
class SingleInstance:
    def __init__(self, on_show, on_quit):
        self.on_show, self.on_quit, self.sock = on_show, on_quit, None

    def acquire(self):
        s = socket.socket(socket.AF_INET, socket.SOCK_STREAM)
        try:
            s.bind(("127.0.0.1", IPC_PORT))
        except OSError:
            s.close()
            return False
        s.listen(4)
        self.sock = s
        threading.Thread(target=self._serve, daemon=True, name="Ipc").start()
        return True

    def _serve(self):
        while self.sock:
            try:
                c, _ = self.sock.accept()
            except OSError:
                return
            with c:
                try:
                    c.settimeout(2)
                    m = c.recv(16)
                except OSError:
                    continue
                if m.startswith(b"show"):
                    threading.Thread(target=self.on_show, daemon=True).start()
                elif m.startswith(b"quit"):
                    threading.Thread(target=self.on_quit, daemon=True).start()

    def release(self):
        if self.sock:
            try:
                self.sock.close()
            except OSError:
                pass
            self.sock = None


def send_ipc(msg):
    try:
        with socket.create_connection(("127.0.0.1", IPC_PORT), timeout=2) as c:
            c.sendall(msg)
        return True
    except OSError:
        return False


# ----------------------------------------------------------------- autostart --
def _launch_cmd():
    if getattr(sys, "frozen", False):
        exe = os.path.abspath(sys.executable)
        return exe, "--tray", os.path.dirname(exe)
    py = sys.executable
    pyw = os.path.join(os.path.dirname(py), "pythonw.exe")
    script = os.path.join(SRC, "rgbsync.py")
    return (pyw if os.path.exists(pyw) else py), f'"{script}" --tray', SRC


def autostart_enabled():
    try:
        r = subprocess.run(["schtasks", "/Query", "/TN", TASK_NAME], capture_output=True,
                           creationflags=_NOWIN, timeout=15)
        return r.returncode == 0
    except Exception:
        return False


def set_autostart(on):
    """Task Scheduler luc dang nhap (khong can admin: LED chay quyen user thuong)."""
    if not on:
        subprocess.run(["schtasks", "/Delete", "/TN", TASK_NAME, "/F"], capture_output=True,
                       creationflags=_NOWIN, timeout=15)
        return not autostart_enabled()
    exe, args, _wd = _launch_cmd()
    tr = f'"{exe}" {args}'
    # quyen cao nhat: doc nhiet CPU can Admin, chay qua Task Scheduler thi khong hoi UAC moi lan bat may
    r = subprocess.run(["schtasks", "/Create", "/TN", TASK_NAME, "/TR", tr, "/SC", "ONLOGON",
                        "/RL", "HIGHEST", "/DELAY", "0000:15", "/F"], capture_output=True, text=True,
                       creationflags=_NOWIN, timeout=15)
    if r.returncode != 0:
        raise RuntimeError((r.stderr or r.stdout).strip() or "Không tạo được tác vụ khởi động.")
    return True


# ----------------------------------------------------------------------- tray --
def make_tray_image(size=64):
    from PIL import Image
    p = icon_path()
    if p:
        try:
            with Image.open(p) as im:
                return im.convert("RGBA").resize((size, size), Image.LANCZOS)
        except Exception:
            pass
    return Image.new("RGBA", (size, size), (0, 162, 255, 255))


class Tray:
    MODES = [("effect", "Hiệu ứng chip"), ("direct", "Hiệu ứng động"), ("temp", "Theo nhiệt độ"), ("off", "Tắt đèn")]

    def __init__(self, ctrl, on_show, on_quit):
        import pystray
        self.ctrl = ctrl

        def bg(fn):
            return lambda *_: threading.Thread(target=fn, daemon=True).start()

        def mode_item(m, label):
            return pystray.MenuItem(label, lambda *_: ctrl.set_mode(m),
                                    checked=lambda _i, m=m: ctrl.cfg.get("mode") == m, radio=True)

        menu = pystray.Menu(
            pystray.MenuItem("Mở RGBsync", bg(on_show), default=True),
            pystray.Menu.SEPARATOR,
            *[mode_item(m, l) for m, l in self.MODES],
            pystray.Menu.SEPARATOR,
            pystray.MenuItem("Thoát", bg(on_quit)),
        )
        self.icon = pystray.Icon("RGBsync", make_tray_image(), "RGBsync", menu)
        self._notified = False
        threading.Thread(target=self.icon.run, daemon=True, name="Tray").start()

    def refresh(self):
        try:
            self.icon.update_menu()
        except Exception:
            pass

    def notify_hidden(self):
        if not self._notified:
            self._notified = True
            try:
                self.icon.notify("RGBsync vẫn chạy dưới khay hệ thống.", "RGBsync")
            except Exception:
                pass

    def stop(self):
        try:
            self.icon.stop()
        except Exception:
            pass


# -------------------------------------------------------------------- JS API --
class JsApi:
    def __init__(self, ctrl, app):
        self._ctrl = ctrl
        self._app = app

    def bootstrap(self):
        c = self._ctrl
        return {"cfg": c.cfg, "state": c.state(), "autostart": autostart_enabled()}

    def poll(self):
        return self._ctrl.state()

    def update(self, patch):
        return self._ctrl.update(patch)

    def save_to_board(self):
        try:
            self._ctrl.save_to_board()
            return {"ok": True}
        except Exception as e:
            return {"ok": False, "error": str(e)}

    def set_autostart(self, on):
        try:
            set_autostart(bool(on))
            return {"ok": True, "on": autostart_enabled()}
        except Exception as e:
            return {"ok": False, "error": str(e), "on": autostart_enabled()}

    def reconnect(self):
        self._ctrl.dev.close()
        self._ctrl._dirty.set()
        return True

    def hide(self):
        threading.Thread(target=self._app["hide"], daemon=True).start()

    def minimize(self):
        w = self._app.get("window")
        if w:
            w.minimize()

    def quit(self):
        threading.Thread(target=self._app["quit"], daemon=True).start()


def run_app(start_hidden=False, debug=False):
    try:
        ctypes.windll.shell32.SetCurrentProcessExplicitAppUserModelID("RGBsync.App")
        ctypes.windll.shcore.SetProcessDpiAwareness(2)
    except Exception:
        pass

    clr_err = init_clr()

    import webview
    import engine

    app = {"window": None, "quitting": False, "tray": None, "single": None}
    ctrl = engine.Controller()
    ctrl.admin = is_admin()
    if clr_err:
        ctrl.log(f"Nạp .NET lỗi: {clr_err}")

    def show():
        w = app["window"]
        if w is None or app["quitting"]:
            return
        try:
            w.show()
            w.restore()
        except Exception:
            pass

    def hide():
        w = app["window"]
        if w is None:
            return
        try:
            w.hide()
        except Exception:
            pass
        if app["tray"]:
            app["tray"].notify_hidden()

    def quit_app():
        if app["quitting"]:
            return
        app["quitting"] = True
        for fn in (lambda: app["tray"].stop(), lambda: app["single"].release(), ctrl.shutdown):
            try:
                fn()
            except Exception:
                pass
        try:
            app["window"].destroy()
        except Exception:
            pass

    app.update(hide=hide, quit=quit_app)
    single = SingleInstance(show, quit_app)
    if not single.acquire():
        send_ipc(b"show")
        return
    app["single"] = single

    ctrl.start()
    try:
        app["tray"] = Tray(ctrl, show, quit_app)
        ctrl.on_tray_refresh = app["tray"].refresh
    except Exception as e:
        ctrl.log(f"Khay lỗi: {e}")

    window = webview.create_window(
        "RGBsync", url=os.path.join(HERE, "web", "index.html"), js_api=JsApi(ctrl, app),
        width=1180, height=780, min_size=(980, 660), frameless=True, easy_drag=False,
        hidden=bool(start_hidden), background_color="#0E1117")
    app["window"] = window

    def on_closing():
        if app["quitting"]:
            return True
        if ctrl.cfg.get("close_to_tray", True):
            threading.Thread(target=hide, daemon=True).start()
            return False
        threading.Thread(target=quit_app, daemon=True).start()
        return True

    window.events.closing += on_closing
    storage = os.path.join(os.environ.get("LOCALAPPDATA", SRC), "RGBsync", "WebView2")
    os.makedirs(storage, exist_ok=True)
    try:
        webview.start(gui="edgechromium", debug=debug, storage_path=storage, private_mode=False,
                      icon=icon_path())
    finally:
        quit_app()


def main():
    _safe_std_streams()
    ap = argparse.ArgumentParser(description="RGBsync")
    ap.add_argument("--tray", action="store_true", help="khởi động ẩn dưới khay")
    ap.add_argument("--debug", action="store_true", help="bật DevTools")
    ap.add_argument("--quit", action="store_true", help="đóng RGBsync đang chạy")
    ap.add_argument("--autostart", choices=["on", "off"], help="bật/tắt khởi động cùng Windows")
    ap.add_argument("--info", action="store_true", help="in thông tin bộ điều khiển LED rồi thoát")
    ap.add_argument("--no-admin", action="store_true", help="không xin quyền Admin (không đọc được nhiệt CPU)")
    a = ap.parse_args()
    if not (a.quit or a.info or a.no_admin) and not is_admin():
        # Nhiet CPU (LibreHardwareMonitor + PawnIO) can Admin -> xin UAC roi thoat ban nay
        if relaunch_as_admin(sys.argv[1:]):
            return
    if a.quit:
        send_ipc(b"quit")
        return
    if a.autostart:
        set_autostart(a.autostart == "on")
        print("autostart:", autostart_enabled())
        return
    if a.info:
        import fusion2
        f = fusion2.Fusion2()
        print(f.open())
        f.close()
        return
    run_app(start_hidden=a.tray, debug=a.debug)


if __name__ == "__main__":
    main()

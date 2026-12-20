# -*- mode: python ; coding: utf-8 -*-
# Dong goi RGBsync thanh thu muc dist\RGBsync\ (mo nhanh, it bi antivirus bao nham hon 1 file)
import os

datas = [("web", "web"), ("assets", "assets")]
if os.path.isdir("lhm"):
    datas.append(("lhm", "lhm"))

a = Analysis(
    ["rgbsync.py"],
    datas=datas,
    hiddenimports=["webview.platforms.winforms", "webview.platforms.edgechromium", "clr",
                   "pystray._win32", "pynvml", "engine", "fusion2", "sensors", "ene_ram", "gpu_led"],
    excludes=["tkinter", "_tkinter"],
)
pyz = PYZ(a.pure)
exe = EXE(pyz, a.scripts, [], exclude_binaries=True, name="RGBsync", console=False, upx=False,
          icon=["assets/icon.ico"], uac_admin=True)   # nhiet CPU (LHM + PawnIO) can Admin
coll = COLLECT(exe, a.binaries, a.datas, strip=False, upx=False, name="RGBsync")


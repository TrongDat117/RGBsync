# Product

<!-- impeccable:product-schema 1 -->

## Platform

Native Windows desktop app (Rust + GPUI 0.3), not web. Recorded value for tooling: web (closest available; no browser runtime).

## Users

One person: the owner of this specific PC, a Vietnamese speaker, who opens the app from the tray to change lighting or glance at temperatures, then hides it again. Not shared with anyone else (confirmed 2026-12-20).

## Product Purpose

RGBsync replaces Gigabyte Control Center for this machine: it drives every RGB device from one place and shows live sensors. Success means one click changes all lights together, per-zone control is possible, and the app stays light enough to live in the tray.

## Positioning

Built for exactly one rig: Gigabyte B760M AORUS ELITE WIFI6E D4 GEN5 (IT5711 RGB Fusion 2), AORUS RTX 5060 ELITE 8G, 4 × ADATA XPG SPECTRIX D41 DDR4, i5-14600K, three NVMe SSDs + two SATA HDDs. Real product imagery of these parts, live LED colors drawn on them.

## Operating Context

Opened from the tray, usually briefly. Runs elevated via a scheduled task at login. Languages: Vietnamese UI copy.

## Capabilities and Constraints

- Pages: Trang chủ (system overview with product images, quick controls), Đèn LED (shared mode + per-zone tab), Cảm biến (CPU/GPU/RAM, 10-minute charts, disks, top RAM programs), Cài đặt.
- LED modes: chip effect, direct (app-drawn), temperature, off; per-zone for D_LED2/D_LED3/12V header and five GPU zones.
- Must stay cheap on CPU/GPU while open; animation only where it carries live state.
- Page layouts, real product images (board photo, animated AORUS halo card, drawn D41 sticks) and both light and dark themes must be kept (confirmed 2026-12-20).

## Brand Commitments

The owner wants the UI to feel "mecha", in the spirit of the AORUS line their parts belong to. Must not feel cluttered or hard to read, and must not look like a cheap neon gamer skin (confirmed 2026-12-20). No official Gigabyte/AORUS logos are reproduced beyond the product photos.

## Evidence on Hand

Product photos from gigabyte.com static CDN in rgbsync-rs/assets; animated halo composited locally (tools/compose.py). Live sensor and disk data from the machine.

## Product Principles

1. The hardware is the hero: real parts, real live colors.
2. Readable at a glance: numbers and controls before ornament.
3. Light on resources: no decoration that costs frames.
4. Exactly this rig: no generic device abstractions in the UI.

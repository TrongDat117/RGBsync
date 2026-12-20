//! O dia: nhiet do, suc khoe (NVMe SMART), dung luong theo phan vung.
//! Doc thang qua DeviceIoControl (IOCTL_STORAGE_QUERY_PROPERTY), khong goi PowerShell/WMI.

use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;
use windows::core::PCWSTR;

const IOCTL_STORAGE_QUERY_PROPERTY: u32 = 0x002D_1400;
const IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS: u32 = 0x0056_0000;
const PROP_DEVICE: u32 = 0;
const PROP_DEVICE_PROTOCOL: u32 = 50;
const PROP_DEVICE_TEMPERATURE: u32 = 52;
const GENERIC_READ: u32 = 0x8000_0000;
const GENERIC_WRITE: u32 = 0x4000_0000;

#[derive(Clone, Debug, Default)]
pub struct Disk {
    pub index: u32,
    pub model: String,
    pub nvme: bool,
    pub temp: Option<f32>,
    /// nguong canh bao cua chinh o (neu co)
    pub warn_temp: Option<f32>,
    /// NVMe: % tuoi tho da dung, % du phong con lai, gio chay, TB da ghi, loi phuong tien, canh bao
    pub used_pct: Option<u8>,
    pub spare_pct: Option<u8>,
    pub hours: Option<u64>,
    pub written_tb: Option<f32>,
    pub media_errors: Option<u64>,
    pub critical: u8,
    /// (ky tu o, tong GB, dung GB)
    pub volumes: Vec<(char, f32, f32)>,
}

impl Disk {
    /// Suc khoe 0..100 (NVMe: 100 - % da dung), None neu khong biet
    pub fn health(&self) -> Option<u8> {
        self.used_pct.map(|u| 100u8.saturating_sub(u))
    }
}

struct H(HANDLE);
impl Drop for H {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

fn open(path: &str, access: u32) -> Option<H> {
    let w: Vec<u16> = path.encode_utf16().chain(Some(0)).collect();
    unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .ok()
        .map(H)
    }
}

fn ioctl(h: &H, code: u32, inp: &[u8], out: &mut [u8]) -> Option<usize> {
    let mut n = 0u32;
    unsafe {
        DeviceIoControl(
            h.0,
            code,
            Some(inp.as_ptr() as *const _),
            inp.len() as u32,
            Some(out.as_mut_ptr() as *mut _),
            out.len() as u32,
            Some(&mut n),
            None,
        )
        .ok()?;
    }
    Some(n as usize)
}

fn u16le(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes([b[o], b[o + 1]])
}
fn u32le(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
fn u64le(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

fn query(prop: u32) -> [u8; 12] {
    let mut q = [0u8; 12];
    q[0..4].copy_from_slice(&prop.to_le_bytes());
    q
}

fn cstr_at(b: &[u8], off: usize) -> String {
    if off == 0 || off >= b.len() {
        return String::new();
    }
    let end = b[off..].iter().position(|&c| c == 0).map(|p| off + p).unwrap_or(b.len());
    String::from_utf8_lossy(&b[off..end]).trim().to_string()
}

fn read_disk(i: u32) -> Option<Disk> {
    let path = format!(r"\\.\PhysicalDrive{i}");
    let h = open(&path, 0)?;
    let mut d = Disk { index: i, ..Default::default() };

    // ten + loai bus
    let mut b = vec![0u8; 1024];
    let n = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &query(PROP_DEVICE), &mut b)?;
    let b = &b[..n];
    if n >= 32 {
        let vendor = cstr_at(b, u32le(b, 12) as usize);
        let product = cstr_at(b, u32le(b, 16) as usize);
        d.model = if vendor.is_empty() || product.starts_with(&vendor) { product } else { format!("{vendor} {product}") };
        d.nvme = u32le(b, 28) == 17;
    }

    // nhiet do (chung cho NVMe va da so o SATA)
    let mut t = vec![0u8; 256];
    if let Some(n) = ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &query(PROP_DEVICE_TEMPERATURE), &mut t) {
        if n >= 28 && u16le(&t, 12) > 0 {
            let v = i16::from_le_bytes([t[26], t[27]]);
            if (1..150).contains(&v) {
                d.temp = Some(v as f32);
            }
            let w = i16::from_le_bytes([t[10], t[11]]);
            if (30..150).contains(&w) {
                d.warn_temp = Some(w as f32);
            }
        }
    }

    // NVMe SMART / Health log (log page 0x02)
    if d.nvme {
        let hh = open(&path, GENERIC_READ | GENERIC_WRITE);
        let hq = hh.as_ref().unwrap_or(&h);
        let mut q = vec![0u8; 8 + 40 + 512];
        q[0..4].copy_from_slice(&PROP_DEVICE_PROTOCOL.to_le_bytes());
        let p = 8;
        let put = |q: &mut Vec<u8>, o: usize, v: u32| q[p + o..p + o + 4].copy_from_slice(&v.to_le_bytes());
        put(&mut q, 0, 3); // ProtocolTypeNvme
        put(&mut q, 4, 2); // NVMeDataTypeLogPage
        put(&mut q, 8, 2); // log 0x02 SMART
        put(&mut q, 16, 40); // ProtocolDataOffset
        put(&mut q, 20, 512); // ProtocolDataLength
        let mut out = vec![0u8; q.len()];
        if let Some(n) = ioctl(hq, IOCTL_STORAGE_QUERY_PROPERTY, &q, &mut out) {
            let off = 8 + u32le(&out, 8 + 16) as usize;
            // offset do driver tra ve: kiem tra ca do dai bo dem, tranh panic luong cam bien
            if n >= off + 192 && off + 512 <= out.len() {
                let s = &out[off..off + 512];
                d.critical = s[0];
                let k = u16le(s, 1);
                if k > 200 && k < 450 {
                    d.temp = Some(k as f32 - 273.0);
                }
                d.spare_pct = Some(s[3]);
                d.used_pct = Some(s[5]);
                d.written_tb = Some(u64le(s, 48) as f32 * 512_000.0 / 1e12);
                d.hours = Some(u64le(s, 128));
                d.media_errors = Some(u64le(s, 160));
            }
        }
    }
    Some(d)
}

/// O dia vat ly 0..15 kem cac phan vung (ky tu o, dung luong)
pub fn scan(vols: &[(char, f32, f32)]) -> Vec<Disk> {
    let mut disks: Vec<Disk> = (0..16).filter_map(read_disk).collect();
    for &(letter, total, used) in vols {
        let Some(h) = open(&format!(r"\\.\{letter}:"), 0) else { continue };
        let mut b = [0u8; 64];
        if ioctl(&h, IOCTL_VOLUME_GET_VOLUME_DISK_EXTENTS, &[], &mut b).is_some() && u32le(&b, 0) >= 1 {
            let n = u32le(&b, 8);
            if let Some(d) = disks.iter_mut().find(|d| d.index == n) {
                d.volumes.push((letter, total, used));
            }
        }
    }
    disks.retain(|d| !d.model.is_empty());
    disks
}

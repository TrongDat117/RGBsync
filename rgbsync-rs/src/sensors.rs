//! Cam bien: CPU/RAM (sysinfo), GPU (NVML), nhiet CPU (MSR qua PawnIO).

use crate::pawnio::IntelMsr;
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use crate::disks::Disk;
use parking_lot::RwLock;
use std::collections::VecDeque;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub cpu_name: String,
    pub cpu_load: Option<f32>,
    pub cpu_clock: Option<u64>,
    pub cpu_temp: Option<f32>,
    pub ram_load: Option<f32>,
    pub ram_used_gb: Option<f32>,
    pub ram_total_gb: Option<f32>,
    pub gpu_name: String,
    pub gpu_temp: Option<f32>,
    pub gpu_load: Option<f32>,
    pub gpu_fan: Option<f32>,
    pub gpu_power: Option<f32>,
    pub gpu_clock: Option<u32>,
    pub gpu_mem_used: Option<f32>,
    pub gpu_mem_total: Option<f32>,
    pub cpu_temp_err: String,
    /// nhiet tung thanh RAM (cam bien TSOD tren DIMM, can quyen Admin)
    pub ram_temps: Vec<f32>,
    /// mang: MB/s nhan / gui (tong cac card)
    pub net_down: Option<f32>,
    pub net_up: Option<f32>,
    /// quat tren main (RPM) theo superio::FAN_NAMES; None = cong tat
    pub fans: [Option<f32>; 6],
    pub fan_err: String,
}

/// 1 mau lich su moi giay (NaN = khong co)
#[derive(Clone, Copy, Debug)]
pub struct Sample {
    pub cpu_t: f32,
    pub gpu_t: f32,
    pub cpu_l: f32,
    pub gpu_l: f32,
    pub ram_l: f32,
    pub ram_t: f32,
    /// nhiet tung o dia theo so thu tu PhysicalDrive
    pub disk_t: [f32; 8],
}

/// Giu 10 phut
pub const HIST_LEN: usize = 600;

/// Chuong trinh an RAM: (ten, MB, so tien trinh)
pub type Proc = (String, f32, u32);

#[derive(Default)]
pub struct Extra {
    pub hist: VecDeque<Sample>,
    pub disks: Vec<Disk>,
    pub procs: Vec<Proc>,
}

pub struct Sensors {
    pub snap: Arc<RwLock<Snapshot>>,
    pub extra: Arc<RwLock<Extra>>,
    /// giao dien dang mo trang Cam bien -> doc danh sach tien trinh
    pub want_detail: Arc<AtomicBool>,
    stop: Arc<AtomicBool>,
}

impl Sensors {
    pub fn start() -> Self {
        let snap = Arc::new(RwLock::new(Snapshot::default()));
        let extra = Arc::new(RwLock::new(Extra::default()));
        let stop = Arc::new(AtomicBool::new(false));
        let want = Arc::new(AtomicBool::new(false));
        let (s2, e2, st2, w2) = (snap.clone(), extra.clone(), stop.clone(), want.clone());
        std::thread::Builder::new()
            .name("sensors".into())
            .spawn(move || run(s2, e2, st2, w2))
            .ok();
        Self { snap, extra, want_detail: want, stop }
    }

    pub fn get(&self) -> Snapshot {
        self.snap.read().clone()
    }
}

impl Drop for Sensors {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

fn volumes(dl: &mut Option<sysinfo::Disks>) -> Vec<(char, f32, f32)> {
    if dl.is_none() {
        *dl = sysinfo::Disks::new_with_refreshed_list().ok();
    }
    let Some(dl) = dl.as_mut() else { return vec![] };
    dl.refresh(true);
    dl.iter()
        .filter_map(|d| {
            let l = d.mount_point().to_string_lossy().chars().next()?;
            let tot = d.total_space() as f32 / 1e9;
            (tot > 0.0).then(|| (l, tot, tot - d.available_space() as f32 / 1e9))
        })
        .collect()
}

fn top_procs(sys: &mut sysinfo::System) -> Vec<Proc> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory());
    let mut m: std::collections::HashMap<String, (f32, u32)> = Default::default();
    for p in sys.processes().values() {
        let name = p.name().to_string_lossy().trim_end_matches(".exe").to_string();
        let e = m.entry(name).or_default();
        e.0 += p.memory() as f32 / 1048576.0;
        e.1 += 1;
    }
    let mut v: Vec<Proc> = m.into_iter().map(|(k, (mb, n))| (k, mb, n)).collect();
    v.sort_by(|a, b| b.1.total_cmp(&a.1));
    v.truncate(5);
    v
}

fn run(snap: Arc<RwLock<Snapshot>>, extra: Arc<RwLock<Extra>>, stop: Arc<AtomicBool>, want: Arc<AtomicBool>) {
    use sysinfo::{CpuRefreshKind, MemoryRefreshKind, RefreshKind, System};
    let mut dl: Option<sysinfo::Disks> = None;
    let mut tick: u64 = 0;
    let Ok(mut sys) = System::new_with_specifics(
        RefreshKind::nothing()
            .with_cpu(CpuRefreshKind::nothing().with_usage().with_frequency())
            .with_memory(MemoryRefreshKind::nothing().with_ram()),
    ) else {
        return;
    };
    let nvml = Nvml::init().ok();
    let msr = IntelMsr::open();
    {
        let mut s = snap.write();
        sys.refresh_cpu_all();
        s.cpu_name = sys.cpus().first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
        if let Some(n) = &nvml
            && let Ok(d) = n.device_by_index(0) {
                s.gpu_name = d.name().unwrap_or_default();
            }
        if let Err(e) = &msr {
            s.cpu_temp_err = e.to_string();
            crate::config::log(&format!("MSR: {e}"));
        }
    }
    let msr = msr.ok();
    let fan_chip = crate::superio::IteFans::open();
    match &fan_chip {
        Ok(f) => {
            let r = f.rpm();
            crate::config::log(&format!("SuperIO 0x{:04X}: {:?}", f.chip, r));
        }
        Err(e) => {
            crate::config::log(&format!("SuperIO: {e:#}"));
            snap.write().fan_err = e.to_string();
        }
    }
    let fan_chip = fan_chip.ok();
    let mut ts = RamTs::open();
    let dev = nvml.as_ref().and_then(|n| n.device_by_index(0).ok());
    let mut nets = sysinfo::Networks::new_with_refreshed_list().ok();
    let mut net_t = std::time::Instant::now();
    while !stop.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(1000));
        sys.refresh_cpu_all();
        sys.refresh_memory();
        let mut s = snap.read().clone();
        s.cpu_load = Some(sys.global_cpu_usage());
        s.cpu_clock = sys.cpus().iter().map(|c| c.frequency()).max();
        let (used, total) = (sys.used_memory() as f32, sys.total_memory() as f32);
        if total > 0.0 {
            s.ram_load = Some(used * 100.0 / total);
            s.ram_used_gb = Some(used / 1073741824.0);
            s.ram_total_gb = Some(total / 1073741824.0);
        }
        s.cpu_temp = msr.as_ref().and_then(|m| m.package_temp());
        if let Some(f) = &fan_chip {
            s.fans = f.rpm();
        }
        let dt = net_t.elapsed().as_secs_f32().max(0.2);
        net_t = std::time::Instant::now();
        if let Some(n) = nets.as_mut() {
            n.refresh(true);
            let (rx, tx) = n.iter().fold((0u64, 0u64), |a, (_, n)| (a.0 + n.received(), a.1 + n.transmitted()));
            s.net_down = Some(rx as f32 / dt / 1048576.0);
            s.net_up = Some(tx as f32 / dt / 1048576.0);
        }
        if let Some(d) = &dev {
            s.gpu_temp = d.temperature(TemperatureSensor::Gpu).ok().map(|v| v as f32);
            s.gpu_load = d.utilization_rates().ok().map(|u| u.gpu as f32);
            s.gpu_fan = d.fan_speed(0).ok().map(|v| v as f32);
            s.gpu_power = d.power_usage().ok().map(|mw| mw as f32 / 1000.0);
            s.gpu_clock = d.clock_info(Clock::Graphics).ok();
            if let Ok(m) = d.memory_info() {
                s.gpu_mem_used = Some(m.used as f32 / 1073741824.0);
                s.gpu_mem_total = Some(m.total as f32 / 1073741824.0);
            }
        }
        // nhiet RAM: 5 s / lan
        if tick.is_multiple_of(5)
            && let Some(r) = ts.as_mut() {
                s.ram_temps = r.read();
            }
        // o dia: 10 s / lan (IOCTL nhe)
        if tick.is_multiple_of(10) {
            let d = crate::disks::scan(&volumes(&mut dl));
            extra.write().disks = d;
        }
        // tien trinh: chi khi dang xem trang Cam bien, 3 s / lan
        if want.load(Ordering::Relaxed) && tick.is_multiple_of(3) {
            let p = top_procs(&mut sys);
            extra.write().procs = p;
        }
        let o = |v: Option<f32>| v.unwrap_or(f32::NAN);
        let mut smp = Sample {
            cpu_t: o(s.cpu_temp),
            gpu_t: o(s.gpu_temp),
            cpu_l: o(s.cpu_load),
            gpu_l: o(s.gpu_load),
            ram_l: o(s.ram_load),
            ram_t: s.ram_temps.iter().copied().reduce(f32::max).unwrap_or(f32::NAN),
            disk_t: [f32::NAN; 8],
        };
        {
            let mut e = extra.write();
            for d in &e.disks {
                if let (Some(t), Some(slot)) = (d.temp, smp.disk_t.get_mut(d.index as usize)) {
                    *slot = t;
                }
            }
            if e.hist.len() >= HIST_LEN {
                e.hist.pop_front();
            }
            e.hist.push_back(smp);
        }
        *snap.write() = s;
        tick += 1;
    }
}

/// Cam bien nhiet tren DIMM DDR4 (TSOD, JEDEC TSE2004): dia chi SMBus 0x18..0x1F theo khe,
/// thanh ghi 0x05 = nhiet do (13 bit bu 2, 1/16 °C). Chi doc, khong ghi gi.
struct RamTs {
    bus: crate::pawnio::Smbus,
    addrs: Vec<u8>,
}

impl RamTs {
    fn open() -> Option<Self> {
        let bus = crate::pawnio::Smbus::open().ok()?;
        let addrs: Vec<u8> = (0x18u8..=0x1F).filter(|&a| Self::temp(&bus, a).is_some()).collect();
        crate::config::log(&format!("RAM TSOD: {:x?}", addrs));
        (!addrs.is_empty()).then_some(Self { bus, addrs })
    }

    fn temp(bus: &crate::pawnio::Smbus, a: u8) -> Option<f32> {
        let w = bus.read_word_data(a, 0x05).ok()?;
        if w == 0xFFFF || w == 0 {
            return None;
        }
        // SMBus tra byte thap truoc, TSOD gui MSB truoc -> dao byte
        let raw = w.swap_bytes() & 0x1FFF;
        let v = if raw & 0x1000 != 0 { raw as i32 - 0x2000 } else { raw as i32 } as f32 / 16.0;
        (5.0..110.0).contains(&v).then_some(v)
    }

    fn read(&mut self) -> Vec<f32> {
        self.addrs.iter().filter_map(|&a| Self::temp(&self.bus, a)).collect()
    }
}
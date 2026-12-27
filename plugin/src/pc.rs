//! What this PC is, and how many can play on it in split screen. The game and the PartyUp Manager both
//! have this file, so they always say the same. What's found out stays on this PC.
//!
//! Every player besides you plays on a hidden copy of the game (split/), so what counts is how many
//! copies fit. The numbers below were measured with four players at 1080p. Once a match in split screen
//! was played, what really happened there counts more than they do.

use serde_json::{json, Value};
use std::path::Path;

/// The most that split screen can have.
pub const MOST: usize = 4;

/// Sizes in MB.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pc {
    pub card: String,
    pub driver: String,
    /// The graphics card's own memory.
    pub graphics: u32,
    /// It has little or none of its own and uses the PC's.
    pub shared: bool,
    /// Without what the graphics card keeps for itself.
    pub memory: u32,
    pub cores: u32,
    pub kind: Kind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum Kind {
    #[default]
    Pc,
    SteamDeck,
    SteamMachine,
    /// A small PC with a controller around its screen, from anybody else.
    Handheld,
    /// Another kind of processor, which would have to translate the game.
    Arm,
}

/// What there isn't enough of for one more player.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Short {
    Memory,
    Graphics,
    Processor,
    /// It was tried, and it was too slow.
    Speed,
}

impl Short {
    pub fn word(self) -> &'static str {
        match self {
            Short::Memory => "memory",
            Short::Graphics => "graphics",
            Short::Processor => "processor",
            Short::Speed => "speed",
        }
    }
}

/// How many can play, and why not one more.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Room {
    pub players: usize,
    pub short: Option<Short>,
}

/// In memory and on the graphics card, with textures at their lowest: your own game, and one more copy.
const YOURS: (u32, u32) = (4700, 2000);
const EACH: (u32, u32) = (2600, 1150);
/// What the system and everything else need. Steam's Game Mode is smaller than a desktop.
const SYSTEM: u32 = 3000;
const GAME_MODE: u32 = 2000;

impl Pc {
    /// The same for as long as nothing in it is replaced.
    pub fn mark(&self) -> String {
        format!("{}|{}|{}|{}", self.card, self.graphics / 256, self.memory.div_ceil(512), self.cores)
    }

    fn fits(&self, players: u32) -> Result<(), Short> {
        let more = players - 1;
        let system = if matches!(self.kind, Kind::SteamDeck | Kind::SteamMachine) { GAME_MODE } else { SYSTEM };
        let (memory, graphics) = (YOURS.0 + more * EACH.0 + system, YOURS.1 + more * EACH.1);
        if self.shared {
            if memory + graphics > self.memory + self.graphics {
                return Err(Short::Memory);
            }
        } else if memory > self.memory {
            return Err(Short::Memory);
        } else if graphics > self.graphics / 10 * 9 {
            // Windows keeps a part of it.
            return Err(Short::Graphics);
        }
        // Each game keeps one core busy, and all of them together share the rest.
        if players + 2 > self.cores {
            return Err(Short::Processor);
        }
        Ok(())
    }

    pub fn room(&self, used: Option<&Used>) -> Room {
        let used = used.filter(|u| u.pc == self.mark());
        let most = if self.kind == Kind::SteamDeck { 2 } else { MOST };
        let mut room = Room { players: 1, short: None };
        while room.players < most && room.short.is_none() {
            match self.fits(room.players as u32 + 1) {
                Ok(()) => room.players += 1,
                Err(short) => room.short = Some(short),
            }
        }
        if let Some(u) = used {
            if u.fine > room.players {
                room = Room { players: u.fine.min(MOST), short: room.short.filter(|_| u.fine < MOST) };
            }
            if u.hard > 1 && u.hard <= room.players + 1 {
                room = Room { players: u.hard - 1, short: Some(Short::Speed) };
            }
        }
        room
    }
}

/// What split screen really needed on this PC, from the matches so far.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Used {
    pub pc: String,
    /// The most players a match went well with, and the fewest it was too slow with. 0: none yet.
    pub fine: usize,
    pub hard: usize,
    /// In the last match: how many there were, what your game and the largest copy needed, and how many
    /// pictures a second the slowest one had.
    pub players: usize,
    pub memory: [u32; 2],
    pub graphics: [u32; 2],
    pub speed: u32,
    /// How far the copies had to go down for that (split/room.rs), and with which graphics settings.
    pub step: usize,
    pub settings: u32,
}

/// What a match in split screen was like.
pub struct Match {
    pub players: usize,
    pub memory: [u32; 2],
    pub graphics: [u32; 2],
    pub speed: u32,
}

/// Fewer pictures a second than this, with everything turned down, isn't fun.
const SLOW: u32 = 28;

pub const USED_FILE: &str = "split-used.json";

impl Used {
    pub fn read(file: &Path) -> Option<Used> {
        let v: Value = serde_json::from_slice(&std::fs::read(file).ok()?).ok()?;
        let n = |name: &str| v[name].as_u64().unwrap_or(0) as u32;
        let two = |name: &str| std::array::from_fn(|i| v[name][i].as_u64().unwrap_or(0) as u32);
        let used = Used { pc: v["pc"].as_str()?.into(), fine: n("fine") as usize, hard: n("hard") as usize, players: n("players") as usize, memory: two("memory"), graphics: two("graphics"), speed: n("speed"), step: n("step") as usize, settings: n("settings") };
        Some(used).filter(|u| u.fine <= MOST && u.hard <= MOST && u.players <= MOST && u.step <= 2)
    }

    pub fn text(&self) -> String {
        json!({ "pc": self.pc, "fine": self.fine, "hard": self.hard, "players": self.players, "memory": self.memory, "graphics": self.graphics, "speed": self.speed, "step": self.step, "settings": self.settings }).to_string()
    }

    /// After a match on this PC.
    pub fn add(self, pc: &Pc, m: &Match) -> Used {
        let mut u = if self.pc == pc.mark() { self } else { Used { pc: pc.mark(), ..Default::default() } };
        (u.players, u.memory, u.graphics, u.speed) = (m.players, m.memory, m.graphics, m.speed);
        if m.speed >= SLOW {
            u.fine = u.fine.max(m.players);
            u.hard = if u.hard <= m.players { 0 } else { u.hard };
        } else if m.players > 2 {
            // Two is what split screen is there for. Slow or not, that's up to them.
            u.hard = if u.hard == 0 { m.players } else { u.hard.min(m.players) };
            u.fine = u.fine.min(m.players - 1);
        }
        u
    }
}

/// How much memory for textures everybody gets, in MB: yours if it has to go down, and each copy's.
/// `budget` is what Windows lets the game use, and `yours` what your game really uses for them.
pub fn textures(budget: u32, players: usize, yours: u32) -> (Option<u32>, u32) {
    let more = players.max(2) as u32 - 1;
    // Whoever just joined can hold on to a lot more until the next map, so with three and four some is left over.
    let left = budget.saturating_sub(1400 + 900 * more + 350 * (more - 1));
    let each = (left / (more + 2)).clamp(LEAST_TEXTURES, 1000);
    let rest = left.saturating_sub(each * more).max(600);
    // Two always fit next to each other, so yours only change for three and four.
    (Some(rest).filter(|r| more > 1 && yours > *r), each)
}

/// A copy with less than this shows blurry walls.
pub const LEAST_TEXTURES: u32 = 250;

/// The graphics settings of a hidden copy: the most it gets of each. Its picture is half of the screen or less,
/// so nobody sees the difference, and together this saves 0.9 GB of memory and 1 GB on the graphics card
/// for each. Marks on things cost the most of that. `high`: the lines in its picture.
pub fn copy_settings(high: u32, textures: u32) -> [(&'static str, u32); 11] {
    let big = high > 800;
    [
        ("stream_memory", textures * 1000),
        ("shadow_depthres", 512),
        ("shadow_maxdynamic", 1),
        ("csm_cascade_res", if big { 1024 } else { 512 }),
        ("r_hbaoenabled", 0),
        ("r_decals", 64),
        ("r_createmodeldecals", 0),
        ("modeldecals_forceAllowed", 0),
        ("cl_ragdoll_maxcount", 2),
        ("mat_forceaniso", if big { 8 } else { 4 }),
        ("particle_cpu_level", 1),
    ]
}

// ---------------------------------------------------------------- finding out

/// Which device this is, by what its maker wrote into it.
fn kind(maker: &str, model: &str, arm: bool) -> Kind {
    let (maker, name) = (maker.to_ascii_lowercase(), model.to_ascii_lowercase());
    let starts = |all: &[&str]| all.iter().any(|a| name.starts_with(a));
    match model {
        _ if arm => Kind::Arm,
        "Jupiter" | "Galileo" => Kind::SteamDeck,
        "Fremont" => Kind::SteamMachine,
        // ROG Ally, Legion Go, Claw, and the makers of nothing else.
        _ if starts(&["rog ally", "rog xbox ally", "rc71", "rc72", "rc73", "legion go", "83e1", "83l3", "83n0", "83n1", "83n6", "83q2", "83q3", "claw"]) => Kind::Handheld,
        _ if ["ayaneo", "ayn", "ayadevice", "gpd", "onexplayer", "one-netbook"].iter().any(|m| maker.starts_with(m)) && !name.contains("mini pc") => Kind::Handheld,
        _ => Kind::Pc,
    }
}

/// For the test kit: a file with `<name>=<value>` lines, for a PC it doesn't have.
fn pretend(mut pc: Pc) -> Pc {
    let Some(file) = std::env::var_os("PARTYUP_TEST_PC") else { return pc };
    let text = std::fs::read_to_string(file).unwrap_or_default();
    let (mut maker, mut model, mut arm) = (String::new(), String::new(), false);
    for (name, value) in text.lines().filter_map(|l| l.split_once('=')) {
        let n = value.parse().unwrap_or(0);
        match name {
            "card" => pc.card = value.into(),
            "driver" => pc.driver = value.into(),
            "graphics" => pc.graphics = n,
            "shared" => pc.shared = n == 1,
            "memory" => pc.memory = n,
            "cores" => pc.cores = n,
            "maker" => maker = value.into(),
            "model" => model = value.into(),
            "arm" => arm = n == 1,
            _ => {}
        }
    }
    if !maker.is_empty() || !model.is_empty() || arm {
        pc.kind = kind(&maker, &model, arm);
    }
    pc
}

/// Takes a moment: the graphics card's driver has to start for it.
pub fn look() -> Pc {
    let mut pc = basics();
    imp::card(&mut pc);
    pretend(pc)
}

/// Everything but the graphics card. That's quick.
pub fn basics() -> Pc {
    pretend(Pc { memory: imp::memory(), cores: imp::cores(), kind: device(), ..Default::default() })
}

/// Only what kind of device it is.
pub fn device() -> Kind {
    let (maker, model, arm) = imp::names();
    pretend(Pc { kind: kind(&maker, &model, arm), ..Default::default() }).kind
}

#[cfg(windows)]
mod imp {
    use super::Pc;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    use windows_sys::core::GUID;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32};
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows_sys::Win32::System::SystemInformation::*;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain([0]).collect()
    }

    fn text(s: &[u16]) -> String {
        String::from_utf16_lossy(&s[..s.iter().position(|c| *c == 0).unwrap_or(s.len())]).trim().to_string()
    }

    pub fn memory() -> u32 {
        let mut m: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        unsafe { GlobalMemoryStatusEx(&mut m) };
        (m.ullTotalPhys >> 20) as u32
    }

    pub fn cores() -> u32 {
        let mut size = 0;
        unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, null_mut(), &mut size) };
        let mut buf = vec![0u64; size as usize / 8 + 1];
        if unsafe { GetLogicalProcessorInformationEx(RelationProcessorCore, buf.as_mut_ptr() as _, &mut size) } == 0 {
            return std::thread::available_parallelism().map_or(1, |n| n.get() as u32);
        }
        // One entry for each core, all with their own length.
        let (mut at, mut count) = (0usize, 0);
        while at < size as usize {
            let entry = unsafe { &*((buf.as_ptr() as *const u8).add(at) as *const SYSTEM_LOGICAL_PROCESSOR_INFORMATION_EX) };
            at += (entry.Size as usize).max(8);
            count += 1;
        }
        count
    }

    fn value(key: &str, name: &str) -> String {
        let mut buf = [0u16; 128];
        let mut size = std::mem::size_of_val(&buf) as u32;
        let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(key).as_ptr(), wide(name).as_ptr(), RRF_RT_REG_SZ, null_mut(), buf.as_mut_ptr() as _, &mut size) };
        if r == 0 { text(&buf) } else { String::new() }
    }

    /// Maker, model, and whether it's an ARM processor, which this program may not notice itself.
    pub fn names() -> (String, String, bool) {
        const BIOS: &str = "HARDWARE\\DESCRIPTION\\System\\BIOS";
        let arm = value("SYSTEM\\CurrentControlSet\\Control\\Session Manager\\Environment", "PROCESSOR_ARCHITECTURE").eq_ignore_ascii_case("ARM64");
        let model = value(BIOS, "SystemProductName");
        // Lenovo's models are numbers, and the name is in another place.
        let family = value(BIOS, "SystemVersion");
        let model = if family.to_ascii_lowercase().starts_with("legion go") { family } else { model };
        (value(BIOS, "SystemManufacturer"), model, arm)
    }

    #[repr(C)]
    struct Desc {
        name: [u16; 128],
        ids: [u32; 4],
        own: usize,
        system: usize,
        shared: usize,
        luid: [u32; 2],
        flags: u32,
    }

    /// A function of one of Windows' objects, by its place in the list.
    unsafe fn method<F: Copy>(object: *mut c_void, n: usize) -> F {
        std::mem::transmute_copy(&*(*(object as *const *const usize)).add(n))
    }

    unsafe fn release(object: *mut c_void) {
        let release: unsafe extern "system" fn(*mut c_void) -> u32 = method(object, 2);
        release(object);
    }

    unsafe fn function<F: Copy>(library: &str, name: &std::ffi::CStr) -> Option<F> {
        // Windows' own, or Proton's in its place. Never one that lies next to the game.
        let h = LoadLibraryExW(wide(library).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32);
        if h.is_null() {
            return None;
        }
        GetProcAddress(h, name.as_ptr() as _).map(|f| std::mem::transmute_copy(&f))
    }

    const FACTORY: GUID = GUID { data1: 0x770aae78, data2: 0xf26f, data3: 0x4dba, data4: [0xa8, 0x29, 0x25, 0x3c, 0x83, 0xd1, 0xb3, 0x87] };
    const DXGI_DEVICE: GUID = GUID { data1: 0x54ec77fa, data2: 0x1377, data3: 0x44e6, data4: [0x8c, 0x32, 0x88, 0xfd, 0x5f, 0x44, 0xc8, 0x4c] };
    const SOFTWARE: u32 = 2;

    pub fn card(pc: &mut Pc) {
        unsafe {
            let Some(make) = function::<unsafe extern "system" fn(*const GUID, *mut *mut c_void) -> i32>("dxgi.dll", c"CreateDXGIFactory1") else { return };
            let mut factory = null_mut();
            if make(&FACTORY, &mut factory) < 0 || factory.is_null() {
                return;
            }
            // The game draws on the strongest one, and so does everybody else's copy.
            let mut best: Option<(*mut c_void, Desc)> = None;
            for i in 0..16u32 {
                let next: unsafe extern "system" fn(*mut c_void, u32, *mut *mut c_void) -> i32 = method(factory, 12);
                let mut adapter = null_mut();
                if next(factory, i, &mut adapter) < 0 || adapter.is_null() {
                    break;
                }
                let about: unsafe extern "system" fn(*mut c_void, *mut Desc) -> i32 = method(adapter, 10);
                let mut d: Desc = std::mem::zeroed();
                let real = about(adapter, &mut d) >= 0 && d.flags & SOFTWARE == 0;
                if real && best.as_ref().is_none_or(|(_, b)| d.own > b.own) {
                    if let Some((old, _)) = best.replace((adapter, d)) {
                        release(old);
                    }
                } else {
                    release(adapter);
                }
            }
            if let Some((adapter, d)) = best {
                pc.card = text(&d.name);
                pc.shared = unified(adapter).unwrap_or(d.own < 1 << 30);
                // Proton counts the PC's own memory there.
                let proton = std::env::var_os("STEAM_COMPAT_DATA_PATH").is_some();
                pc.graphics = if pc.shared && proton { 0 } else { (d.own >> 20) as u32 };
                let supports: unsafe extern "system" fn(*mut c_void, *const GUID, *mut i64) -> i32 = method(adapter, 9);
                let mut v = 0i64;
                if supports(adapter, &DXGI_DEVICE, &mut v) >= 0 {
                    pc.driver = format!("{}.{}.{}.{}", v >> 48 & 0xffff, v >> 32 & 0xffff, v >> 16 & 0xffff, v & 0xffff);
                }
                release(adapter);
            }
            release(factory);
        }
    }

    /// Does it work in the PC's own memory? Direct3D knows.
    unsafe fn unified(adapter: *mut c_void) -> Option<bool> {
        type Create = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, u32, *const i32, u32, u32, *mut *mut c_void, *mut i32, *mut *mut c_void) -> i32;
        let create: Create = function("d3d11.dll", c"D3D11CreateDevice")?;
        let mut device = null_mut();
        if create(adapter, 0, null_mut(), 0, null(), 0, 7, &mut device, null_mut(), null_mut()) < 0 || device.is_null() {
            return None;
        }
        let feature: unsafe extern "system" fn(*mut c_void, i32, *mut c_void, u32) -> i32 = method(device, 33);
        let mut options = [0u32; 8];
        let ok = feature(device, 14, options.as_mut_ptr() as _, 32) >= 0;
        release(device);
        ok.then_some(options[7] != 0)
    }
}

#[cfg(not(windows))]
mod imp {
    use super::Pc;
    use std::ffi::{c_char, c_void, CStr};
    use std::fs::read_to_string;
    use std::ptr::{null, null_mut};

    pub fn memory() -> u32 {
        let text = read_to_string("/proc/meminfo").unwrap_or_default();
        text.lines().find_map(|l| l.strip_prefix("MemTotal:")?.trim().split(' ').next()?.parse::<u64>().ok()).map_or(0, |kb| (kb >> 10) as u32)
    }

    pub fn cores() -> u32 {
        // Two threads of one core have the same list.
        let list = |i: usize| read_to_string(format!("/sys/devices/system/cpu/cpu{i}/topology/thread_siblings_list")).ok();
        let all: std::collections::HashSet<String> = (0..512).map_while(list).collect();
        if all.is_empty() { std::thread::available_parallelism().map_or(1, |n| n.get() as u32) } else { all.len() as u32 }
    }

    pub fn names() -> (String, String, bool) {
        let read = |n: &str| read_to_string(format!("/sys/devices/virtual/dmi/id/{n}")).unwrap_or_default().trim().to_string();
        let tree = read_to_string("/proc/device-tree/model").unwrap_or_default().trim_end_matches('\0').to_string();
        let (maker, model, version) = (read("sys_vendor"), read("product_name"), read("product_version"));
        let model = if version.to_ascii_lowercase().starts_with("legion go") { version } else { model };
        let maker = if maker.is_empty() { tree } else { maker };
        // This program is for x64, and runs translated there. The system still says what it is.
        let arch = read_to_string("/proc/sys/kernel/arch").unwrap_or_default();
        (maker, model, cfg!(target_arch = "aarch64") || arch.trim() == "aarch64")
    }

    unsafe fn function<F: Copy>(library: *mut c_void, name: &CStr) -> Option<F> {
        let f = libc::dlsym(library, name.as_ptr());
        (!f.is_null()).then(|| std::mem::transmute_copy(&f))
    }

    #[repr(C)]
    struct Create {
        kind: u32,
        next: *const c_void,
        flags: u32,
        about: *const c_void,
        layers: u32,
        layer_names: *const *const c_char,
        extensions: u32,
        extension_names: *const *const c_char,
    }

    pub fn card(pc: &mut Pc) {
        unsafe {
            let vulkan = libc::dlopen(c"libvulkan.so.1".as_ptr(), libc::RTLD_NOW);
            if !vulkan.is_null() {
                ask(vulkan, pc);
            }
        }
        // The same as the game under Proton: what's kept for it isn't counted, and is missing in the memory.
        if pc.shared {
            pc.graphics = 0;
        } else if pc.graphics == 0 {
            let own = |i: u32| read_to_string(format!("/sys/class/drm/card{i}/device/mem_info_vram_total")).ok()?.trim().parse::<u64>().ok();
            pc.graphics = (0..8).filter_map(own).max().map_or(0, |b| (b >> 20) as u32);
        }
    }

    unsafe fn ask(vulkan: *mut c_void, pc: &mut Pc) -> Option<()> {
        let create: unsafe extern "C" fn(*const Create, *const c_void, *mut *mut c_void) -> i32 = function(vulkan, c"vkCreateInstance")?;
        let devices: unsafe extern "C" fn(*mut c_void, *mut u32, *mut *mut c_void) -> i32 = function(vulkan, c"vkEnumeratePhysicalDevices")?;
        let about: unsafe extern "C" fn(*mut c_void, *mut u64) = function(vulkan, c"vkGetPhysicalDeviceProperties")?;
        let memory: unsafe extern "C" fn(*mut c_void, *mut u64) = function(vulkan, c"vkGetPhysicalDeviceMemoryProperties")?;
        let destroy: unsafe extern "C" fn(*mut c_void, *const c_void) = function(vulkan, c"vkDestroyInstance")?;
        let info = Create { kind: 1, next: null(), flags: 0, about: null(), layers: 0, layer_names: null(), extensions: 0, extension_names: null() };
        let mut instance = null_mut();
        if create(&info, null(), &mut instance) != 0 {
            return None;
        }
        let (mut count, mut all) = (8u32, [null_mut(); 8]);
        if devices(instance, &mut count, all.as_mut_ptr()) >= 0 {
            for device in all.into_iter().take(count as usize) {
                // Larger than what they write: VkPhysicalDeviceProperties and VkPhysicalDeviceMemoryProperties.
                let (mut p, mut m) = ([0u64; 256], [0u64; 128]);
                about(device, p.as_mut_ptr());
                memory(device, m.as_mut_ptr());
                let (p, m) = (p.as_ptr() as *const u8, m.as_ptr() as *const u8);
                let number = |b: *const u8, at: usize| (b.add(at) as *const u32).read_unaligned();
                // 1 built in, 2 a card of its own. 4 is a program that only acts like one.
                let built_in = match number(p, 16) {
                    1 => true,
                    2 => false,
                    _ => continue,
                };
                let heaps = (0..number(m, 260).min(16) as usize).map(|i| 264 + i * 16);
                let own = heaps.filter(|at| number(m, at + 8) & 1 != 0).map(|at| (m.add(at) as *const u64).read_unaligned() >> 20).max().unwrap_or(0) as u32;
                if pc.card.is_empty() || (pc.shared && !built_in) || (pc.shared == built_in && own > pc.graphics) {
                    pc.card = CStr::from_ptr(p.add(20) as *const c_char).to_string_lossy().trim().to_string();
                    pc.driver = number(p, 4).to_string();
                    (pc.shared, pc.graphics) = (built_in, own);
                }
            }
        }
        destroy(instance, null());
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pc(memory: u32, graphics: u32, cores: u32) -> Pc {
        Pc { card: "Card".into(), memory, graphics, cores, ..Default::default() }
    }

    #[test]
    fn how_many_fit() {
        let machine = Pc { kind: Kind::SteamMachine, ..pc(15400, 8192, 6) };
        assert_eq!(machine.room(None), Room { players: 4, short: None });
        let deck = Pc { kind: Kind::SteamDeck, shared: true, ..pc(14600, 1024, 4) };
        assert_eq!(deck.room(None).players, 2);
        assert_eq!(pc(64000, 12000, 12).room(None).players, 4);
        assert_eq!(pc(8000, 8192, 8).room(None), Room { players: 1, short: Some(Short::Memory) });
        assert_eq!(pc(12200, 8192, 8).room(None), Room { players: 2, short: Some(Short::Memory) });
        assert_eq!(pc(32000, 6144, 8).room(None), Room { players: 4, short: None });
        assert_eq!(pc(32000, 4096, 8).room(None), Room { players: 2, short: Some(Short::Graphics) });
        assert_eq!(pc(32000, 8192, 5).room(None), Room { players: 3, short: Some(Short::Processor) });
        assert_eq!(Pc { shared: true, ..pc(31500, 512, 8) }.room(None).players, 4, "a laptop with a lot of memory");
    }

    #[test]
    fn what_happened_counts_more() {
        let pc = pc(12200, 8192, 8);
        let m = |players, speed| Match { players, memory: [4000, 2500], graphics: [2000, 1100], speed };
        let two = Used::default().add(&pc, &m(2, 60));
        assert_eq!((two.fine, two.hard, pc.room(Some(&two)).players), (2, 0, 2));
        let three = two.clone().add(&pc, &m(3, 45));
        assert_eq!(pc.room(Some(&three)), Room { players: 3, short: Some(Short::Memory) }, "it fit after all");
        let slow = three.add(&pc, &m(3, 15));
        assert_eq!(pc.room(Some(&slow)), Room { players: 2, short: Some(Short::Speed) });
        assert_eq!(slow.clone().add(&pc, &m(2, 15)).hard, 3, "two always can");
        assert_eq!(slow.clone().add(&pc, &m(3, 50)).hard, 0);
        assert_eq!(super::tests::pc(12200, 12000, 8).room(Some(&slow)).short, Some(Short::Memory), "another card: it starts over");
        let file = std::env::temp_dir().join(format!("partyup-used-{}.json", std::process::id()));
        std::fs::write(&file, slow.text()).unwrap();
        assert_eq!(Used::read(&file), Some(slow));
        std::fs::write(&file, "{\"pc\":\"a\",\"fine\":9}").unwrap();
        assert_eq!(Used::read(&file), None);
        std::fs::remove_file(file).unwrap();
    }

    #[test]
    fn textures_fit() {
        assert_eq!(textures(11175, 4, 2100), (None, 1000), "plenty");
        assert_eq!(textures(11175, 2, 4000), (None, 1000));
        let (yours, each) = textures(7400, 4, 3000);
        assert!(1400 + yours.unwrap() + 3 * (900 + each) <= 6700 && each > 500, "{yours:?} {each}");
        assert_eq!(textures(7168, 2, 4000), (None, 1000), "two don't pay for that");
        assert_eq!(textures(3500, 2, 4000), (None, 400), "yours stay with two");
        assert_eq!(textures(0, 4, 4000), (Some(600), LEAST_TEXTURES));
    }

    #[test]
    fn devices() {
        for (maker, model, arm, is) in [
            ("Valve", "Jupiter", false, Kind::SteamDeck),
            ("Valve", "Fremont", false, Kind::SteamMachine),
            ("Valve", "Anything", true, Kind::Arm),
            ("ASUSTeK COMPUTER INC.", "ROG Ally RC71L_RC71L", false, Kind::Handheld),
            ("LENOVO", "Legion Go 8APU1", false, Kind::Handheld),
            ("LENOVO", "Legion 5 16IRX9", false, Kind::Pc),
            ("Micro-Star International Co., Ltd.", "Claw 8 AI+ A2VM", false, Kind::Handheld),
            ("AYANEO", "AYANEO 2S", false, Kind::Handheld),
            ("ASUS", "System Product Name", false, Kind::Pc),
            ("Microsoft Corporation", "Surface Pro", true, Kind::Arm),
        ] {
            assert_eq!(kind(maker, model, arm), is, "{maker} {model}");
        }
    }

    /// What it says about the PC it runs on: cargo test this_pc -- --nocapture
    #[test]
    fn this_pc() {
        let pc = look();
        println!("{pc:?} {:?}", pc.room(None));
        assert!(pc.memory > 1000 && pc.cores > 0);
    }
}

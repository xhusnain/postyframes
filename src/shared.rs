use super::chipdata::*;
use super::*;
use std::{
    sync::{
        Condvar, Mutex, OnceLock,
        atomic::{AtomicBool, AtomicU64, AtomicUsize},
    },
    time::{Duration, Instant},
};
use wgpu::{BufferUsages as Use, TextureFormat as Format};

const SOURCE: &str = include_str!("shared.wgsl");
const MOST: usize = 4_400_000;
const LEAST: usize = 260_000;
const TRIAL: &str = "PF_CHIP_TRIAL";
const START: u64 = 60;
const SAY: Duration = Duration::from_secs(5);
const ROOM: usize = 1 << 19;
const FULL: usize = 3 << 20;
pub const SLOTS: usize = 2;

pub fn open() -> bool {
    true
}

static SHARE: AtomicUsize = AtomicUsize::new(SLOTS);

pub fn size(px: usize, aa: usize, cuts: usize) -> (usize, usize) {
    ((px * aa * aa).min(MOST / cuts + MOST / 8) * 72 + FULL * 8, px * 26 + (128 << 20))
}

pub fn share(slots: usize) {
    SHARE.store(slots, Ordering::Relaxed);
}
const LONG: f32 = 0.5;

fn wait<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut c = std::task::Context::from_waker(std::task::Waker::noop());
    loop {
        if let std::task::Poll::Ready(x) = f.as_mut().poll(&mut c) {
            return x;
        }
        std::thread::sleep(Duration::from_micros(50));
    }
}

#[derive(Clone)]
struct Set {
    vis: wgpu::TextureView,
    depth: wgpu::TextureView,
    px: wgpu::TextureView,
}

const STACKED: usize = 0;
const GLOW: usize = 1;
const PANE: usize = 2;
const PANE_DEEP: usize = 3;
const BENT: usize = 4;
const BEHIND: usize = 5;

#[derive(Default)]
struct Common {
    kept: Vec<Sheets>,
    lists: Option<wgpu::Buffer>,
}

#[derive(Default)]
struct Sheets {
    size: (usize, usize),
    sets: Vec<Set>,
    more: [Option<wgpu::TextureView>; 6],
}

struct Slot {
    scene: wgpu::Buffer,
    buffers: [Option<wgpu::Buffer>; 7],
    up: Option<wgpu::Buffer>,
    open: Arc<AtomicU8>,
    held: Held,
}

struct Chip {
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: wgpu::AdapterInfo,
    limits: wgpu::Limits,
    solid: wgpu::RenderPipeline,
    holed: wgpu::RenderPipeline,
    layer: wgpu::RenderPipeline,
    paint: wgpu::ComputePipeline,
    rest: wgpu::ComputePipeline,
    args: wgpu::Buffer,
    stack: wgpu::ComputePipeline,
    finish: wgpu::ComputePipeline,
    shine: wgpu::ComputePipeline,
    groups: [wgpu::BindGroupLayout; 5],
    none: [wgpu::TextureView; 3],
    backdrop: wgpu::ComputePipeline,
    bend: wgpu::ComputePipeline,
    mend: wgpu::ComputePipeline,
    slots: Mutex<Vec<Slot>>,
    free: Condvar,
    most: AtomicUsize,
    room: AtomicUsize,
    common: Mutex<Common>,
    lost: Arc<AtomicBool>,
    ready: f32,
    kept: bool,
    others: Vec<String>,
    spent: [AtomicU64; 3],
}

#[derive(Default)]
pub struct Skins(OnceLock<Option<Fixed>>);

struct Fixed {
    all: wgpu::Buffer,
    first: Vec<u32>,
    mats_at: u32,
}

static BEGUN: Mutex<Option<Instant>> = Mutex::new(None);
static CHIP: OnceLock<Result<Chip, No>> = OnceLock::new();

struct No {
    broken: bool,
    why: String,
}

impl From<String> for No {
    fn from(why: String) -> No {
        No { broken: true, why }
    }
}

pub fn broken() -> bool {
    CHIP.get().is_some_and(|c| c.as_ref().is_err_and(|e| e.broken))
}

fn chip() -> Option<&'static Chip> {
    CHIP.get()?.as_ref().ok()
}

pub fn ready() -> bool {
    CHIP.get_or_init(|| {
        super::STARTS.fetch_add(1, Ordering::SeqCst);
        let (to, from) = std::sync::mpsc::channel();
        if let Ok(mut b) = BEGUN.lock() {
            *b = Some(Instant::now());
        }
        std::thread::spawn(move || {
            let first = std::panic::catch_unwind(Chip::new);
            let made = first.or_else(|_| {
                std::thread::sleep(Duration::from_millis(400));
                std::panic::catch_unwind(Chip::new)
            });
            let _ = to.send(made.unwrap_or_else(|why| {
                let said = why.downcast_ref::<String>().map(String::as_str).or(why.downcast_ref::<&str>().copied()).unwrap_or_default();
                let first: String = said.lines().find(|l| !l.trim().is_empty()).unwrap_or_default().trim().chars().take(200).collect();
                Err(No::from(if first.is_empty() { "its driver broke off".to_string() } else { format!("its driver broke off: {first}") }))
            }));
        });
        let most = patience(START);
        let begun = Instant::now();
        let since = || BEGUN.lock().map_or(None, |b| *b).map_or(0, |b| b.elapsed().as_secs());
        let mut said = false;
        loop {
            if let Ok(done) = from.recv_timeout(Duration::from_millis(250)) {
                return done;
            }
            if !said && begun.elapsed() > SAY {
                said = true;
                eprintln!("Getting the graphics chip ready, only this once. This can take a minute on a busy machine");
            }
            if since() >= most.as_secs() {
                let why = format!("its driver was not ready after {} s", since());
                if super::OURS.load(Ordering::SeqCst) && !in_trial() {
                    write_note("slow", "", &why);
                }
                return Err(No::from(why));
            }
        }
    })
    .is_ok()
}

pub fn told() -> Result<String, String> {
    let c = CHIP.get().ok_or("not asked")?.as_ref().map_err(|e| e.why.clone())?;
    let i = &c.info;
    let driver = [i.driver.as_str(), i.driver_info.as_str()].join(" ");
    let others = if c.others.is_empty() { String::new() } else { format!("\nAlso here, not used: {}", c.others.join("; ")) };
    Ok(format!("{} ({}, {}{}), ready in {:.2} s{}{others}", i.name, kind(i.device_type), way(i.backend), if driver.trim().is_empty() { String::new() } else { format!(", driver {}", driver.trim()) }, c.ready, if c.kept { " with the shaders kept from last time" } else { "" }))
}

pub fn separate() -> bool {
    chip().is_some_and(|c| c.info.device_type == wgpu::DeviceType::DiscreteGpu)
}

fn mark(i: &wgpu::AdapterInfo) -> String {
    let all = [&i.name, &i.driver, &i.driver_info].map(|x| x.as_str()).join("|") + way(i.backend);
    format!("{:016x}", u64::from_le_bytes(seal(all.as_bytes())))
}

fn answer() -> Option<std::path::PathBuf> {
    Some(home()?.join(format!("faster-{}-{:016x}.txt", mark(&chip()?.info), crate::memo::seal())))
}

struct Note {
    good: bool,
    mark: String,
    why: String,
}

fn note() -> Option<std::path::PathBuf> {
    let asked = std::env::var("PF_CHIP").unwrap_or_default();
    Some(home()?.join(format!("tried-{:016x}-{:016x}.txt", u64::from_le_bytes(seal(asked.as_bytes())), crate::memo::seal())))
}

fn noted() -> Option<Note> {
    let p = note()?;
    let text = std::fs::read_to_string(&p).ok()?;
    let mut lines = text.lines();
    let (kind, mark, why) = (lines.next()?, lines.next()?, lines.next().unwrap_or_default());
    let lasts = match kind {
        "good" => u64::MAX,
        "broke" => 86_400,
        "slow" => 3_600,
        _ => return None,
    };
    let old = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?.elapsed().map_or(0, |t| t.as_secs());
    (old < lasts).then(|| Note { good: kind == "good", mark: mark.into(), why: why.into() })
}

fn write_note(kind: &str, mark: &str, why: &str) {
    if let Some(p) = note() {
        let part = p.with_extension(format!("{}.part", std::process::id()));
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(&part, format!("{kind}\n{mark}\n{why}\n")).and_then(|_| std::fs::rename(&part, &p));
    }
}

fn attempt() -> Option<Note> {
    use std::process::{Command, Stdio};
    let begun = Instant::now();
    let mut child = Command::new(std::env::current_exe().ok()?).env(TRIAL, "1").stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    *BEGUN.lock().unwrap_or_else(|e| e.into_inner()) = None;
    let ended = loop {
        match child.try_wait() {
            Ok(Some(how)) => break Some(how),
            Ok(None) if begun.elapsed() < patience(START) => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
        }
    };
    let mut said = String::new();
    let _ = std::io::Read::read_to_string(child.stdout.as_mut()?, &mut said);
    let line = |k: &str| said.lines().find_map(|l| l.strip_prefix(k)).unwrap_or_default().to_string();
    let (kind, why) = match ended {
        None => ("slow", format!("its driver did not finish a test picture within {} s", begun.elapsed().as_secs())),
        Some(how) if !how.success() => ("broke", format!("its driver took a test program down ({how})")),
        _ if said.contains("not ready: ") => ("slow", line("not ready: ")),
        _ => ("good", String::new()),
    };
    let made = Note { good: kind == "good", mark: line("driver: "), why };
    write_note(kind, &made.mark, &made.why);
    *BEGUN.lock().ok()? = Some(Instant::now());
    Some(made)
}

fn tried() -> Result<(wgpu::Adapter, Vec<String>), No> {
    let find = || found().map_err(|why| No { broken: false, why });
    if in_trial() || !super::OURS.load(Ordering::SeqCst) {
        return find();
    }
    let known = noted().or_else(attempt);
    if let Some(n) = known.as_ref().filter(|n| !n.good && n.mark.is_empty()) {
        return Err(n.why.clone().into());
    }
    let got = find()?;
    let now = mark(&got.0.get_info());
    match known.filter(|n| n.mark == now).or_else(attempt) {
        Some(n) if !n.good => Err(n.why.into()),
        _ => Ok(got),
    }
}

fn in_trial() -> bool {
    std::env::var_os(TRIAL).is_some()
}

pub fn settled() -> Option<bool> {
    match std::fs::read_to_string(answer()?).ok()?.trim() {
        "chip" => Some(true),
        "processor" => Some(false),
        _ => None,
    }
}

pub fn settle(quick: bool) {
    if let Some(p) = answer() {
        let _ = p.parent().map(std::fs::create_dir_all);
        let _ = std::fs::write(p, if quick { "chip" } else { "processor" });
    }
}

pub fn spent() -> [f64; 3] {
    chip().map_or([0.0; 3], |c| [0, 1, 2].map(|i| c.spent[i].load(Ordering::Relaxed) as f64 / 1e6))
}

fn kind(t: wgpu::DeviceType) -> &'static str {
    match t {
        wgpu::DeviceType::DiscreteGpu => "separate card",
        wgpu::DeviceType::IntegratedGpu => "built into the processor",
        wgpu::DeviceType::VirtualGpu => "virtual card",
        wgpu::DeviceType::Cpu => "software driver",
        wgpu::DeviceType::Other => "unknown kind",
    }
}

fn way(b: wgpu::Backend) -> &'static str {
    match b {
        wgpu::Backend::Vulkan => "Vulkan",
        wgpu::Backend::Dx12 => "DirectX 12",
        wgpu::Backend::Metal => "Metal",
        _ => "other",
    }
}

fn found() -> Result<(wgpu::Adapter, Vec<String>), String> {
    let asked = std::env::var("PF_CHIP").unwrap_or_default();
    let software = asked.contains("software");
    let ways = [("vulkan", wgpu::Backends::VULKAN), ("dx12", wgpu::Backends::DX12), ("metal", wgpu::Backends::METAL)];
    let named = ways.iter().any(|w| asked.contains(w.0));
    let mut seen = vec![];
    for (name, backends) in ways {
        if named && !asked.contains(name) || !named && name == "dx12" || !wgpu::Instance::enabled_backend_features().contains(backends) {
            continue;
        }
        let mut d = wgpu::InstanceDescriptor::new_without_display_handle();
        d.backends = backends;
        d.flags = wgpu::InstanceFlags::empty();
        d.memory_budget_thresholds.for_resource_creation = Some(90);
        let all = wait(wgpu::Instance::new(d).enumerate_adapters(backends));
        let mut good = vec![];
        for a in all {
            let i = a.get_info();
            let low = i.name.to_lowercase();
            let soft = i.device_type == wgpu::DeviceType::Cpu || ["llvmpipe", "swiftshader", "lavapipe", "basic render", "softpipe"].iter().any(|w| low.contains(w));
            let rank = match i.device_type {
                _ if soft => 9,
                wgpu::DeviceType::DiscreteGpu => 0,
                wgpu::DeviceType::VirtualGpu => 1,
                wgpu::DeviceType::IntegratedGpu => 2,
                _ => 8,
            };
            let (l, down) = (a.limits(), a.get_downlevel_capabilities().flags);
            let needs = wgpu::DownlevelFlags::COMPUTE_SHADERS | wgpu::DownlevelFlags::VERTEX_STORAGE | wgpu::DownlevelFlags::FRAGMENT_WRITABLE_STORAGE | wgpu::DownlevelFlags::FRAGMENT_STORAGE;
            let able = down.contains(needs) && l.max_storage_buffers_per_shader_stage >= 8 && l.max_storage_buffer_binding_size >= 128 << 20 && l.max_texture_dimension_2d >= 8192;
            seen.push(format!("{} ({}, {}{})", i.name, kind(i.device_type), way(i.backend), if able { "" } else { ", too old" }));
            if able && (soft && software || !software && rank < 8) {
                good.push((rank, a));
            }
        }
        good.sort_by_key(|g| g.0);
        if let Some(g) = good.into_iter().next() {
            let i = g.1.get_info();
            let used = format!("{} ({}, {})", i.name, kind(i.device_type), way(i.backend));
            seen.retain(|s| *s != used);
            return Ok((g.1, seen));
        }
    }
    Err(if seen.is_empty() { if cfg!(windows) && !named { "no Vulkan driver answered" } else { "no graphics driver answered" }.into() } else { format!("nothing usable among: {}", seen.join("; ")) })
}

fn seal(x: &[u8]) -> [u8; 8] {
    x.iter().fold(0xcbf29ce484222325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100000001b3)).to_le_bytes()
}

fn sealed(mut all: Vec<u8>) -> Option<Vec<u8>> {
    let end = all.len().checked_sub(8)?;
    let mark = all.split_off(end);
    (seal(&all) == mark[..]).then_some(all)
}

fn keep(to: &std::path::Path, data: &[u8]) {
    let part = to.with_extension(format!("{}.part", std::process::id()));
    let made = to.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok());
    if !made || std::fs::write(&part, [data, &seal(data)].concat()).and_then(|_| std::fs::rename(&part, to)).is_err() {
        let _ = std::fs::remove_file(&part);
    }
}

impl Chip {
    fn new() -> Result<Chip, No> {
        let start = Instant::now();
        if std::env::var("PF_DRAW").is_ok_and(|v| v == "no-chip") {
            return Err(No { broken: false, why: "it is switched off".into() });
        }
        if std::env::var("PF_DRAW").is_ok_and(|v| v == "chip-hangs") {
            std::thread::sleep(patience(START) * 100);
        }
        let breaks = |when: &str| in_trial() && std::env::var("PF_DRAW").is_ok_and(|v| v == when);
        if breaks("chip-breaks-early") {
            std::process::abort();
        }
        let (adapter, others) = tried()?;
        if !in_trial() && std::env::var("PF_DRAW").is_ok_and(|v| v == "chip-hangs-late") {
            std::thread::sleep(patience(START) * 100);
        }
        static BROKE: AtomicBool = AtomicBool::new(false);
        if !in_trial() && std::env::var("PF_DRAW").is_ok_and(|v| v == "chip-breaks-loud" || v == "chip-breaks-once" && !BROKE.swap(true, Ordering::SeqCst)) {
            panic!("no room for {} pictures", 3);
        }
        if in_trial() {
            println!("driver: {}", mark(&adapter.get_info()));
        }
        if breaks("chip-breaks") {
            std::process::abort();
        }
        let keeps = adapter.features() & wgpu::Features::PIPELINE_CACHE;
        let (info, limits) = (adapter.get_info(), adapter.limits());
        let (device, queue) = wait(adapter.request_device(&wgpu::DeviceDescriptor { required_limits: limits.clone(), required_features: keeps, memory_hints: wgpu::MemoryHints::MemoryUsage, ..Default::default() })).map_err(|e| e.to_string())?;
        let lost = Arc::new(AtomicBool::new(false));
        let (a, b) = (lost.clone(), lost.clone());
        device.set_device_lost_callback(move |_, _| a.store(true, Ordering::SeqCst));
        device.on_uncaptured_error(Arc::new(move |_| b.store(true, Ordering::SeqCst)));
        let guards = [wgpu::ErrorFilter::Internal, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation].map(|f| device.push_error_scope(f));
        let module = unsafe { device.create_shader_module_trusted(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SOURCE.into()) }, wgpu::ShaderRuntimeChecks::unchecked()) };
        let (v, f, c) = (wgpu::ShaderStages::VERTEX, wgpu::ShaderStages::FRAGMENT, wgpu::ShaderStages::COMPUTE);
        let buffer = |uniform: bool, read_only: bool| wgpu::BindingType::Buffer { ty: if uniform { wgpu::BufferBindingType::Uniform } else { wgpu::BufferBindingType::Storage { read_only } }, has_dynamic_offset: false, min_binding_size: None };
        let picture = |sample_type| wgpu::BindingType::Texture { sample_type, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false };
        let to = wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: Format::Rgba16Float, view_dimension: wgpu::TextureViewDimension::D2 };
        let real = wgpu::TextureSampleType::Float { filterable: false };
        let group = |list: &[(wgpu::ShaderStages, wgpu::BindingType)]| {
            let entries: Vec<_> = list.iter().enumerate().map(|(i, (visibility, ty))| wgpu::BindGroupLayoutEntry { binding: i as u32, visibility: *visibility, ty: *ty, count: None }).collect();
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &entries })
        };
        let read = buffer(false, true);
        let groups = [
            group(&[(v | f | c, buffer(true, true)), (v | f | c, read), (v | f | c, read), (c, read), (f | c, read), (c, read), (f | c, read)]),
            group(&[(f | c, buffer(false, false)), (c, buffer(false, false))]),
            group(&[(c, picture(wgpu::TextureSampleType::Uint)), (f | c, picture(wgpu::TextureSampleType::Depth)), (c, picture(real)), (c, picture(real)), (c, picture(real))]),
            group(&[(c, to), (c, to)]),
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[wgpu::BindGroupLayoutEntry { binding: 2, visibility: c, ty: wgpu::BindingType::StorageTexture { access: wgpu::StorageTextureAccess::WriteOnly, format: Format::Rgba32Float, view_dimension: wgpu::TextureViewDimension::D2 }, count: None }] }),
        ];
        let store = wgpu::util::pipeline_cache_key(&info).filter(|_| !keeps.is_empty()).and_then(|k| Some(home()?.join(format!("{k}-{:016x}.bin", u64::from_le_bytes(seal(SOURCE.as_bytes()))))));
        let had = store.as_ref().and_then(|p| sealed(std::fs::read(p).ok()?));
        let cache = store.as_ref().map(|_| unsafe { device.create_pipeline_cache(&wgpu::PipelineCacheDescriptor { label: None, data: had.as_deref(), fallback: true }) });
        let layout = |n: usize| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &groups.iter().take(n).map(Some).collect::<Vec<_>>(), immediate_size: 0 });
        let drawer = |name: &str, n: usize, test: bool| {
            let targets = [Some(wgpu::ColorTargetState { format: Format::R32Uint, blend: None, write_mask: wgpu::ColorWrites::ALL })];
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: None,
                layout: Some(&layout(n)),
                vertex: wgpu::VertexState { module: &module, entry_point: Some("corner"), compilation_options: Default::default(), buffers: &[] },
                primitive: Default::default(),
                depth_stencil: Some(wgpu::DepthStencilState { format: Format::Depth32Float, depth_write_enabled: Some(test), depth_compare: Some(if test { wgpu::CompareFunction::Greater } else { wgpu::CompareFunction::Always }), stencil: Default::default(), bias: Default::default() }),
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some(name), compilation_options: Default::default(), targets: if test { &targets } else { &[] } }),
                multiview_mask: None,
                cache: cache.as_ref(),
            })
        };
        let last = |name: &str| device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: None, bind_group_layouts: &[&groups[0], &groups[1], &groups[2], &groups[if name == "backdrop" { 4 } else { 3 }]].map(Some), immediate_size: 0 });
        let kernel = |name: &str| device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor { label: None, layout: Some(&last(name)), module: &module, entry_point: Some(name), compilation_options: wgpu::PipelineCompilationOptions { zero_initialize_workgroup_memory: false, ..Default::default() }, cache: cache.as_ref() });
        let ((solid, holed), (layer, (paint, rest)), (stack, (finish, shine)), (backdrop, (bend, mend))) = std::thread::scope(|s| {
            let caught = |name: &'static str, how: usize| {
                let (drawer, kernel, device) = (&drawer, &kernel, &device);
                s.spawn(move || {
                    let guards = [wgpu::ErrorFilter::Internal, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Validation].map(|f| device.push_error_scope(f));
                    let made = match how {
                        0 => (None, Some(kernel(name))),
                        n => (Some(drawer(name, n, n == 1)), None),
                    };
                    let wrong = guards.into_iter().rev().filter_map(|g| wait(g.pop())).map(|e| e.to_string()).collect::<Vec<_>>().pop();
                    wrong.map_or(Ok(made), Err)
                })
            };
            let all = [("solid", 1), ("holed", 1), ("layer", 3), ("paint", 0), ("stack", 0), ("finish", 0), ("shine_out", 0), ("backdrop", 0), ("bend", 0), ("rest", 0), ("mend", 0)].map(|(n, h)| caught(n, h)).map(|h| h.join().unwrap_or_else(|_| Err("the driver stopped".into())));
            let [a, b, c, d, e, f, g, h, i, j, k] = all;
            let draw = |x: Result<(Option<wgpu::RenderPipeline>, _), String>| x.and_then(|x| x.0.ok_or(String::new()));
            let work = |x: Result<(_, Option<wgpu::ComputePipeline>), String>| x.and_then(|x| x.1.ok_or(String::new()));
            Ok::<_, String>(((draw(a)?, draw(b)?), (draw(c)?, (work(d)?, work(j)?)), (work(e)?, (work(f)?, work(g)?)), (work(h)?, (work(i)?, work(k)?))))
        })?;
        let blank = |usage| device.create_texture(&wgpu::TextureDescriptor { label: None, size: Default::default(), mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: Format::Rgba16Float, usage, view_formats: &[], texture_binding_view_dimension: None }).create_view(&Default::default());
        let none = [blank(wgpu::TextureUsages::TEXTURE_BINDING), blank(wgpu::TextureUsages::STORAGE_BINDING), blank(wgpu::TextureUsages::STORAGE_BINDING)];
        if let Some(e) = guards.into_iter().rev().filter_map(|g| wait(g.pop())).collect::<Vec<_>>().pop() {
            return Err(e.to_string().into());
        }
        if let (Some(p), Some(new)) = (&store, cache.as_ref().and_then(|c| c.get_data()))
            && had.as_ref().is_none_or(|h| h.len() != new.len())
        {
            keep(p, &new);
        }
        let args = device.create_buffer(&wgpu::BufferDescriptor { label: None, size: 16, usage: Use::INDIRECT | Use::COPY_DST, mapped_at_creation: true });
        args.get_mapped_range_mut(..).map_err(|e| e.to_string())?.copy_from_slice(raw(&[0u32, 1, 1, 0]));
        args.unmap();
        let chip = Chip { kept: had.is_some(), others, backdrop, bend, mend, device, queue, info, limits, solid, holed, layer, paint, rest, args, stack, finish, shine, groups, none, slots: Mutex::new(vec![]), free: Condvar::new(), most: AtomicUsize::new(MOST), room: AtomicUsize::new(ROOM), common: Mutex::default(), lost, ready: start.elapsed().as_secs_f32(), spent: Default::default() };
        *chip.slots.lock().map_err(|e| e.to_string())? = (0..SLOTS).map(|_| chip.slot()).collect();
        Ok(chip)
    }

    fn slot(&self) -> Slot {
        let scene = self.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: std::mem::size_of::<SScene>() as u64, usage: Use::UNIFORM | Use::COPY_DST, mapped_at_creation: false });
        Slot { scene, buffers: Default::default(), up: None, open: Arc::default(), held: Held::default() }
    }

    fn sheet(&self, format: Format, (w, h): (usize, usize)) -> wgpu::TextureView {
        let usage = wgpu::TextureUsages::TEXTURE_BINDING
            | match format {
                Format::Rgba16Float | Format::Rgba32Float => wgpu::TextureUsages::STORAGE_BINDING,
                Format::Depth32Float => wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
                _ => wgpu::TextureUsages::RENDER_ATTACHMENT,
            };
        self.device.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None }).create_view(&Default::default())
    }

    fn take(&self) -> Option<Slot> {
        let mut all = self.slots.lock().ok()?;
        loop {
            if SLOTS - all.len() < SHARE.load(Ordering::Relaxed)
                && let Some(s) = all.pop()
            {
                return Some(s);
            }
            all = self.free.wait(all).ok()?;
        }
    }

    fn group(&self, k: usize, list: &[wgpu::BindingResource]) -> wgpu::BindGroup {
        let entries: Vec<_> = list.iter().enumerate().map(|(i, r)| wgpu::BindGroupEntry { binding: i as u32, resource: r.clone() }).collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &self.groups[k], entries: &entries })
    }

    fn add(&self, k: usize, since: Instant) {
        self.spent[k].fetch_add(since.elapsed().as_micros() as u64, Ordering::Relaxed);
    }
}

impl Slot {
    fn hold(&mut self, chip: &Chip, k: usize, bytes: usize) -> Option<bool> {
        if self.buffers[k].as_ref().is_some_and(|b| b.size() >= bytes as u64) {
            return Some(false);
        }
        let most = chip.limits.max_buffer_size.min(if k == BACK { u64::MAX } else { chip.limits.max_storage_buffer_binding_size as u64 });
        let bytes = bytes as u64;
        if bytes > most {
            return None;
        }
        let size = (bytes + bytes / 4).max(256).next_multiple_of(65536).min(most / 16 * 16);
        let usage = match k {
            BACK => Use::MAP_READ | Use::COPY_DST,
            MADE => Use::STORAGE | Use::COPY_SRC | Use::COPY_DST,
            _ => Use::STORAGE | Use::COPY_DST,
        };
        self.buffers[k] = None;
        self.buffers[k] = Some(chip.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false }));
        Some(true)
    }

    fn load(&mut self, chip: &Chip, scenes: &[SScene], many: usize, tris: impl FnOnce(&mut dyn FnMut(usize, GTri)), loads: &[Load], cmd: &mut wgpu::CommandEncoder) -> Option<()> {
        let one = std::mem::size_of::<GTri>();
        let head = std::mem::size_of_val(scenes);
        let first = head.next_multiple_of(16);
        let need = first + (many * one).next_multiple_of(16) + loads.iter().map(|l| l.2.bytes().len().next_multiple_of(16)).sum::<usize>();
        let ready = self.open.load(Ordering::SeqCst) == 1 && self.up.as_ref().is_some_and(|b| (need as u64..need as u64 * 2 + (1 << 20)).contains(&b.size()));
        if !ready {
            self.up = None;
            let size = (need as u64 + need as u64 / 4).next_multiple_of(65536);
            if size > chip.limits.max_buffer_size {
                return None;
            }
            self.up = Some(chip.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: Use::MAP_WRITE | Use::COPY_SRC, mapped_at_creation: true }));
        }
        self.open = Arc::default();
        let up = self.up.as_ref()?;
        let mut parts = vec![(TRIS, 0, first, many * one)];
        {
            let mut view = up.get_mapped_range_mut(..need as u64).ok()?;
            view.slice(..head).copy_from_slice(raw(scenes));
            {
                let mut room = view.slice(first..first + many * one);
                tris(&mut |at, g| room.slice(at * one..(at + 1) * one).copy_from_slice(raw(&[g])));
            }
            let mut from = first + (many * one).next_multiple_of(16);
            for (k, at, x) in loads {
                let bytes = x.bytes();
                view.slice(from..from + bytes.len()).copy_from_slice(bytes);
                parts.push((*k, *at, from, bytes.len()));
                from += bytes.len().next_multiple_of(16);
            }
        }
        up.unmap();
        for (k, at, from, long) in parts.into_iter().filter(|p| p.3 > 0) {
            cmd.copy_buffer_to_buffer(up, from as u64, self.buffers[k].as_ref()?, at as u64, long as u64);
        }
        Some(())
    }
}

struct Lent<'a>(&'a Chip, Option<Slot>);
impl Drop for Lent<'_> {
    fn drop(&mut self) {
        if let (Ok(mut all), Some(s)) = (self.0.slots.lock(), self.1.take()) {
            all.push(s);
        }
        self.0.free.notify_one();
    }
}

fn fixed(chip: &Chip, world: &World) -> Option<Fixed> {
    let Baked { all, first, mats_at } = baked(world);
    let size = (all.len() as u64 * 4).max(256);
    if size > chip.limits.max_storage_buffer_binding_size as u64 || size > chip.limits.max_buffer_size || size > u32::MAX as u64 {
        return None;
    }
    let guard = chip.device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
    let b = chip.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage: Use::STORAGE | Use::COPY_DST, mapped_at_creation: false });
    chip.queue.write_buffer(&b, 0, raw(&all));
    wait(guard.pop()).is_none().then_some(Fixed { all: b, first, mats_at })
}

enum Fault {
    Layers(usize),
    Room,
    Other,
}

pub(in super::super) fn draw(world: &World, job: &Job) -> Option<Drawn> {
    if std::env::var("PF_DRAW").is_ok_and(|v| v == "chip-fails" || v == "race-fails") && job.t > 0.5 {
        return None;
    }
    let chip = chip()?;
    let skins = world.skins.shared.0.get_or_init(|| fixed(chip, world)).as_ref()?;
    let mut lent = Lent(chip, chip.take());
    for _ in 0..6 {
        super::moved();
        if chip.lost.load(Ordering::SeqCst) {
            gave_up("the driver lost it".into());
            return None;
        }
        let most = chip.most.load(Ordering::Relaxed);
        let guards = [wgpu::ErrorFilter::Internal, wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::OutOfMemory].map(|f| chip.device.push_error_scope(f));
        let made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| frame(chip, skins, lent.1.as_mut()?, world, job, most))).unwrap_or(Some(Err(Fault::Other)));
        let wrong: Vec<_> = guards.into_iter().rev().filter_map(|g| wait(g.pop())).collect();
        let full = matches!(made, Some(Err(Fault::Room | Fault::Layers(_)))) || wrong.iter().any(|e| matches!(e, wgpu::Error::OutOfMemory { .. }));
        if !full {
            if std::env::var("PF_DRAW").is_ok_and(|v| v == "chip" || v == "shared") {
                wrong.iter().for_each(|e| eprintln!("{e}"));
            }
            if let Some(e) = wrong.first() {
                gave_up(format!("its driver said: {}", e.to_string().lines().next().unwrap_or_default()));
                return None;
            }
            return made?.ok();
        }
        if let Some(Err(Fault::Layers(many))) = made {
            let (slim, fits) = (most as u64 * FULL as u64 / many as u64 * 4 / 5, many <= FULL);
            if !fits && most > LEAST {
                let _ = chip.most.compare_exchange(most, (slim as usize).max(LEAST), Ordering::Relaxed, Ordering::Relaxed);
            }
            chip.room.fetch_max(if fits || most <= LEAST { many + many / 4 } else { FULL }, Ordering::Relaxed);
            continue;
        }
        lent.1 = None;
        lent.1 = Some(chip.slot());
        if let Ok(mut c) = chip.common.lock() {
            *c = Common::default();
        }
        if most / 2 < LEAST {
            gave_up("its memory is too small for this film".into());
            return None;
        }
        let _ = chip.most.compare_exchange(most, most / 2, Ordering::Relaxed, Ordering::Relaxed);
    }
    None
}

fn frame(chip: &Chip, skins: &Fixed, slot: &mut Slot, world: &World, job: &Job, most: usize) -> Option<Result<Drawn, Fault>> {
    let start = Instant::now();
    let ss = job.ss;
    let (w, h, bw) = (job.w, job.h, job.w * ss);
    let edge = chip.limits.max_texture_dimension_2d as usize;
    if bw > edge || 8 * ss > edge {
        gave_up("the film is wider than the chip can draw".into());
        return None;
    }
    let Strips { span, tall, each: strip_of } = strips(job, edge, most, super::cuts());
    let size = (bw, tall * ss);
    let p = parts(world, job);
    let glass = job.glass.as_ref().filter(|_| p.panes > 0);
    let strips = strip_of.len();
    let room = chip.room.load(Ordering::Relaxed);
    let nodes_at = 1 + bw * tall * ss;
    let (sets, more, lists) = {
        let mut all = chip.common.lock().ok()?;
        let Common { kept, lists } = &mut *all;
        let mut c = kept.iter().position(|c| c.size == size).map_or(Sheets { size, ..Default::default() }, |i| kept.remove(i));
        kept.truncate(1);
        while c.sets.len() < if glass.is_some() { strips } else { 1 } {
            c.sets.push(Set { vis: chip.sheet(Format::R32Uint, size), depth: chip.sheet(Format::Depth32Float, size), px: chip.sheet(Format::Rgba16Float, size) });
        }
        let mut want = |k: usize, format: Format, size: (usize, usize)| {
            if c.more[k].as_ref().is_none_or(|v| (v.texture().width() as usize, v.texture().height() as usize) != size) {
                c.more[k] = Some(chip.sheet(format, size));
            }
        };
        if p.clears > 0 || glass.is_some() {
            want(STACKED, Format::Rgba16Float, size);
        }
        if p.clears > 0 {
            want(GLOW, Format::Rgba16Float, size);
        }
        if glass.is_some() {
            want(PANE, Format::R32Uint, size);
            want(PANE_DEEP, Format::Depth32Float, size);
            want(BENT, Format::Rgba16Float, size);
            want(BEHIND, Format::Rgba32Float, (w, h));
        }
        let bytes = if p.clears > 0 { nodes_at + room * 2 } else { 2 + w * tall * (ss * ss - 1) }.max(64) as u64 * 4;
        if bytes > chip.limits.max_buffer_size.min(chip.limits.max_storage_buffer_binding_size as u64) {
            return Some(Err(Fault::Room));
        }
        if lists.as_ref().is_none_or(|b| b.size() < bytes) {
            *lists = None;
            *lists = Some(chip.device.create_buffer(&wgpu::BufferDescriptor { label: None, size: bytes.next_multiple_of(256), usage: Use::STORAGE | Use::COPY_SRC | Use::COPY_DST, mapped_at_creation: false }));
        }
        let made = (c.sets.clone(), c.more.clone(), lists.clone()?);
        kept.insert(0, c);
        made
    };
    let mut held = std::mem::take(&mut slot.held);
    let laid = laid(world, job, p, skins.mats_at, room, &Strips { span, tall, each: strip_of.clone() }, &mut held, &mut |k, bytes| slot.hold(chip, k, bytes));
    slot.held = held;
    let Laid { loads, scenes, words, panes } = laid.as_ref()?;
    let (words, clears, hw) = (*words, p.clears, w.div_ceil(8));
    let mut cmd = chip.device.create_command_encoder(&Default::default());
    slot.load(chip, scenes, job.subs.len(), |put| tris_into(world, job, &skins.first, p, put), loads, &mut cmd)?;
    let mut first_cmd = Some(cmd);
    chip.add(0, start);
    let begun = Instant::now();
    let b = |k: usize| slot.buffers[k].as_ref().map(|b| b.as_entire_binding());
    let base = chip.group(0, &[slot.scene.as_entire_binding(), b(TRIS)?, b(THINGS)?, b(LAMPS)?, skins.all.as_entire_binding(), b(SINGLES)?, b(QUADS)?]);
    let out = chip.group(1, &[lists.as_entire_binding(), b(MADE)?]);
    use wgpu::BindingResource::TextureView as Shown;
    let none = &chip.none;
    let seen = |vis: &wgpu::TextureView, depth: &wgpu::TextureView, px: &wgpu::TextureView, glow: &wgpu::TextureView, solids: &wgpu::TextureView| chip.group(2, &[Shown(vis), Shown(depth), Shown(px), Shown(glow), Shown(solids)]);
    let onto = |px: &wgpu::TextureView, glow: &wgpu::TextureView| chip.group(3, &[Shown(px), Shown(glow)]);
    let nowhere = onto(&none[1], &none[2]);
    let work = |cmd: &mut wgpu::CommandEncoder, how: &wgpu::ComputePipeline, seen: &wgpu::BindGroup, to: &wgpu::BindGroup, (x, y): (usize, usize)| {
        let mut p = cmd.begin_compute_pass(&Default::default());
        p.set_pipeline(how);
        [&base, &out, seen, to].iter().enumerate().for_each(|(i, g)| p.set_bind_group(i as u32, *g, &[]));
        p.dispatch_workgroups(x as u32, y as u32, 1);
    };
    let raster = |cmd: &mut wgpu::CommandEncoder, vis: &wgpu::TextureView, depth: &wgpu::TextureView, fresh: bool, runs: &[(&wgpu::RenderPipeline, usize, usize)], up: usize| {
        let load = if fresh { wgpu::LoadOp::Clear(0.0) } else { wgpu::LoadOp::Load };
        let mut p = cmd.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: vis, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r: 4294967295.0, g: 0.0, b: 0.0, a: 0.0 }), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: depth, depth_ops: Some(wgpu::Operations { load, store: wgpu::StoreOp::Store }), stencil_ops: None }),
            ..Default::default()
        });
        p.set_viewport(0.0, -((up * ss) as f32), bw as f32, (span * ss) as f32, 0.0, 1.0);
        p.set_bind_group(0, &base, &[]);
        for (how, at, many) in runs.iter().filter(|r| r.2 > 0) {
            p.set_pipeline(how);
            p.draw(*at as u32 * 3..(at + many) as u32 * 3, 0..1);
        }
    };
    let long = std::mem::size_of::<SScene>();
    let placed = |cmd: &mut wgpu::CommandEncoder, strip: usize| -> Option<()> {
        cmd.copy_buffer_to_buffer(slot.up.as_ref()?, (strip * long) as u64, &slot.scene, 0, long as u64);
        Some(())
    };
    let grid = |rows: usize| (w.div_ceil(8), rows.div_ceil(4));
    let begin = |cmd: &mut wgpu::CommandEncoder, set: &Set, rows: usize, up: usize| {
        raster(cmd, &set.vis, &set.depth, true, &[(&chip.solid, 0, p.plain), (&chip.holed, p.plain, p.holes)], up);
        let (seen, to) = (seen(&set.vis, &set.depth, &none[0], &none[0], &none[0]), onto(&set.px, &none[2]));
        cmd.clear_buffer(&lists, 0, Some(8));
        work(cmd, &chip.paint, &seen, &to, grid(rows));
        if ss > 1 {
            cmd.copy_buffer_to_buffer(&lists, 0, &chip.args, 0, 4);
            let mut p = cmd.begin_compute_pass(&Default::default());
            p.set_pipeline(&chip.rest);
            [&base, &out, &seen, &to].iter().enumerate().for_each(|(i, g)| p.set_bind_group(i as u32, *g, &[]));
            p.dispatch_workgroups_indirect(&chip.args, 0);
        }
    };
    let mut whole = vec![];
    let behind = if glass.is_some() { more[BEHIND].as_ref() } else { None };
    if let Some(behind) = behind {
        let to = chip.device.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &chip.groups[4], entries: &[wgpu::BindGroupEntry { binding: 2, resource: Shown(behind) }] });
        for (strip, &(top, from)) in strip_of.iter().enumerate() {
            let (rows, set) = (tall.min((top + span).min(h) - from), &sets[strip]);
            let mut cmd = first_cmd.take().unwrap_or_else(|| chip.device.create_command_encoder(&Default::default()));
            placed(&mut cmd, strip)?;
            begin(&mut cmd, set, rows, from - top);
            work(&mut cmd, &chip.backdrop, &seen(&set.vis, &set.depth, &set.px, &none[0], &none[0]), &to, grid(rows));
            whole.push(cmd.finish());
        }
    }
    let (mut sent, mut given) = (None, None);
    for (strip, &(top, from)) in strip_of.iter().enumerate() {
        let rows = tall.min((top + span).min(h) - from);
        let set = &sets[if behind.is_some() { strip } else { 0 }];
        let mut cmd = first_cmd.take().unwrap_or_else(|| chip.device.create_command_encoder(&Default::default()));
        placed(&mut cmd, strip)?;
        let mut px = &set.px;
        if let Some(behind) = behind {
            let (pane, deep, bent, single) = (more[PANE].as_ref()?, more[PANE_DEEP].as_ref()?, more[BENT].as_ref()?, more[STACKED].as_ref()?);
            cmd.copy_texture_to_texture(set.depth.texture().as_image_copy(), deep.texture().as_image_copy(), set.depth.texture().size());
            raster(&mut cmd, pane, deep, false, &[(&chip.solid, p.plain + p.holes, *panes)], from - top);
            work(&mut cmd, &chip.bend, &seen(pane, &set.depth, &set.px, behind, &none[0]), &onto(single, &none[2]), grid(rows));
            work(&mut cmd, &chip.mend, &seen(pane, &set.depth, &set.px, behind, single), &onto(bent, &none[2]), grid(rows));
            px = bent;
        } else {
            begin(&mut cmd, set, rows, from - top);
        }
        let mut glow = &none[0];
        if clears > 0 {
            let (stacked, shine) = (more[STACKED].as_ref()?, more[GLOW].as_ref()?);
            cmd.clear_buffer(&lists, 0, Some(nodes_at as u64 * 4));
            {
                let mut pass = cmd.begin_render_pass(&wgpu::RenderPassDescriptor { depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment { view: &set.depth, depth_ops: None, stencil_ops: None }), ..Default::default() });
                pass.set_viewport(0.0, -(((from - top) * ss) as f32), bw as f32, (span * ss) as f32, 0.0, 1.0);
                pass.set_pipeline(&chip.layer);
                [&base, &out, &seen(&set.vis, &set.depth, &none[0], &none[0], &none[0])].iter().enumerate().for_each(|(i, g)| pass.set_bind_group(i as u32, *g, &[]));
                let from = p.plain + p.holes + p.panes;
                pass.draw(from as u32 * 3..(from + clears) as u32 * 3, 0..1);
            }
            work(&mut cmd, &chip.stack, &seen(&set.vis, &set.depth, px, &none[0], &set.px), &onto(stacked, shine), (bw.div_ceil(8), (rows * ss).div_ceil(4)));
            cmd.copy_buffer_to_buffer(&lists, 0, slot.buffers[BACK].as_ref()?, (words + strip) as u64 * 4, 4);
            (px, glow) = (stacked, shine);
        }
        let last = seen(&set.vis, &set.depth, px, glow, &none[0]);
        work(&mut cmd, &chip.finish, &last, &nowhere, grid(rows));
        if job.glowing {
            work(&mut cmd, &chip.shine, &last, &nowhere, (hw.div_ceil(4), rows.div_ceil(8).div_ceil(4)));
        }
        if from + rows == h {
            cmd.copy_buffer_to_buffer(slot.buffers[MADE].as_ref()?, 0, slot.buffers[BACK].as_ref()?, 0, words as u64 * 4);
        }
        whole.push(cmd.finish());
        if behind.is_none() || from + rows == h {
            given.get_or_insert_with(|| super::given(job.t));
            sent = chip.queue.submit(whole.drain(..));
        }
    }
    let back = slot.buffers[BACK].as_ref()?;
    let open = slot.open.clone();
    let up = slot.up.as_ref()?;
    up.map_async(wgpu::MapMode::Write, .., move |r| open.store(if r.is_ok() { 1 } else { 2 }, Ordering::SeqCst));
    let good = Arc::new(AtomicU8::new(0));
    let told = good.clone();
    back.map_async(wgpu::MapMode::Read, ..(words + strips) as u64 * 4, move |r| told.store(if r.is_ok() { 1 } else { 2 }, Ordering::SeqCst));
    if chip.device.poll(wgpu::PollType::Wait { submission_index: sent, timeout: Some(patience(DRAW)) }).is_err() {
        gave_up(format!("it did not answer within {} s", patience(DRAW).as_secs()));
        chip.lost.store(true, Ordering::SeqCst);
        return None;
    }
    let late = Instant::now();
    while good.load(Ordering::SeqCst) == 0 && late.elapsed() < patience(DRAW) {
        std::thread::yield_now();
    }
    if good.load(Ordering::SeqCst) != 1 {
        return Some(Err(Fault::Other));
    }
    drop(given);
    chip.add(1, begun);
    if begun.elapsed().as_secs_f32() / strips as f32 / 3.0 > LONG && most / 2 >= LEAST {
        let _ = chip.most.compare_exchange(most, most / 2, Ordering::Relaxed, Ordering::Relaxed);
    }
    let read = Instant::now();
    let (deepest, made) = {
        let view = back.get_mapped_range(..(words + strips) as u64 * 4).ok()?;
        let deepest = if clears > 0 { (words..words + strips).map(|i| word(&view, i)).max().unwrap_or(0) } else { 0 };
        (deepest, (deepest <= room).then(|| drawn(&view, (w, h), job.glowing, words)))
    };
    back.unmap();
    chip.add(2, read);
    if let Some(d) = made {
        return Some(Ok(d));
    }
    Some(Err(Fault::Layers(deepest)))
}

pub fn held() -> [usize; 2] {
    let Some(chip) = chip() else { return [0; 2] };
    let mut all: u64 = chip.slots.lock().map_or(0, |s| s.iter().flat_map(|s| s.buffers.iter().chain([&s.up])).flatten().map(|b| b.size()).sum());
    let Ok(c) = chip.common.lock() else { return [0; 2] };
    let lists = c.lists.as_ref().map_or(0, |b| b.size());
    let sheets = c.kept.iter().flat_map(|k| k.sets.iter().flat_map(|s| [&s.vis, &s.depth, &s.px]).chain(k.more.iter().flatten()));
    all += lists + sheets.map(|v| v.texture()).map(|t| t.width() as u64 * t.height() as u64 * t.format().block_copy_size(None).unwrap_or(4) as u64).sum::<u64>();
    [all as usize, lists as usize]
}

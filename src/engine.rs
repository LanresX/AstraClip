//! The libobs ABI is isolated in a short-lived recording process.
//! A closed control pipe always ends the session, including after a UI crash.
use crate::{audio, model::*};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    io::BufRead,
    path::{Path, PathBuf},
    ptr::null_mut as nil,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
type Ptr = *mut c_void;
type Str = *const c_char;
type Callback = extern "C" fn(Ptr, Ptr);
#[repr(C)]
#[derive(Default)]
struct CallData {
    stack: Ptr,
    size: usize,
    capacity: usize,
    fixed: bool,
}
#[repr(C)]
struct Video {
    module: Str,
    fps: u32,
    den: u32,
    bw: u32,
    bh: u32,
    w: u32,
    h: u32,
    format: i32,
    adapter: u32,
    gpu: bool,
    colorspace: i32,
    range: i32,
    scale: i32,
}
macro_rules! api{
 ($($name:ident($($arg:ty),*) $(->$ret:ty)?;)+)=>{
 struct Obs{_dll:libloading::Library,$($name:unsafe extern "C" fn($($arg),*) $(->$ret)?,)+}
 impl Obs{
 unsafe fn load()->Result<Self,libloading::Error>{
 unsafe{
 let dll=libloading::Library::new(obs_bin().join("obs.dll"))?;
 Ok(Self{$($name:*dll.get(stringify!($name).as_bytes())?,)+_dll:dll})
 }}
 }
 }
}
api! {
 obs_get_version()->u32;
 obs_startup(Str,Str,Ptr)->bool;
 obs_shutdown();
 obs_wait_for_destroy_queue()->bool;
 obs_add_data_path(Str);
 obs_reset_video(*const Video)->i32;
 obs_reset_audio(*const [u32;2])->bool;
 obs_open_module(*mut Ptr,Str,Str)->i32;
 obs_init_module(Ptr)->bool;
 obs_post_load_modules();
 obs_data_create_from_json(Str)->Ptr;
 obs_data_release(Ptr);
 obs_scene_create_private(Str)->Ptr;
 obs_scene_get_source(Ptr)->Ptr;
 obs_scene_add(Ptr,Ptr)->Ptr;
 obs_sceneitem_set_pos(Ptr,*const [f32;2]);
 obs_scene_release(Ptr);
 obs_get_latest_input_type_id(Str)->Str;
 obs_source_create(Str,Str,Ptr,Ptr)->Ptr;
 obs_source_get_width(Ptr)->u32;
 obs_source_set_audio_mixers(Ptr,u32);
 obs_source_get_proc_handler(Ptr)->Ptr;
 calldata_get_data(*const CallData,Str,Ptr,usize)->bool;
 calldata_get_string(*const CallData,Str,*mut Str)->bool;
 bfree(Ptr);
 obs_source_release(Ptr);
 obs_set_output_source(u32,Ptr);
 obs_output_create(Str,Str,Ptr,Ptr)->Ptr;
 obs_enum_encoder_types(usize,*mut Str)->bool;
 obs_video_encoder_create(Str,Str,Ptr,Ptr)->Ptr;
 obs_audio_encoder_create(Str,Str,Ptr,usize,Ptr)->Ptr;
 obs_encoder_set_video(Ptr,Ptr);
 obs_encoder_set_audio(Ptr,Ptr);
 obs_encoder_release(Ptr);
 obs_get_video()->Ptr;
 obs_get_audio()->Ptr;
 obs_output_set_video_encoder(Ptr,Ptr);
 obs_output_set_audio_encoder(Ptr,Ptr,usize);
 obs_output_get_audio_encoder(Ptr,usize)->Ptr;
 obs_encoder_set_name(Ptr,Str);
 obs_output_start(Ptr)->bool;
 obs_output_stop(Ptr);
 obs_output_active(Ptr)->bool;
 obs_output_get_total_frames(Ptr)->i32;
 obs_output_get_last_error(Ptr)->Str;
 obs_output_force_stop(Ptr);
 obs_output_release(Ptr);
 obs_output_get_proc_handler(Ptr)->Ptr;
 obs_output_get_signal_handler(Ptr)->Ptr;
 signal_handler_connect(Ptr,Str,Callback,Ptr);
 proc_handler_call(Ptr,Str,*mut CallData)->bool;
}
static SAVED: AtomicBool = AtomicBool::new(false);
static REC_STOPPED: AtomicBool = AtomicBool::new(false);
struct AudioSlot {
    name: String,
    source: Ptr,
    last_connected: Instant,
}
struct Recording {
    out: Ptr,
    path: PathBuf,
    name: String,
    tracks: Vec<String>,
    stopping: Option<Instant>,
}
extern "C" fn saved(_: Ptr, _: Ptr) {
    SAVED.store(true, Ordering::Release)
}
extern "C" fn rec_stopped(_: Ptr, _: Ptr) {
    REC_STOPPED.store(true, Ordering::Release)
}
fn next_recording_path(dir: &Path) -> (PathBuf, String) {
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let stem = format!(
        "AstraRec_{:04}-{:02}-{:02}_{:02}-{:02}-{:02}",
        t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond
    );
    let name = format!("{stem}.mkv");
    let path = dir.join(&name);
    if !path.exists() {
        return (path, name);
    }
    for n in 2..1000 {
        let candidate = format!("{stem}_{n}.mkv");
        let path = dir.join(&candidate);
        if !path.exists() {
            return (path, candidate);
        }
    }
    (dir.join(format!("{stem}_extra.mkv")), format!("{stem}_extra.mkv"))
}
fn primary_gpu_vendor() -> Option<u32> {
    use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1};
    unsafe {
        let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
        let adapter = factory.EnumAdapters1(0).ok()?;
        let desc = adapter.GetDesc1().ok()?;
        Some(desc.VendorId)
    }
}
fn cs(s: &str) -> CString {
    CString::new(s).unwrap()
}
fn event(s: &str) {
    eprintln!("ASTRA {s}")
}
fn check(p: Ptr, msg: &str) -> Result<Ptr, String> {
    if p.is_null() {
        Err(msg.to_string())
    } else {
        Ok(p)
    }
}

impl Obs {
    fn saved_clip(&self, output: Ptr) -> Option<String> {
        unsafe {
            let mut data = CallData::default();
            let mut path = std::ptr::null();
            let handler = (self.obs_output_get_proc_handler)(output);
            let result = if (self.proc_handler_call)(handler, c"get_last_replay".as_ptr(), &mut data)
                && (self.calldata_get_string)(&data, c"path".as_ptr(), &mut path)
                && !path.is_null()
            {
                CStr::from_ptr(path).to_str().ok().and_then(|path| {
                    let path = Path::new(path);
                    let metadata = path.metadata().ok()?;
                    if !metadata.is_file() || metadata.len() == 0 {
                        return None;
                    }
                    Some(path.file_name()?.to_str()?.to_owned())
                })
            } else {
                None
            };
            (self.bfree)(data.stack);
            result
        }
    }
    fn assign_audio_slots(
        &self, output: Ptr, slots: &mut [Option<AudioSlot>], first_track: usize, retained: Duration,
        pin_used: bool, rename_encoders: bool,
    ) -> Result<(bool, Vec<(usize, String)>), windows::core::Error> {
        let now = Instant::now();
        for slot in slots.iter_mut().flatten() {
            if self.connected(slot.source) {
                slot.last_connected = now;
            }
        }
        let mut overflow = false;
        let mut assigned = Vec::new();
        for name in audio::playing_applications()? {
            if slots.iter().flatten().any(|slot| slot.name.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let free = slots.iter().position(|slot| slot.is_none())
                .or_else(|| {
                    if pin_used {
                        None
                    } else {
                        slots.iter().position(|slot| slot.as_ref()
                            .is_some_and(|s| now.duration_since(s.last_connected) > retained))
                    }
                });
            let Some(index) = free else {
                overflow = true;
                continue;
            };
            let Ok(source) = self.source("wasapi_process_output_capture", &name, audio::app_settings(&name))
            else { continue };
            let track = first_track + index;
            unsafe {
                if rename_encoders {
                    let enc = (self.obs_output_get_audio_encoder)(output, track);
                    if !enc.is_null() {
                        (self.obs_encoder_set_name)(enc, cs(&name).as_ptr());
                    }
                }
                (self.obs_source_set_audio_mixers)(source, 1 << track);
                (self.obs_set_output_source)(2 + index as u32, source);
                (self.obs_source_release)(source);
            }
            assigned.push((track, name.clone()));
            slots[index] = Some(AudioSlot { name, source, last_connected: now });
        }
        Ok((overflow, assigned))
    }
    // The plugin reports an established process-loopback client even during silence.
    fn connected(&self, source: Ptr) -> bool {
        unsafe {
            let mut data = CallData::default();
            let mut hooked = false;
            let handler = (self.obs_source_get_proc_handler)(source);
            let ok = (self.proc_handler_call)(handler, c"get_hooked".as_ptr(), &mut data)
                && (self.calldata_get_data)(
                    &data, c"hooked".as_ptr(), std::ptr::from_mut(&mut hooked).cast(), size_of::<bool>(),
                );
            (self.bfree)(data.stack);
            ok && hooked
        }
    }

    fn module(&self, id: &str, en: bool) -> Result<(), String> {
        unsafe {
            let dll = cs(&format!("../../obs-plugins/64bit/{id}.dll"));
            let data = cs(&format!("../../data/obs-plugins/{id}"));
            let mut m = nil();
            if (self.obs_open_module)(&mut m, dll.as_ptr(), data.as_ptr()) != 0
                || !(self.obs_init_module)(m)
            {
                return Err(if en {
                    format!("Could not load OBS module {id}")
                } else {
                    format!("Не удалось загрузить модуль OBS {id}")
                });
            }
            Ok(())
        }
    }
    fn data(&self, v: Value) -> Ptr {
        unsafe { (self.obs_data_create_from_json)(cs(&v.to_string()).as_ptr()) }
    }
    fn source(&self, id: &str, name: &str, settings: Value) -> Result<Ptr, String> {
        let en = env_en();
        unsafe {
            let key = cs(id);
            let latest = (self.obs_get_latest_input_type_id)(key.as_ptr());
            if latest.is_null() {
                return Err(if en {
                    format!("Missing OBS source {id}")
                } else {
                    format!("Нет источника {id}")
                });
            }
            let data = self.data(settings);
            let src = (self.obs_source_create)(latest, cs(name).as_ptr(), data, nil());
            (self.obs_data_release)(data);
            let msg = if en {
                format!("OBS source error for {id}")
            } else {
                format!("Ошибка источника {id}")
            };
            check(src, &msg)
        }
    }
    fn record(&self, c: &Config, dir: &Path, demo: bool, en: bool) -> Result<(), String> {
        let screens = if demo {
            vec![Display {
                name: "Demo".into(),
                primary: true,
                x: 0,
                y: 0,
                w: 1280,
                h: 720,
            }]
        } else {
            displays()
        };
        let (screens, [bw, bh, w, h]) = layout(c, screens, en)?;
        unsafe {
            (self.obs_add_data_path)(c"../../data/libobs/".as_ptr());
            let video = Video {
                module: c"libobs-d3d11.dll".as_ptr(),
                fps: c.fps,
                den: 1,
                bw,
                bh,
                w,
                h,
                format: 2,
                adapter: 0,
                gpu: true,
                colorspace: 2,
                range: 1,
                scale: 2,
            };
            if !(self.obs_reset_audio)(&[48000, 2]) {
                return Err(tr(en, "Не удалось включить звук", "Could not start audio").into());
            }
            let status = (self.obs_reset_video)(&video);
            if status != 0 {
                return Err(if en {
                    format!("Direct3D 11 failed to start ({status})")
                } else {
                    format!("Direct3D 11 не запустился ({status})")
                });
            }
            self.module("obs-ffmpeg", en)?;
            if demo {
                self.module("image-source", en)?
            } else {
                self.module("win-capture", en)?;
            }
            let auto = c.automatic_tracks() && !demo;
            if auto || (!demo && c.mic) || c.selected_only || (!demo && c.audio) {
                self.module("win-wasapi", en)?
            }
            if c.encoder == "auto" || c.encoder == "nvenc" {
                let _ = self.module("obs-nvenc", en);
            }
            if c.encoder == "auto" || c.encoder == "qsv" {
                let _ = self.module("obs-qsv11", en);
            }
            if c.encoder == "cpu" {
                self.module("obs-x264", en)?
            }
            (self.obs_post_load_modules)();
            let mut encoders = vec![];
            let mut id = std::ptr::null();
            while (self.obs_enum_encoder_types)(encoders.len(), &mut id) {
                encoders.push(CStr::from_ptr(id).to_string_lossy().into_owned());
            }
            println!("encoders {encoders:?}");
            let mut opts = [
                ("nvenc", "obs_nvenc_h264_tex", "NVIDIA NVENC"),
                ("amf", "h264_texture_amf", "AMD AMF"),
                ("qsv", "obs_qsv11_v2", "Intel QSV"),
                ("cpu", "obs_x264", "x264 · CPU"),
            ];
            if let Some(pref) = match primary_gpu_vendor() {
                Some(0x10DE) => Some("nvenc"),
                Some(0x1002) => Some("amf"),
                Some(0x8086) => Some("qsv"),
                _ => None,
            } && let Some(pos) = opts.iter().position(|(k, _, _)| *k == pref)
            {
                opts[..=pos].rotate_right(1);
            }
            let (_,codec,title)=opts.into_iter().find(|(k,id,_)|(c.encoder==*k||(c.encoder=="auto"&&*k!="cpu"))&&encoders.iter().any(|s|s==id)).ok_or_else(|| tr(en, "Кодировщик H.264 недоступен. Проверьте драйвер или выберите x264 в настройках.", "H.264 encoder is unavailable. Check your driver or choose x264 in Settings."))?;
            let scene = check(
                (self.obs_scene_create_private)(c"Desktop".as_ptr()),
                tr(en, "Ошибка создания сцены", "Could not create scene"),
            )?;
            let mut sources = vec![];
            for d in screens {
                let src = match if demo {
                    self.source(
                        "color_source",
                        "Test",
                        json!({"width":1280,"height":720,"color":4286633783u32}),
                    )
                } else {
                    self.source("monitor_capture",&d.name,json!({"monitor_id":d.name,"capture_cursor":c.cursor,"method":c.method,"force_sdr":true}))
                } {
                    Ok(src) => src,
                    Err(e) => {
                        (self.obs_scene_release)(scene);
                        return Err(e);
                    }
                };
                let item = match check(
                    (self.obs_scene_add)(scene, src),
                    tr(en, "Не удалось добавить монитор", "Could not add monitor"),
                ) {
                    Ok(item) => item,
                    Err(e) => {
                        (self.obs_source_release)(src);
                        (self.obs_scene_release)(scene);
                        return Err(e);
                    }
                };
                (self.obs_sceneitem_set_pos)(item, &[d.x as f32, d.y as f32]);
                sources.push(src);
                (self.obs_source_release)(src);
            }
            (self.obs_set_output_source)(0, (self.obs_scene_get_source)(scene));
            (self.obs_scene_release)(scene);
            let mut apps = Vec::new();
            let mut tracks = Vec::new();
            for route in audio::routes(c) {
                if demo && route.app.is_none() {
                    continue;
                }
                let index = if c.container == "mkv" {
                    tracks.push(route.title(en).to_owned());
                    tracks.len() - 1
                } else { 0 };
                let s = self.source(route.kind, route.app.unwrap_or(route.kind), route.settings)?;
                (self.obs_source_set_audio_mixers)(s, 1 << index);
                (self.obs_set_output_source)(route.channel, s);
                // The output channel owns this source until control() returns.
                if let Some(name) = route.app {
                    apps.push((name, s));
                }
                (self.obs_source_release)(s);
            }
            let first_auto_track = tracks.len();
            if auto {
                tracks.extend((first_auto_track..audio::MIXES)
                    .map(|i| format!("{}{i}", audio::EMPTY_TRACK_PREFIX)));
            }
            // OBS needs an audio encoder on replay outputs, including silent clips.
            if tracks.is_empty() {
                tracks.push(if !c.audio && !c.mic {
                    tr(en, "Тишина", "Silence")
                } else {
                    tr(en, "Общий звук", "Mixed audio")
                }.to_owned());
            }
            let settings=self.data(json!({"directory":dir,"format":"Astra_%CCYY-%MM-%DD_%hh-%mm-%ss","extension":c.container,"max_time_sec":c.seconds,"max_size_mb":(c.mbps+1)*c.seconds/6+32}));
            let out = (self.obs_output_create)(
                c"replay_buffer".as_ptr(),
                c"Replay".as_ptr(),
                settings,
                nil(),
            );
            (self.obs_data_release)(settings);
            check(out, tr(en, "Нет буфера OBS", "Could not create OBS replay buffer"))?;
            let mut video_options =
                json!({"rate_control":"CBR","bitrate":c.mbps*1000,"keyint_sec":1});
            if codec == "obs_x264" {
                video_options["preset"] = json!("ultrafast")
            }
            if codec == "h264_texture_amf" {
                video_options["preset"] = json!("balanced")
            }
            let vs = self.data(video_options);
            let ve =
                (self.obs_video_encoder_create)(cs(codec).as_ptr(), c"H264".as_ptr(), vs, nil());
            (self.obs_data_release)(vs);
            if ve.is_null() {
                (self.obs_output_release)(out);
                return Err(tr(en, "Ошибка создания H.264", "Could not create H.264 encoder").into());
            }
            (self.obs_encoder_set_video)(ve, (self.obs_get_video)());
            (self.obs_output_set_video_encoder)(out, ve);
            let mut aes = Vec::with_capacity(tracks.len());
            for (index, label) in tracks.iter().enumerate() {
                let audio = self.data(json!({"bitrate":160}));
                let ae = (self.obs_audio_encoder_create)(
                    c"ffmpeg_aac".as_ptr(), cs(label).as_ptr(), audio, index, nil(),
                );
                (self.obs_data_release)(audio);
                if ae.is_null() {
                    for prev in aes {
                        (self.obs_encoder_release)(prev);
                    }
                    (self.obs_encoder_release)(ve);
                    (self.obs_output_release)(out);
                    return Err(tr(en, "Ошибка создания AAC", "Could not create AAC encoder").into());
                }
                (self.obs_encoder_set_audio)(ae, (self.obs_get_audio)());
                (self.obs_output_set_audio_encoder)(out, ae, index);
                aes.push(ae);
            }
            (self.signal_handler_connect)(
                (self.obs_output_get_signal_handler)(out),
                c"saved".as_ptr(),
                saved,
                nil(),
            );
            let result = if (self.obs_output_start)(out) {
                let automatic = auto.then_some((first_auto_track, Duration::from_secs((c.seconds + 3).into())));
                self.control(out, dir, ve, &aes, &sources, &apps, &format!("{title} · {w}×{h}"), automatic, tracks, en)
            } else {
                Err(if en {
                    format!("{title} failed to start. Lower the resolution or choose another encoder.")
                } else {
                    format!("{title} не запустился. Снизьте разрешение или выберите другой кодировщик.")
                })
            };
            if (self.obs_output_active)(out) {
                (self.obs_output_force_stop)(out);
            }
            (self.obs_output_release)(out);
            for ae in aes {
                (self.obs_encoder_release)(ae);
            }
            (self.obs_encoder_release)(ve);

            result
        }
    }
    fn last_error(&self, output: Ptr, fallback: &str) -> String {
        unsafe {
            let ptr = (self.obs_output_get_last_error)(output);
            if ptr.is_null() {
                return fallback.to_owned();
            }
            let text = CStr::from_ptr(ptr).to_string_lossy().trim().to_owned();
            if text.is_empty() { fallback.to_owned() } else { text }
        }
    }
    fn start_recording(&self, dir: &Path, ve: Ptr, aes: &[Ptr], tracks: Vec<String>, en: bool) -> Result<Recording, String> {
        let (path, name) = next_recording_path(dir);
        unsafe {
            REC_STOPPED.store(false, Ordering::Release);
            let settings = self.data(json!({"path": path}));
            let rec_out = (self.obs_output_create)(
                c"ffmpeg_muxer".as_ptr(),
                c"Record".as_ptr(),
                settings,
                nil(),
            );
            (self.obs_data_release)(settings);
            check(rec_out, tr(en, "Не удалось создать запись MKV", "Could not create MKV recording output"))?;
            (self.obs_output_set_video_encoder)(rec_out, ve);
            for (index, &ae) in aes.iter().enumerate() {
                (self.obs_output_set_audio_encoder)(rec_out, ae, index);
            }
            (self.signal_handler_connect)(
                (self.obs_output_get_signal_handler)(rec_out),
                c"stop".as_ptr(),
                rec_stopped,
                nil(),
            );
            if !(self.obs_output_start)(rec_out) {
                let err = self.last_error(
                    rec_out,
                    tr(en, "Не удалось начать запись MKV", "Could not start MKV recording"),
                );
                (self.obs_output_release)(rec_out);
                return Err(err);
            }
            event(&format!("rec_started {}", json!(name)));
            Ok(Recording { out: rec_out, path, name, tracks, stopping: None })
        }
    }
    fn finish_recording(&self, r: Recording, en: bool) {
        unsafe {
            if r.stopping.is_none() && (self.obs_output_active)(r.out) {
                (self.obs_output_stop)(r.out);
            }
            let deadline = Instant::now() + Duration::from_secs(5);
            while !REC_STOPPED.swap(false, Ordering::AcqRel)
                && (self.obs_output_active)(r.out)
                && Instant::now() < deadline
            {
                thread::sleep(Duration::from_millis(40));
            }
            if (self.obs_output_active)(r.out) {
                (self.obs_output_force_stop)(r.out);
            }
            self.report_recording(r, en);
        }
    }
    fn report_recording(&self, r: Recording, en: bool) {
        let ok = r.path.metadata().is_ok_and(|m| m.is_file() && m.len() > 0);
        if ok {
            event(&format!("rec_saved {}", json!({"name": r.name, "tracks": r.tracks})));
        } else {
            let err = self.last_error(
                r.out,
                tr(en, "Запись не сохранилась. Проверьте свободное место.", "Recording was not saved. Check free disk space."),
            );
            event(&format!("rec_error {}", json!(err)));
        }
        unsafe {
            (self.obs_output_release)(r.out);
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn control(&self, out: Ptr, dir: &Path, ve: Ptr, aes: &[Ptr], sources: &[Ptr], apps: &[(&str, Ptr)], title: &str,
        automatic: Option<(usize, Duration)>, mut track_names: Vec<String>, en: bool) -> Result<(), String> {
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in std::io::stdin().lock().lines().map_while(Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        let start = Instant::now();
        let mut next_check = start;
        let mut connected = Vec::new();
        let mut slots = Vec::new();
        if let Some((first, _)) = automatic {
            slots.resize_with(audio::MIXES - first, || None);
        }
        let mut overflow = false;
        let mut mux_pending = false;
        let mut names_dirty = false;
        let mut save_tracks: Vec<String> = Vec::new();
        let mut saving: Option<Instant> = None;
        let mut rec: Option<Recording> = None;
        let mut ready = false;
        let mut missing: Option<Instant> = None;
        let outcome = loop {
            unsafe {
                if !(self.obs_output_active)(out) {
                    break Err(tr(en, "Кодировщик остановился", "Encoder stopped").into());
                }
                if names_dirty && !mux_pending && rec.is_none() {
                    for (track, name) in track_names.iter().enumerate() {
                        let enc = (self.obs_output_get_audio_encoder)(out, track);
                        if !enc.is_null() {
                            (self.obs_encoder_set_name)(enc, cs(name).as_ptr());
                        }
                    }
                    names_dirty = false;
                }
                if Instant::now() >= next_check && (!apps.is_empty() || automatic.is_some()) {
                    next_check = Instant::now() + Duration::from_millis(800);
                    // Keep adding newly audible apps even during an active recording.
                    // Defer obs_encoder_set_name while any muxer is active/opening to avoid races;
                    // track titles assigned mid-recording are reported in rec_saved/saved metadata.
                    if let Some((first, retained)) = automatic {
                        let pin_used = rec.is_some();
                        let rename_now = !mux_pending && rec.is_none();
                        match self.assign_audio_slots(out, &mut slots, first, retained, pin_used, rename_now) {
                            Ok((full, assigned)) => {
                                for (track, name) in assigned {
                                    if let Some(slot) = track_names.get_mut(track) {
                                        *slot = name.clone();
                                    }
                                    if let Some(active) = rec.as_mut()
                                        && let Some(slot) = active.tracks.get_mut(track)
                                    {
                                        *slot = name;
                                    }
                                    if !rename_now {
                                        names_dirty = true;
                                    }
                                }
                                if overflow != full {
                                    overflow = full;
                                    event(&format!("audio_limit {full}"));
                                }
                            }
                            Err(e) => eprintln!("Audio session enumeration: {e}"),
                        }
                    }
                    let current: Vec<_> = apps.iter()
                        .filter_map(|(name, source)| self.connected(*source).then_some(*name))
                        .chain(slots.iter().flatten().map(|slot| slot.name.as_str()))
                        .map(str::to_owned).collect();
                    if current != connected {
                        event(&format!("audio {}", json!(current)));
                        connected = current;
                    }
                }
                let visible = sources.iter().all(|s| (self.obs_source_get_width)(*s) > 0);
                if ready && !visible {
                    if missing.get_or_insert_with(Instant::now).elapsed().as_secs() > 12 {
                        break Err(
                            tr(en, "Захват экрана прервался. Проверьте подключение монитора.", "Screen capture stopped. Check your monitor connection.")
                                .into(),
                        );
                    }
                } else {
                    missing = None
                }
                if !ready {
                    if visible && (self.obs_output_get_total_frames)(out) > 0 {
                        ready = true;
                        event(&format!("ready {title}"));
                    } else if start.elapsed().as_secs() > 12 {
                        break Err(tr(en, "Нет кадров. Смените метод захвата или проверьте доступ к экрану.", "No frames captured. Switch capture method or check screen access.").into());
                    }
                }
                if SAVED.swap(false, Ordering::AcqRel) {
                    mux_pending = false;
                    saving = None;
                    if let Some(name) = self.saved_clip(out) {
                        event(&format!("saved {}", json!({"name": name, "tracks": save_tracks})));
                    } else {
                        event("timeout");
                    }
                    save_tracks.clear();
                }
                if saving.is_some_and(|s| s.elapsed().as_secs() > 30) {
                    saving = None;
                    mux_pending = false;
                    save_tracks.clear();
                    event("timeout")
                }
                if REC_STOPPED.swap(false, Ordering::AcqRel)
                    && let Some(finished) = rec.take()
                {
                    self.report_recording(finished, en);
                }
                if rec.as_ref().is_some_and(|r| r.stopping.is_some_and(|t| t.elapsed().as_secs() > 15))
                    && let Some(finished) = rec.take()
                {
                    if (self.obs_output_active)(finished.out) {
                        (self.obs_output_force_stop)(finished.out);
                    }
                    self.report_recording(finished, en);
                }
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(cmd) if cmd == "save" && ready && saving.is_none() => {
                        let mut data = CallData::default();
                        let ok = (self.proc_handler_call)(
                            (self.obs_output_get_proc_handler)(out),
                            c"save".as_ptr(),
                            &mut data,
                        );
                        if !data.stack.is_null() {
                            (self.bfree)(data.stack);
                        }
                        if ok {
                            saving = Some(Instant::now());
                            save_tracks = track_names.clone();
                            mux_pending = true;
                        } else {
                            event("timeout")
                        }
                    }
                    Ok(cmd) if cmd == "rec_start" && ready && rec.is_none() => {
                        match self.start_recording(dir, ve, aes, track_names.clone(), en) {
                            Ok(active) => rec = Some(active),
                            Err(e) => event(&format!("rec_error {}", json!(e))),
                        }
                    }
                    Ok(cmd) if cmd == "rec_stop" => {
                        if let Some(active) = rec.as_mut() && active.stopping.is_none() {
                            (self.obs_output_stop)(active.out);
                            active.stopping = Some(Instant::now());
                            event("rec_stopping");
                        }
                    }
                    Ok(cmd) if cmd == "stop" => break Ok(()),
                    Err(mpsc::RecvTimeoutError::Disconnected) => break Ok(()),
                    _ => (),
                }
            }
        };
        if let Some(active) = rec.take() {
            self.finish_recording(active, en);
        }
        outcome
    }
}
pub fn run(c: &Config, dir: &Path, demo: bool) -> Result<(), String> {
    let en = env_en();
    if !c.valid() {
        return Err(tr(en, "Некорректные настройки", "Invalid settings").into());
    }
    unsafe {
        let lib = Obs::load().map_err(|e| format!("OBS Studio 32 · {e}"))?;
        if (lib.obs_get_version)() >> 24 != 32 {
            return Err(tr(en, "Требуется OBS Studio 32.x", "OBS Studio 32.x is required").into());
        }
        let cache = std::env::current_exe()
            .map_err(|e| e.to_string())?
            .with_file_name("modules");
        std::fs::create_dir_all(&cache).map_err(|e| e.to_string())?;
        if !(lib.obs_startup)(
            c"en-US".as_ptr(),
            cs(&cache.to_string_lossy()).as_ptr(),
            nil(),
        ) {
            return Err(tr(en, "Не удалось запустить OBS", "Could not start OBS").into());
        }
        let result = lib.record(c, dir, demo, en);
        // Release scene items and wait for deferred source destruction before tearing down D3D.
        for i in 0..audio::CHANNELS {
            (lib.obs_set_output_source)(i, nil());
        }
        (lib.obs_wait_for_destroy_queue)();
        (lib.obs_shutdown)();
        result
    }
}

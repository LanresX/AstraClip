//! The libobs ABI is isolated in a short-lived recording process.
//! A closed control pipe always ends the session, including after a UI crash.
use crate::{audio, model::*};
use serde_json::{Value, json};
use std::{
    ffi::{CStr, CString, c_char, c_void},
    io::BufRead,
    path::Path,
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
 obs_output_active(Ptr)->bool;
 obs_output_get_total_frames(Ptr)->i32;
 obs_output_force_stop(Ptr);
 obs_output_release(Ptr);
 obs_output_get_proc_handler(Ptr)->Ptr;
 obs_output_get_signal_handler(Ptr)->Ptr;
 signal_handler_connect(Ptr,Str,Callback,Ptr);
 proc_handler_call(Ptr,Str,*mut CallData)->bool;
}
static SAVED: AtomicBool = AtomicBool::new(false);
struct AudioSlot {
    name: String,
    source: Ptr,
    last_connected: Instant,
}
extern "C" fn saved(_: Ptr, _: Ptr) {
    SAVED.store(true, Ordering::Release)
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
    ) -> Result<bool, windows::core::Error> {
        let now = Instant::now();
        for slot in slots.iter_mut().flatten() {
            if self.connected(slot.source) {
                slot.last_connected = now;
            }
        }
        let mut overflow = false;
        for name in audio::playing_applications()? {
            if slots.iter().flatten().any(|slot| slot.name.eq_ignore_ascii_case(&name)) {
                continue;
            }
            let free = slots.iter().position(|slot| slot.is_none())
                .or_else(|| slots.iter().position(|slot| slot.as_ref()
                    .is_some_and(|s| now.duration_since(s.last_connected) > retained)));
            let Some(index) = free else {
                overflow = true;
                continue;
            };
            let Ok(source) = self.source("wasapi_process_output_capture", &name, audio::app_settings(&name))
            else { continue };
            unsafe {
                let track = first_track + index;
                (self.obs_encoder_set_name)((self.obs_output_get_audio_encoder)(output, track), cs(&name).as_ptr());
                (self.obs_source_set_audio_mixers)(source, 1 << track);
                (self.obs_set_output_source)(2 + index as u32, source);
                (self.obs_source_release)(source);
            }
            slots[index] = Some(AudioSlot { name, source, last_connected: now });
        }
        Ok(overflow)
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
            let opts = [
                ("amf", "h264_texture_amf", "AMD AMF"),
                ("nvenc", "obs_nvenc_h264_tex", "NVIDIA NVENC"),
                ("qsv", "obs_qsv11_v2", "Intel QSV"),
                ("cpu", "obs_x264", "x264 · CPU"),
            ];
            let (_,codec,title)=opts.into_iter().find(|(k,id,_)|(c.encoder==*k||(c.encoder=="auto"&&*k!="cpu"))&&encoders.iter().any(|s|s==id)).ok_or_else(|| tr(en, "Кодировщик H.264 недоступен. Проверьте драйвер или выберите x264 в настройках.", "H.264 encoder is unavailable. Check your driver or choose x264 in Settings."))?;
            let scene = check(
                (self.obs_scene_create_private)(c"Desktop".as_ptr()),
                tr(en, "Ошибка создания сцены", "Could not create scene"),
            )?;
            let mut sources = vec![];
            for d in screens {
                let src = if demo {
                    self.source(
                        "color_source",
                        "Test",
                        json!({"width":1280,"height":720,"color":4286633783u32}),
                    )?
                } else {
                    self.source("monitor_capture",&d.name,json!({"monitor_id":d.name,"capture_cursor":c.cursor,"method":c.method,"force_sdr":true}))?
                };
                let item = check(
                    (self.obs_scene_add)(scene, src),
                    tr(en, "Не удалось добавить монитор", "Could not add monitor"),
                )?;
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
            check(ve, tr(en, "Ошибка создания H.264", "Could not create H.264 encoder"))?;
            (self.obs_encoder_set_video)(ve, (self.obs_get_video)());
            (self.obs_output_set_video_encoder)(out, ve);
            (self.obs_encoder_release)(ve);
            for (index, label) in tracks.iter().enumerate() {
                let audio = self.data(json!({"bitrate":160}));
                let ae = (self.obs_audio_encoder_create)(
                    c"ffmpeg_aac".as_ptr(), cs(label).as_ptr(), audio, index, nil(),
                );
                (self.obs_data_release)(audio);
                check(ae, tr(en, "Ошибка создания AAC", "Could not create AAC encoder"))?;
                (self.obs_encoder_set_audio)(ae, (self.obs_get_audio)());
                (self.obs_output_set_audio_encoder)(out, ae, index);
                (self.obs_encoder_release)(ae);
            }
            (self.signal_handler_connect)(
                (self.obs_output_get_signal_handler)(out),
                c"saved".as_ptr(),
                saved,
                nil(),
            );
            let result = if (self.obs_output_start)(out) {
                let automatic = auto.then_some((first_auto_track, Duration::from_secs((c.seconds + 3).into())));
                self.control(out, &sources, &apps, &format!("{title} · {w}×{h}"), automatic, en)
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

            result
        }
    }
    fn control(&self, out: Ptr, sources: &[Ptr], apps: &[(&str, Ptr)], title: &str,
        automatic: Option<(usize, Duration)>, en: bool) -> Result<(), String> {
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
        let mut saving: Option<Instant> = None;
        let mut ready = false;
        let mut missing: Option<Instant> = None;
        loop {
            unsafe {
                if !(self.obs_output_active)(out) {
                    return Err(tr(en, "Кодировщик остановился", "Encoder stopped").into());
                }
                if Instant::now() >= next_check && (!apps.is_empty() || automatic.is_some()) {
                    next_check = Instant::now() + Duration::from_millis(800);
                    // The muxer reads encoder names when opening the file.
                    if let Some((first, retained)) = automatic && !mux_pending {
                        match self.assign_audio_slots(out, &mut slots, first, retained) {
                            Ok(full) if overflow != full => {
                                overflow = full;
                                event(&format!("audio_limit {full}"));
                            }
                            Err(e) => eprintln!("Audio session enumeration: {e}"),
                            _ => {}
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
                        return Err(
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
                        return Err(tr(en, "Нет кадров. Смените метод захвата или проверьте доступ к экрану.", "No frames captured. Switch capture method or check screen access.").into());
                    }
                }
                if SAVED.swap(false, Ordering::AcqRel) {
                    mux_pending = false;
                    saving = None;
                    if let Some(name) = self.saved_clip(out) {
                        event(&format!("saved {}", json!(name)));
                    } else {
                        event("timeout");
                    }
                }
                if saving.is_some_and(|s| s.elapsed().as_secs() > 30) {
                    saving = None;
                    event("timeout")
                }
                match rx.recv_timeout(Duration::from_millis(200)) {
                    Ok(cmd) if cmd == "save" && ready && saving.is_none() => {
                        let mut data = CallData::default();
                        if (self.proc_handler_call)(
                            (self.obs_output_get_proc_handler)(out),
                            c"save".as_ptr(),
                            &mut data,
                        ) {
                            saving = Some(Instant::now());
                            mux_pending = true;
                        } else {
                            event("timeout")
                        }
                    }
                    Ok(cmd) if cmd == "stop" => break,
                    Err(mpsc::RecvTimeoutError::Disconnected) => break,
                    _ => (),
                }
            }
        }
        Ok(())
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

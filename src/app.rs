use crate::{feedback::FeedbackKind, hotkey::{self, Hotkey}, model::*, spawn_engine};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Instant, UNIX_EPOCH},
};
use windows::Win32::{Foundation::{HWND, LPARAM}, UI::WindowsAndMessaging::GetForegroundWindow};

fn default_lang() -> String {
    "ru".into()
}
#[derive(Serialize, Deserialize)]
struct Prefs {
    config: Config,
    stars: BTreeSet<String>,
    #[serde(default)]
    edits: BTreeMap<String, ClipEdit>,
    #[serde(default)]
    track_names: BTreeMap<String, TrackMeta>,
    #[serde(default = "default_lang")]
    lang: String,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            config: Config::default(),
            stars: BTreeSet::new(),
            edits: BTreeMap::new(),
            track_names: BTreeMap::new(),
            lang: default_lang(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct TrackMeta {
    size: u64,
    time: u64,
    names: Vec<String>,
}
#[derive(Clone, Serialize, Deserialize)]
struct ClipEdit {
    size: u64,
    time: u64,
    muted: Vec<usize>,
    start: f64,
    end: f64,
    cuts: Vec<[f64; 2]>,
    #[serde(default)]
    audio_cuts: BTreeMap<usize, Vec<[f64; 2]>>,
}
struct Session {
    child: Child,
    _job: Option<crate::Job>,
    events: Receiver<String>,
    since: Instant,
    ready: bool,
    saving: bool,
    rec_starting: bool,
    recording: bool,
    rec_stopping: bool,
    rec_since: Option<Instant>,
    save_target: HWND,
    rec_target: HWND,
    connected: Vec<String>,
    hotkey: Option<Hotkey>,
    audio_limit: bool,
}
pub struct App {
    hwnd: HWND,
    base: PathBuf,
    default_clips: PathBuf,
    pub clips: PathBuf,
    clips_changed: bool,
    picked_folder: Option<String>,
    prefs: Prefs,
    session: Option<Session>,
    initialized: bool,
    pub dirty: bool,
    note: String,
    problem: String,
    files: Vec<Value>,
    applications: Vec<String>,
    pub media: crate::media::Media,
    pending_media: VecDeque<Value>,
    exporting: bool,
    retry: Option<Instant>,
    feedback: VecDeque<(FeedbackKind, bool, HWND)>,
}
fn file_key(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}
impl App {
    pub fn new(hwnd: HWND, base: PathBuf, default_clips: PathBuf) -> Self {
        let prefs = fs::read(base.join("settings.json"))
            .ok()
            .and_then(|b| {
                let raw = serde_json::from_slice::<Value>(&b).ok()?;
                let missing_rec_key = raw.pointer("/config/rec_key").is_none();
                let mut p = serde_json::from_value::<Prefs>(raw).ok()?;
                p.lang = normalize_lang(&p.lang);
                if missing_rec_key && p.config.rec_key == p.config.key && p.config.rec_key_combo == p.config.key_combo {
                    p.config.rec_key = if p.config.key == 9 { 10 } else { 9 };
                }
                if p.config.selected_only && p.config.audio_apps.len()+usize::from(p.config.mic)>crate::audio::MIXES {
                    p.config.container="mp4".into();
                }
                Some(p)
            })
            .filter(|p| p.config.valid())
            .unwrap_or_default();
        let desired_clips = resolve_clips_dir(&prefs.config.clips_dir, default_clips.clone());
        let (clips, problem) = if fs::create_dir_all(&desired_clips).is_ok() {
            (desired_clips, String::new())
        } else {
            let _ = fs::create_dir_all(&default_clips);
            (
                default_clips.clone(),
                tr(
                    prefs.lang == "en",
                    "Выбранная папка клипов недоступна. Используется папка по умолчанию.",
                    "The chosen clips folder is unavailable. Using the default folder.",
                )
                .into(),
            )
        };
        let mut a = Self {
            media: crate::media::Media::new(&base, &clips, hwnd.0 as usize),
            pending_media: VecDeque::new(),
            exporting: false,
            retry: None,
            feedback: VecDeque::new(),
            hwnd,
            base,
            default_clips,
            clips,
            clips_changed: false,
            picked_folder: None,
            prefs,
            session: None,
            initialized: false,
            dirty: false,
            note: String::new(),
            problem,
            files: vec![],
            applications: vec![],
        };
        a.scan();
        a
    }
    pub fn take_clips_changed(&mut self) -> bool {
        std::mem::take(&mut self.clips_changed)
    }
    fn is_en(&self) -> bool {
        self.prefs.lang == "en"
    }
    fn export_dir(&self) -> PathBuf {
        self.clips.join("Exported")
    }
    fn scan_dir(&self, dir: &std::path::Path, rel_dir: &str, items: &mut Vec<Value>) -> bool {
        let Ok(entries) = fs::read_dir(dir) else { return false };
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let lower = name.to_ascii_lowercase();
            let is_mp4 = lower.ends_with(".mp4");
            if !is_mp4 && !lower.ends_with(".mkv") {
                continue;
            }
            let Ok(meta) = e.metadata() else { continue };
            if !meta.is_file() || meta.len() == 0 {
                continue;
            }
            let time = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
                .unwrap_or_default()
                .as_millis() as u64;
            let key = file_key(rel_dir, &name);
            let edit = self.prefs.edits.get(&key)
                .filter(|e| e.size == meta.len() && e.time == time);
            let exported = rel_dir == "Exported" || (is_mp4 && lower.contains("_mix_"));
            items.push(json!({"name":name,"dir":rel_dir,"exported":exported,"size":meta.len(),"time":time,"star":self.prefs.stars.contains(&key),"edit":edit}));
        }
        true
    }
    fn find_file(&self, name: &str, dir: Option<&str>) -> Option<&Value> {
        if let Some(d) = dir {
            self.files
                .iter()
                .find(|f| f["name"].as_str() == Some(name) && f["dir"].as_str() == Some(d))
        } else {
            self.files.iter().find(|f| f["name"].as_str() == Some(name))
        }
    }
    fn file_path(&self, name: &str, dir: Option<&str>) -> Option<PathBuf> {
        let file = self.find_file(name, dir)?;
        let fname = file["name"].as_str()?;
        let sub = file["dir"].as_str().unwrap_or("");
        Some(if sub == "Exported" {
            self.export_dir().join(fname)
        } else {
            self.clips.join(fname)
        })
    }
    fn scan(&mut self) {
        let mut items = vec![];
        let root_ok = self.scan_dir(&self.clips, "", &mut items);
        if !root_ok {
            self.problem = tr(self.is_en(), "Нет доступа к папке клипов", "No access to the clips folder").into();
        }
        let exp = self.export_dir();
        if exp.is_dir() {
            let _ = self.scan_dir(&exp, "Exported", &mut items);
        }
        items.sort_by_key(|x| std::cmp::Reverse(x["time"].as_u64()));
        self.files = items;
        if root_ok
            && !self.files.is_empty()
            && self.clips == resolve_clips_dir(&self.prefs.config.clips_dir, self.default_clips.clone())
        {
            let present: BTreeSet<String> = self
                .files
                .iter()
                .filter_map(|f| Some(file_key(f["dir"].as_str().unwrap_or(""), f["name"].as_str()?)))
                .collect();
            self.prefs.edits.retain(|k, _| present.contains(k));
            self.prefs.track_names.retain(|k, _| present.contains(k));
            self.prefs.stars.retain(|k| present.contains(k));
        }
    }
    fn persist(&self) -> std::io::Result<()> {
        let tmp = self.base.join("settings.tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.prefs)?)?;
        fs::rename(tmp, self.base.join("settings.json"))
    }
    pub fn snapshot(&mut self) -> String {
        self.dirty = false;
        let s = self.session.as_ref();
        json!({"lang":self.prefs.lang,"config":self.prefs.config,"monitors":displays(),"files":self.files,"folder":self.clips,
 "exportFolder":self.export_dir(),
 "defaultFolder":self.default_clips,"pickedFolder":self.picked_folder.take(),
 "applications":self.applications,"maxApps":crate::audio::MAX_APPS,
 "connected":s.map(|s|s.connected.as_slice()).unwrap_or_default(),
 "hotkey":s.and_then(|s| s.hotkey.as_ref().map(|h| h.status(hotkey::SAVE_ID))),
 "recHotkey":s.and_then(|s| s.hotkey.as_ref().map(|h| h.status(hotkey::REC_ID))),
 "audioLimit":s.is_some_and(|s|s.audio_limit),
 "error":self.problem,"note":std::mem::take(&mut self.note),"active":s.is_some(),
 "ready":s.is_some_and(|s|s.ready),"saving":s.is_some_and(|s|s.saving),
 "recStarting":s.is_some_and(|s|s.rec_starting),
 "recording":s.is_some_and(|s|s.recording),
 "recStopping":s.is_some_and(|s|s.rec_stopping),
 "recSeconds":s.and_then(|s| s.rec_since.map(|t| t.elapsed().as_secs())).unwrap_or(0)}).to_string()
    }
    fn start(&mut self) -> Result<(), String> {
        if self.session.is_some() {
            return Ok(());
        }
        self.retry=None;
        let c = &self.prefs.config;
        layout(c, displays(), self.is_en())?;
        let (mut child, job) = spawn_engine(&self.base, &self.clips, c, false, &self.prefs.lang)?;
        let hotkey = Some(Hotkey::install(
            self.hwnd,
            &[(hotkey::SAVE_ID, c.key, c.key_combo), (hotkey::REC_ID, c.rec_key, c.rec_key_combo)],
        ));
        let stderr = child.stderr.take().unwrap();
        let (tx, events) = mpsc::channel();
        let wake_hwnd = self.hwnd.0 as usize;
        thread::spawn(move || {
            for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                let s = String::from_utf8_lossy(&line);
                if let Some(msg) = s.trim().strip_prefix("ASTRA ") {
                    let _ = tx.send(msg.to_string());
                    crate::window::wake_raw(wake_hwnd);
                }
            }
            let _ = tx.send("ended".into());
            crate::window::wake_raw(wake_hwnd);
        });
        self.session = Some(Session {
            child,
            _job: job,
            events,
            since: Instant::now(),
            ready: false,
            saving: false,
            rec_starting: false,
            recording: false,
            rec_stopping: false,
            rec_since: None,
            save_target: HWND::default(),
            rec_target: HWND::default(),
            connected: vec![],
            hotkey,
            audio_limit: false,
        });
        Ok(())
    }
    pub fn stop(&mut self) {
        if let Some(mut s) = self.session.take() {
            drop(s.hotkey.take());
            let wait_ticks = if s.recording || s.rec_starting || s.rec_stopping { 240 } else { 60 };
            if let Some(mut input) = s.child.stdin.take() {
                let _ = input.write_all(b"stop\n");
            }
            let mut exited = false;
            for _ in 0..wait_ticks {
                if let Ok(Some(_)) = s.child.try_wait() {
                    exited = true;
                    break;
                }
                thread::sleep(std::time::Duration::from_millis(25));
            }
            if !exited {
                let _ = s.child.kill();
                let _ = s.child.wait();
            }
            let mut saved_tracks = Vec::new();
            while let Ok(msg) = s.events.try_recv() {
                let payload = msg.strip_prefix("rec_saved ").or_else(|| msg.strip_prefix("saved "));
                if let Some(payload) = payload
                    && let (Some(name), Some(tracks)) = parse_saved_event(payload)
                {
                    saved_tracks.push((name, tracks));
                }
            }
            if !saved_tracks.is_empty() {
                self.scan();
                for (name, tracks) in saved_tracks {
                    self.save_track_names(&name, tracks);
                }
            }
        }
    }
    pub fn poll(&mut self) {
        if self.initialized && self.session.is_none() {
            let since=self.retry.get_or_insert_with(Instant::now);
            if since.elapsed().as_secs()>=12 {
                self.handle(json!({"cmd":"start"}));
            }
        }
        let en = self.is_en();
        while let Some(s) = self.session.as_mut() {
            let Ok(msg) = s.events.try_recv() else {
                if !s.ready && s.since.elapsed().as_secs() > 35 {
                    self.stop();
                    self.problem = tr(en, "OBS не успела запуститься", "OBS timed out while starting").into();
                    self.dirty = true;
                }
                break;
            };
            self.dirty = true;
            if msg.starts_with("ready ") {
                s.ready = true;
            } else if let Some(names) = msg.strip_prefix("audio ") {
                s.connected = serde_json::from_str(names).unwrap_or_default();
            } else if let Some(status) = msg.strip_prefix("audio_limit ") {
                s.audio_limit = status == "true";
            } else if let Some(payload) = msg.strip_prefix("saved ") {
                s.saving = false;
                let save_target = s.save_target;
                self.scan();
                let (name, tracks) = parse_saved_event(payload);
                if let Some(name) = name
                    && self.files.iter().any(|file| file["name"].as_str() == Some(name.as_str()))
                {
                    if let Some(tracks) = tracks {
                        self.save_track_names(&name, tracks);
                    }
                    self.feedback.push_back((FeedbackKind::ClipSaved, self.prefs.config.save_sound, save_target));
                } else {
                    self.problem = tr(en, "Клип не появился в папке. Проверьте свободное место.", "Clip did not appear in the folder. Check free disk space.").into();
                }
            } else if msg.starts_with("rec_started ") {
                s.rec_starting = false;
                s.recording = true;
                s.rec_stopping = false;
                s.rec_since = Some(Instant::now());
                let rec_target = s.rec_target;
                self.feedback.push_back((FeedbackKind::RecStarted, self.prefs.config.save_sound, rec_target));
            } else if msg == "rec_stopping" {
                s.rec_stopping = true;
            } else if let Some(payload) = msg.strip_prefix("rec_saved ") {
                s.rec_starting = false;
                s.recording = false;
                s.rec_stopping = false;
                s.rec_since = None;
                let rec_target = s.rec_target;
                self.scan();
                let (name, tracks) = parse_saved_event(payload);
                if let Some(name) = name
                    && self.files.iter().any(|file| file["name"].as_str() == Some(name.as_str()))
                {
                    if let Some(tracks) = tracks {
                        self.save_track_names(&name, tracks);
                    }
                    self.feedback.push_back((FeedbackKind::RecSaved, self.prefs.config.save_sound, rec_target));
                    self.note = tr(en, "Запись сохранена", "Recording saved").into();
                } else {
                    self.problem = tr(en, "Запись не появилась в папке. Проверьте свободное место.", "Recording did not appear in the folder. Check free disk space.").into();
                }
            } else if let Some(err) = msg.strip_prefix("rec_error ") {
                s.rec_starting = false;
                s.recording = false;
                s.rec_stopping = false;
                s.rec_since = None;
                self.problem = serde_json::from_str::<String>(err).unwrap_or_else(|_| err.to_owned());
            } else if msg == "timeout" {
                s.saving = false;
                self.problem = tr(en, "Клип не сохранился. Проверьте свободное место.", "Clip was not saved. Check free disk space.").into()
            } else if let Some(e) = msg.strip_prefix("error ") {
                self.problem = e.into();
                self.stop();
            } else if msg == "ended" {
                let log = self.base.join("engine.log");
                self.problem = if en {
                    format!("Recording stopped. Log: {}", log.display())
                } else {
                    format!("Запись прервалась. Журнал в {}", log.display())
                };
                self.stop();
            }
        }
    }
    pub fn take_saved_feedback(&mut self) -> Option<(FeedbackKind, bool, HWND, bool)> {
        let en = self.is_en();
        self.feedback.pop_front().map(|(kind, sound, target)| (kind, sound, target, en))
    }
    pub fn on_hotkey(&mut self, id: usize, time: u32) {
        self.dispatch_hotkey(id, time, "global shortcut");
    }
    pub fn on_raw_input(&mut self, time: u32, input: LPARAM) {
        let matched = self.session.as_mut()
            .and_then(|s| s.hotkey.as_mut())
            .and_then(|h| h.raw_press(input));
        if let Some(id) = matched {
            self.dispatch_hotkey(id, time, "raw input");
        }
    }
    fn dispatch_hotkey(&mut self, id: usize, time: u32, source: &str) {
        let Some(session) = self.session.as_mut() else { return };
        let Some(hotkey) = session.hotkey.as_mut() else { return };
        if !hotkey.accept(id, time) {
            return;
        }
        let stamp = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let (action, status, cmd) = if id == hotkey::REC_ID {
            let st = if session.rec_stopping { "stopping" } else if session.recording { "recording" } else if session.rec_starting { "starting" } else if session.ready { "ready" } else { "warming up" };
            ("record", st, "rec_toggle")
        } else {
            let st = if session.saving { "busy" } else if session.ready { "ready" } else { "warming up" };
            ("save", st, "save")
        };
        let _ = fs::write(self.base.join("hotkey.log"), format!("{stamp} {source} {action} {status}\n"));
        self.handle(json!({"cmd": cmd}));
    }
    pub fn busy(&self) -> bool {
        self.exporting || self.session.as_ref().is_some_and(|s| s.saving || s.rec_stopping)
    }
    fn save_track_names(&mut self, name: &str, names: Vec<String>) {
        if !names.iter().any(|s| !s.is_empty() && !s.starts_with(crate::audio::EMPTY_TRACK_PREFIX)) {
            return;
        }
        let Some(file) = self.find_file(name, Some("")) else { return };
        let (Some(size), Some(time)) = (file["size"].as_u64(), file["time"].as_u64()) else { return };
        self.prefs.track_names.insert(file_key("", name), TrackMeta { size, time, names });
        let _ = self.persist();
    }
    fn fail_media(&mut self, cmd: &str, v: &Value, msg: String) {
        if cmd == "export" {
            self.exporting = false;
        }
        self.problem = msg.clone();
        self.dirty = true;
        self.pending_media.push_back(json!({
            "cmd": cmd,
            "name": v["name"],
            "id": v["id"],
            "error": msg,
        }));
    }
    pub fn handle(&mut self, mut v: Value) {
        let cmd = v["cmd"].as_str().unwrap_or("").to_owned();
        if matches!(cmd.as_str(),"preview"|"poster"|"export"|"release") {
            let en = self.is_en();
            let mut rel = String::new();
            if cmd != "release" {
                let Some(name) = v["name"].as_str().map(str::to_owned) else {
                    self.fail_media(&cmd, &v, tr(en, "Не указан клип", "No clip specified").into());
                    return;
                };
                let dir_opt = v["dir"].as_str().map(str::to_owned);
                let Some(file) = self.find_file(&name, dir_opt.as_deref()) else {
                    self.fail_media(&cmd, &v, tr(en, "Клип не найден", "Clip not found").into());
                    return;
                };
                let sub = file["dir"].as_str().unwrap_or("");
                rel = if sub.is_empty() { name.clone() } else { format!("{sub}/{name}") };
                if cmd == "preview"
                    && let Some(meta) = self.prefs.track_names.get(&file_key(sub, &name))
                    && file["size"].as_u64() == Some(meta.size)
                    && file["time"].as_u64() == Some(meta.time)
                {
                    let names = meta.names.clone();
                    v["trackNames"] = json!(names);
                }
            }
            if cmd == "export" && self.exporting {
                self.fail_media(&cmd, &v, tr(en, "Экспорт уже выполняется", "Export is already running").into());
                return;
            }
            if cmd == "export" {
                self.exporting = true;
                v["exportDir"] = json!(self.export_dir());
            }
            if !rel.is_empty() {
                v["rel"] = json!(rel);
            }
            v["lang"]=json!(self.prefs.lang);
            v["clips"]=json!(self.clips);
            if let Err(e)=self.media.request(v.clone()){
                self.fail_media(&cmd, &v, e);
            }
            return;
        }
        self.dirty = true;
        if let Err(e) = self.action(v) {
            self.problem = e;
        }
    }
    pub fn media_reply(&mut self) -> Option<Value> {
        if let Some(reply) = self.pending_media.pop_front() {
            return Some(json!({"media": reply}));
        }
        let reply=self.media.rx.try_recv().ok()?;
        if reply["cmd"]=="export" {
            self.exporting=false;
            if reply["error"].is_null(){self.scan();}
            self.dirty=true;
        }
        Some(json!({"media":reply}))
    }
    fn action(&mut self, v: Value) -> Result<(), String> {
        let en = self.is_en();
        let cmd = v["cmd"].as_str().unwrap_or("");
        let name = v["name"].as_str().unwrap_or("");
        let dir = v["dir"].as_str();
        if ["show", "star", "copy"].contains(&cmd) && self.find_file(name, dir).is_none()
        {
            return Err(tr(en, "Клип не найден", "Clip not found").into());
        }
        if (self.busy() && cmd=="config") || (cmd=="save" && self.session.as_ref().is_some_and(|s|s.saving)) {
            return Ok(());
        }
        match cmd {
            "init" => { self.initialized = true; self.scan(); self.start()?; }
            "refresh" => self.scan(),
            "applications" => self.applications = crate::audio::applications(),
            "lang" => {
                let Some(next) = v["lang"].as_str().filter(|s| matches!(*s, "ru" | "en")) else {
                    return Ok(());
                };
                if next != self.prefs.lang {
                    let prev = std::mem::replace(&mut self.prefs.lang, next.into());
                    if let Err(e) = self.persist() {
                        self.prefs.lang = prev;
                        return Err(e.to_string());
                    }
                    self.note.clear();
                }
            }
            "wait" => {
                let msg = if self.exporting {
                    tr(en, "Идёт экспорт MP4", "MP4 export is in progress")
                } else if self.session.as_ref().is_some_and(|s| s.rec_stopping) {
                    tr(en, "Запись ещё сохраняется", "Recording is still saving")
                } else {
                    tr(en, "Клип ещё сохраняется", "Clip is still saving")
                };
                self.note = msg.into();
            }
            "dismiss" => self.problem.clear(),
            "start" => {
                self.problem.clear();
                self.start()?;
            }
            "save" => {
                if let Some(s) = self.session.as_mut().filter(|s| s.ready) {
                    self.problem.clear();
                    s.save_target = unsafe { GetForegroundWindow() };
                    s.child
                        .stdin
                        .as_mut()
                        .ok_or_else(|| tr(en, "Захват остановлен", "Capture is stopped").to_owned())?
                        .write_all(b"save\n")
                        .map_err(|e| e.to_string())?;
                    s.saving = true;
                } else {
                    self.note = tr(en, "Буфер ещё не готов", "Buffer is not ready yet").into();
                }
            }
            "rec_toggle" => {
                if let Some(s) = self.session.as_mut() {
                    if s.rec_stopping {
                        self.note = tr(en, "Запись ещё сохраняется", "Recording is still saving").into();
                    } else if s.rec_starting {
                        return Ok(());
                    } else if s.recording {
                        self.problem.clear();
                        s.rec_target = unsafe { GetForegroundWindow() };
                        s.child
                            .stdin
                            .as_mut()
                            .ok_or_else(|| tr(en, "Захват остановлен", "Capture is stopped").to_owned())?
                            .write_all(b"rec_stop\n")
                            .map_err(|e| e.to_string())?;
                        s.rec_stopping = true;
                    } else if s.ready {
                        self.problem.clear();
                        s.rec_target = unsafe { GetForegroundWindow() };
                        s.child
                            .stdin
                            .as_mut()
                            .ok_or_else(|| tr(en, "Захват остановлен", "Capture is stopped").to_owned())?
                            .write_all(b"rec_start\n")
                            .map_err(|e| e.to_string())?;
                        s.rec_starting = true;
                    } else {
                        self.note = tr(en, "Захват ещё не готов", "Capture is not ready yet").into();
                    }
                } else {
                    self.note = tr(en, "Захват остановлен", "Capture is stopped").into();
                }
            }
            "pick_folder" => {
                if let Some(path) = pick_folder(self.hwnd, &self.clips, en) {
                    self.picked_folder = Some(path);
                }
            }
            "save_edit" => {
                let file = self.find_file(name, dir).ok_or_else(|| tr(en, "Клип не найден", "Clip not found"))?;
                let sub = file["dir"].as_str().unwrap_or("").to_owned();
                let fname = file["name"].as_str().unwrap_or(name).to_owned();
                let mut data = v["edit"].clone();
                if !data.is_object() { return Err(tr(en, "Некорректные правки", "Invalid edits").into()); }
                data["size"] = file["size"].clone();
                data["time"] = file["time"].clone();
                let edit: ClipEdit = serde_json::from_value(data).map_err(|_| tr(en, "Некорректные правки", "Invalid edits"))?;
                let ranges_ok = |ranges: &[[f64; 2]]| {
                    ranges.len() <= 32
                        && ranges.iter().all(|[lo,hi]| lo.is_finite() && hi.is_finite() && *lo>=0.0 && lo<hi)
                };
                if !ranges_ok(&[[edit.start,edit.end]]) || !ranges_ok(&edit.cuts)
                    || edit.audio_cuts.len() > crate::audio::MIXES
                    || edit.audio_cuts.iter().any(|(&idx, cuts)| idx >= crate::audio::MIXES || !ranges_ok(cuts))
                    || edit.muted.len() > crate::audio::MIXES
                    || edit.muted.iter().any(|&i| i>=crate::audio::MIXES) {
                    return Err(tr(en, "Некорректные правки", "Invalid edits").into());
                }
                let key = file_key(&sub, &fname);
                let previous = self.prefs.edits.insert(key.clone(), edit);
                if let Err(e)=self.persist() {
                    if let Some(value)=previous { self.prefs.edits.insert(key, value); }
                    else { self.prefs.edits.remove(&key); }
                    return Err(if en {
                        format!("Could not save edits. {e}")
                    } else {
                        format!("Не удалось сохранить правки. {e}")
                    });
                }
                self.scan();
                self.note = tr(en, "Правки сохранены", "Edits saved").into();
            }
            "config" => {
                if self.session.as_ref().is_some_and(|s| s.recording || s.rec_starting || s.rec_stopping) {
                    return Err(tr(en, "Остановите запись перед изменением настроек", "Stop recording before changing settings").into());
                }
                let mut c: Config =
                    serde_json::from_value(v["config"].clone()).map_err(|e| e.to_string())?;
                c.clips_dir = c.clips_dir.trim().to_owned();
                if !c.valid() {
                    return Err(tr(en, "Проверьте параметры записи", "Check recording settings").into());
                }
                let next_clips = resolve_clips_dir(&c.clips_dir, self.default_clips.clone());
                if next_clips != self.clips {
                    fs::create_dir_all(&next_clips).map_err(|e| if en {
                        format!("Could not create clips folder: {e}")
                    } else {
                        format!("Не удалось создать папку клипов: {e}")
                    })?;
                }
                let mut capture_config = c.clone();
                capture_config.save_sound = self.prefs.config.save_sound;
                let restart = capture_config != self.prefs.config;
                if restart {
                    layout(&c, displays(), en)?;
                }
                let prev = std::mem::replace(&mut self.prefs.config, c);
                if let Err(e) = self.persist() {
                    self.prefs.config = prev;
                    return Err(e.to_string());
                }
                if next_clips != self.clips {
                    self.clips = next_clips;
                    self.clips_changed = true;
                    self.scan();
                }
                self.problem.clear();
                if restart || self.session.is_none() {
                    self.stop();
                    self.start()?;
                }
                self.note = tr(en, "Настройки сохранены", "Settings saved").into();
            }
            "copy" => {
                self.problem.clear();
                let path = self.file_path(name, v["dir"].as_str())
                    .ok_or_else(|| tr(en, "Клип не найден", "Clip not found"))?;
                copy_clip(&path)
                    .map_err(|e| if en {
                        format!("Could not copy file. {e}")
                    } else {
                        format!("Не удалось скопировать файл. {e}")
                    })?;
                self.note = tr(en, "Файл скопирован", "File copied").into();
            }
            "folder" | "show" => {
                let mut explorer = Command::new("explorer.exe");
                if cmd == "show" {
                    let path = self.file_path(name, v["dir"].as_str())
                        .ok_or_else(|| tr(en, "Клип не найден", "Clip not found"))?;
                    explorer.arg("/select,").arg(path);
                } else if v["target"].as_str() == Some("exported") {
                    let dir = self.export_dir();
                    let _ = fs::create_dir_all(&dir);
                    explorer.arg(dir);
                } else {
                    explorer.arg(&self.clips);
                }
                explorer.spawn().map_err(|e| e.to_string())?;
            }
            "star" => {
                let file = self.find_file(name, dir).ok_or_else(|| tr(en, "Клип не найден", "Clip not found"))?;
                let key = file_key(
                    file["dir"].as_str().unwrap_or(""),
                    file["name"].as_str().unwrap_or(name),
                );
                if !self.prefs.stars.remove(&key) {
                    self.prefs.stars.insert(key);
                }
                self.persist().map_err(|e| e.to_string())?;
                self.scan();
            }
            _ => (),
        }
        Ok(())
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.stop()
    }
}

fn parse_saved_event(payload: &str) -> (Option<String>, Option<Vec<String>>) {
    let Ok(value) = serde_json::from_str::<Value>(payload) else {
        return (None, None);
    };
    if let Some(name) = value.as_str() {
        return (Some(name.to_owned()), None);
    }
    let name = value["name"].as_str().map(str::to_owned);
    let tracks = value["tracks"].as_array().map(|arr| {
        arr.iter().filter_map(Value::as_str).map(str::to_owned).collect()
    });
    (name, tracks)
}

fn pick_folder(hwnd: HWND, initial: &std::path::Path, en: bool) -> Option<String> {
    use windows::{
        Win32::{System::Com::*, UI::Shell::*},
        core::HSTRING,
    };
    unsafe {
        let dialog: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog.SetOptions(opts | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        let title = HSTRING::from(tr(en, "Папка для клипов и записей", "Folder for clips and recordings"));
        let _ = dialog.SetTitle(&title);
        if initial.is_dir()
            && let Ok(folder) = SHCreateItemFromParsingName::<_, _, IShellItem>(
                &HSTRING::from(initial.as_os_str()),
                None,
            )
        {
            let _ = dialog.SetFolder(&folder);
        }
        if dialog.Show(Some(hwnd)).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let path = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let text = path.to_string().ok();
        CoTaskMemFree(Some(path.0.cast()));
        text
    }
}

fn copy_clip(path: &std::path::Path) -> windows::core::Result<()> {
    use windows::{
        Win32::{
            System::{Com::IDataObject, Ole::*},
            UI::Shell::*,
        },
        core::HSTRING,
    };
    unsafe {
        let item: IShellItem = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
        let data: IDataObject = item.BindToHandler(None, &BHID_DataObject)?;
        OleSetClipboard(&data)?;
        OleFlushClipboard()
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test]
 fn gallery_persists_favorites_and_filters_files(){
 let root=std::env::temp_dir().join(format!("astra-gallery-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let file="Astra_2026-01-01_12-00-00.mp4";
 let legacy="Astra_2026-01-01_12-00-00_mix_1.mp4";
 fs::write(root.join(file),b"test").unwrap();
 fs::write(root.join(legacy),b"mix").unwrap();
 fs::write(root.join("empty.mp4"),b"").unwrap();
 fs::write(root.join("other.txt"),b"test").unwrap();
 let exported_dir=root.join("Exported");
 fs::create_dir(&exported_dir).unwrap();
 fs::write(exported_dir.join("clip_mix_1.mp4"),b"mp4").unwrap();
 let mut app=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(app.files.len(),3);
 assert_eq!(app.file_path("clip_mix_1.mp4",Some("Exported")),Some(exported_dir.join("clip_mix_1.mp4")));
 assert_eq!(app.file_path(file,Some("Exported")),None);
 assert_eq!(app.files.iter().find(|f| f["name"]==file).unwrap()["exported"],false);
 assert_eq!(app.files.iter().find(|f| f["name"]==legacy).unwrap()["exported"],true);
 assert_eq!(app.files.iter().find(|f| f["name"]=="clip_mix_1.mp4").unwrap()["exported"],true);
 app.handle(json!({"cmd":"star","name":file,"dir":""}));
 assert_eq!(app.files.iter().find(|f| f["name"]==file).unwrap()["star"],true);
 let mut loaded=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(loaded.files.iter().find(|f| f["name"]==file).unwrap()["star"],true);
 loaded.handle(json!({"cmd":"star","name":"../missing.mp4"}));
 assert!(!loaded.problem.is_empty());
 loaded.handle(json!({"cmd":"star","name":file,"dir":""}));
 assert_eq!(loaded.files.iter().find(|f| f["name"]==file).unwrap()["star"],false);
 // Missing file on media command must queue an error reply rather than silently returning.
 loaded.handle(json!({"cmd":"export","name":"missing.mkv","dir":"","id":7}));
 let reply=loaded.media_reply().unwrap();
 assert_eq!(reply["media"]["cmd"],"export");
 assert_eq!(reply["media"]["id"],7);
 assert!(reply["media"]["error"].is_string());
 assert!(!loaded.busy());
 fs::remove_file(exported_dir.join("clip_mix_1.mp4")).unwrap();
 fs::remove_dir(exported_dir).unwrap();
 for f in [file,legacy,"empty.mp4","other.txt","settings.json"]{fs::remove_file(root.join(f)).unwrap();}
 fs::remove_dir(root).unwrap();
 }
 #[test]
 fn language_persists_and_rejects_invalid_values(){
 let root=std::env::temp_dir().join(format!("astra-lang-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let mut app=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(app.prefs.lang,"ru");
 app.handle(json!({"cmd":"lang","lang":"en"}));
 assert_eq!(app.prefs.lang,"en");
 let loaded=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(loaded.prefs.lang,"en");
 app.handle(json!({"cmd":"lang","lang":"fr"}));
 assert_eq!(app.prefs.lang,"en");
 let snap:Value=serde_json::from_str(&app.snapshot()).unwrap();
 assert_eq!(snap["lang"],"en");
 fs::remove_file(root.join("settings.json")).unwrap();
 fs::remove_dir(root).unwrap();
 }
 #[test]
 fn old_settings_with_f9_replay_avoid_rec_hotkey_collision(){
 let root=std::env::temp_dir().join(format!("astra-reckey-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let mut cfg=serde_json::to_value(Config::default()).unwrap();
 let obj=cfg.as_object_mut().unwrap();
 obj.remove("rec_key");
 obj.remove("rec_key_combo");
 obj.insert("key".into(),json!(9));
 let old=json!({"config":cfg,"stars":[],"edits":{},"lang":"ru"});
 fs::write(root.join("settings.json"),serde_json::to_vec(&old).unwrap()).unwrap();
 let app=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(app.prefs.config.key,9);
 assert_eq!(app.prefs.config.rec_key,10);
 assert!(app.prefs.config.valid());
 fs::remove_file(root.join("settings.json")).unwrap();
 fs::remove_dir(root).unwrap();
 }
 #[test]
 fn saved_event_and_track_names_override_persist(){
 assert_eq!(parse_saved_event("\"Astra_1.mkv\""),(Some("Astra_1.mkv".into()),None));
 assert_eq!(
  parse_saved_event("{\"name\":\"AstraRec_1.mkv\",\"tracks\":[\"Discord.exe\",\"Spotify.exe\"]}"),
  (Some("AstraRec_1.mkv".into()),Some(vec!["Discord.exe".into(),"Spotify.exe".into()]))
 );
 let root=std::env::temp_dir().join(format!("astra-tracks-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let file="AstraRec_1.mkv";
 fs::write(root.join(file),b"mkv").unwrap();
 let mut app=App::new(HWND::default(),root.clone(),root.clone());
 app.save_track_names(file,vec!["Discord.exe".into(),"Spotify.exe".into()]);
 let loaded=App::new(HWND::default(),root.clone(),root.clone());
 let saved=loaded.prefs.track_names.get(file).unwrap();
 assert_eq!(saved.names,vec!["Discord.exe","Spotify.exe"]);
 assert_eq!(loaded.files[0]["size"].as_u64(),Some(saved.size));
 assert_eq!(loaded.files[0]["time"].as_u64(),Some(saved.time));
 fs::remove_file(root.join(file)).unwrap();
 fs::remove_file(root.join("settings.json")).unwrap();
 fs::remove_dir(root).unwrap();
 }
 #[test]
 fn exported_subfolder_does_not_collide_with_root_metadata(){
 let root=std::env::temp_dir().join(format!("astra-collide-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos()));
 fs::create_dir(&root).unwrap();
 let exported_dir=root.join("Exported");
 fs::create_dir(&exported_dir).unwrap();
 fs::write(root.join("same.mp4"),b"root").unwrap();
 fs::write(exported_dir.join("same.mp4"),b"exp").unwrap();
 let mut app=App::new(HWND::default(),root.clone(),root.clone());
 app.handle(json!({"cmd":"star","name":"same.mp4","dir":"Exported"}));
 let root_item=app.files.iter().find(|f| f["name"]=="same.mp4"&&f["dir"]=="").unwrap();
 let exp_item=app.files.iter().find(|f| f["name"]=="same.mp4"&&f["dir"]=="Exported").unwrap();
 assert_eq!(root_item["star"],false);
 assert_eq!(exp_item["star"],true);
 fs::remove_file(exported_dir.join("same.mp4")).unwrap();
 fs::remove_dir(exported_dir).unwrap();
 fs::remove_file(root.join("same.mp4")).unwrap();
 fs::remove_file(root.join("settings.json")).unwrap();
 fs::remove_dir(root).unwrap();
 }
}

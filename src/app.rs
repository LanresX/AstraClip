use crate::{model::*, spawn_engine};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command},
    sync::mpsc::{self, Receiver},
    thread,
    time::{Instant, UNIX_EPOCH},
};
use windows::Win32::{Foundation::{HWND, LPARAM}, UI::WindowsAndMessaging::GetForegroundWindow};
use crate::hotkey::Hotkey;

fn default_lang() -> String {
    "ru".into()
}
#[derive(Serialize, Deserialize)]
struct Prefs {
    config: Config,
    stars: BTreeSet<String>,
    #[serde(default)]
    edits: BTreeMap<String, ClipEdit>,
    #[serde(default = "default_lang")]
    lang: String,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            config: Config::default(),
            stars: BTreeSet::new(),
            edits: BTreeMap::new(),
            lang: default_lang(),
        }
    }
}
#[derive(Clone, Serialize, Deserialize)]
struct ClipEdit {
    size: u64,
    time: u64,
    muted: Vec<usize>,
    start: f64,
    end: f64,
    cuts: Vec<[f64; 2]>,
}
struct Session {
    child: Child,
    events: Receiver<String>,
    since: Instant,
    ready: bool,
    saving: bool,
    save_target: HWND,
    connected: Vec<String>,
    hotkey: Option<Hotkey>,
    audio_limit: bool,
}
pub struct App {
    hwnd: HWND,
    base: PathBuf,
    pub clips: PathBuf,
    prefs: Prefs,
    session: Option<Session>,
    pub dirty: bool,
    note: String,
    problem: String,
    files: Vec<Value>,
    applications: Vec<String>,
    pub media: crate::media::Media,
    exporting: bool,
    retry: Option<Instant>,
    saved_clip: Option<(bool, HWND)>,
}
impl App {
    pub fn new(hwnd: HWND, base: PathBuf, clips: PathBuf) -> Self {
        let prefs = fs::read(base.join("settings.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<Prefs>(&b).ok())
            .map(|mut p| {
                p.lang = normalize_lang(&p.lang);
                if p.config.selected_only && p.config.audio_apps.len()+usize::from(p.config.mic)>crate::audio::MIXES {
                    p.config.container="mp4".into();
                }
                p
            })
            .filter(|p| p.config.valid())
            .unwrap_or_default();
        let mut a = Self {
            media:crate::media::Media::new(&base,&clips),
            exporting:false,
            retry:None,
            saved_clip: None,
            hwnd,
            base,
            clips,
            prefs,
            session: None,
            dirty: false,
            note: String::new(),
            problem: String::new(),
            files: vec![],
            applications: vec![],
        };
        a.scan();
        a
    }
    fn is_en(&self) -> bool {
        self.prefs.lang == "en"
    }
    fn scan(&mut self) {
        let mut items = vec![];
        if let Ok(entries) = fs::read_dir(&self.clips) {
            for e in entries.flatten() {
                let name = e.file_name().to_string_lossy().into_owned();
                if ![".mp4",".mkv"].iter().any(|ext| name.to_ascii_lowercase().ends_with(ext)) {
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
                let edit = self.prefs.edits.get(&name)
                    .filter(|e| e.size == meta.len() && e.time == time);
                items.push(json!({"name":name,"size":meta.len(),"time":time,"star":self.prefs.stars.contains(&name),"edit":edit}));
            }
        } else {
            self.problem = tr(self.is_en(), "Нет доступа к папке клипов", "No access to the clips folder").into();
        }
        items.sort_by_key(|x| std::cmp::Reverse(x["time"].as_u64()));
        self.files = items;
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
 "applications":self.applications,"maxApps":crate::audio::MAX_APPS,
 "connected":s.map(|s|s.connected.as_slice()).unwrap_or_default(),
 "hotkey":s.map(|s| match &s.hotkey {Some(h) if h.shared()=>"shared",Some(_)=>"registered",None=>"unavailable"}),
 "audioLimit":s.is_some_and(|s|s.audio_limit),
 "error":self.problem,"note":std::mem::take(&mut self.note),"active":s.is_some(),
 "ready":s.is_some_and(|s|s.ready),"saving":s.is_some_and(|s|s.saving)}).to_string()
    }
    fn start(&mut self) -> Result<(), String> {
        if self.session.is_some() {
            return Ok(());
        }
        self.retry=None;
        let c = &self.prefs.config;
        layout(c, displays(), self.is_en())?;
        let mut child = spawn_engine(&self.base, &self.clips, c, false, &self.prefs.lang)?;
        let hotkey = Hotkey::install(self.hwnd, c.key, c.key_combo).ok();
        let stderr = child.stderr.take().unwrap();
        let (tx, events) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(stderr).split(b'\n').map_while(Result::ok) {
                let s = String::from_utf8_lossy(&line);
                if let Some(msg) = s.trim().strip_prefix("ASTRA ") {
                    let _ = tx.send(msg.to_string());
                }
            }
            let _ = tx.send("ended".into());
        });
        self.session = Some(Session {
            child,
            events,
            since: Instant::now(),
            ready: false,
            saving: false,
            save_target: HWND::default(),
            connected: vec![],
            hotkey,
            audio_limit: false,
        });
        Ok(())
    }
    pub fn stop(&mut self) {
        if let Some(mut s) = self.session.take() {
            drop(s.hotkey.take());
            if let Some(mut input) = s.child.stdin.take() {
                let _ = input.write_all(b"stop\n");
            }
            for _ in 0..60 {
                if let Ok(Some(_)) = s.child.try_wait() {
                    return;
                }
                thread::sleep(std::time::Duration::from_millis(25));
            }
            let _ = s.child.kill();
            let _ = s.child.wait();
        }
    }
    pub fn poll(&mut self) {
        if self.session.is_none() {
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
            } else if let Some(path) = msg.strip_prefix("saved ") {
                s.saving = false;
                let save_target = s.save_target;
                self.scan();
                let name = serde_json::from_str::<String>(path).ok();
                if self.files.iter().any(|file| file["name"].as_str() == name.as_deref()) {
                    self.saved_clip = Some((self.prefs.config.save_sound, save_target));
                } else {
                    self.problem = tr(en, "Клип не появился в папке. Проверьте свободное место.", "Clip did not appear in the folder. Check free disk space.").into();
                }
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
    pub fn take_saved_feedback(&mut self) -> Option<(bool, HWND, bool)> {
        let en = self.is_en();
        self.saved_clip.take().map(|(sound, target)| (sound, target, en))
    }
    pub fn on_hotkey(&mut self, time: u32, input: Option<LPARAM>) {
        let Some(session) = self.session.as_mut() else { return };
        let Some(hotkey) = session.hotkey.as_mut() else { return };
        if input.is_some_and(|msg| !hotkey.raw_press(msg)) || !hotkey.accept(time) {
            return;
        }
        let status = if session.saving { "busy" } else if session.ready { "ready" } else { "warming up" };
        let source = if input.is_some() { "raw input" } else { "global shortcut" };
        let stamp = std::time::SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
        let _ = fs::write(self.base.join("hotkey.log"), format!("{stamp} {source} {status}\n"));
        self.handle(json!({"cmd":"save"}));
    }
    pub fn busy(&self) -> bool {
        self.exporting || self.session.as_ref().is_some_and(|s| s.saving)
    }
    pub fn handle(&mut self, mut v: Value) {
        let cmd=v["cmd"].as_str().unwrap_or("");
        if matches!(cmd,"preview"|"poster"|"export"|"release") {
            if cmd!="release" && !self.files.iter().any(|f| f["name"]==v["name"]) {return}
            if cmd=="export" && self.exporting {return}
            if cmd=="export" {self.exporting=true;}
            v["lang"]=json!(self.prefs.lang);
            if let Err(e)=self.media.request(v){self.problem=e;self.exporting=false;self.dirty=true;}
            return;
        }
        self.dirty = true;
        if let Err(e) = self.action(v) {
            self.problem = e;
        }
    }
    pub fn media_reply(&mut self) -> Option<Value> {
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
        if ["show", "star", "copy"].contains(&cmd) && !self.files.iter().any(|f| f["name"] == name)
        {
            return Err(tr(en, "Клип не найден", "Clip not found").into());
        }
        if (self.busy() && cmd=="config") || (cmd=="save" && self.session.as_ref().is_some_and(|s|s.saving)) {
            return Ok(());
        }
        match cmd {
            "init" => { self.scan(); self.start()?; }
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
            "wait" => self.note = tr(en, "Клип ещё сохраняется", "Clip is still saving").into(),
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
                        .unwrap()
                        .write_all(b"save\n")
                        .map_err(|e| e.to_string())?;
                    s.saving = true;
                } else {
                    self.note = tr(en, "Буфер ещё не готов", "Buffer is not ready yet").into();
                }
            }
            "save_edit" => {
                let file = self.files.iter().find(|f| f["name"]==name).ok_or_else(|| tr(en, "Клип не найден", "Clip not found"))?;
                let mut data = v["edit"].clone();
                if !data.is_object() { return Err(tr(en, "Некорректные правки", "Invalid edits").into()); }
                data["size"] = file["size"].clone();
                data["time"] = file["time"].clone();
                let edit: ClipEdit = serde_json::from_value(data).map_err(|_| tr(en, "Некорректные правки", "Invalid edits"))?;
                let ranges_ok = |ranges: &[[f64; 2]]| {
                    ranges.len() <= 31
                        && ranges.iter().all(|[lo,hi]| lo.is_finite() && hi.is_finite() && *lo>=0.0 && lo<hi)
                };
                if !ranges_ok(&[[edit.start,edit.end]]) || !ranges_ok(&edit.cuts)
                    || edit.muted.len() > crate::audio::MIXES
                    || edit.muted.iter().any(|&i| i>=crate::audio::MIXES) {
                    return Err(tr(en, "Некорректные правки", "Invalid edits").into());
                }
                let previous = self.prefs.edits.insert(name.to_owned(), edit);
                if let Err(e)=self.persist() {
                    if let Some(value)=previous { self.prefs.edits.insert(name.to_owned(),value); }
                    else { self.prefs.edits.remove(name); }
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
                let c: Config =
                    serde_json::from_value(v["config"].clone()).map_err(|e| e.to_string())?;
                if !c.valid() {
                    return Err(tr(en, "Проверьте параметры записи", "Check recording settings").into());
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
                self.problem.clear();
                if restart || self.session.is_none() {
                    self.stop();
                    self.start()?;
                }
                self.note = tr(en, "Настройки сохранены", "Settings saved").into();
            }
            "copy" => {
                self.problem.clear();
                copy_clip(&self.clips.join(name))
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
                    explorer.arg("/select,").arg(self.clips.join(name));
                } else {
                    explorer.arg(&self.clips);
                }
                explorer.spawn().map_err(|e| e.to_string())?;
            }
            "star" => {
                if !self.prefs.stars.remove(name) {
                    self.prefs.stars.insert(name.to_string());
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
 let file="Момент.MP4";
 fs::write(root.join(file),b"test").unwrap();
 fs::write(root.join("empty.mp4"),b"").unwrap();
 fs::write(root.join("other.txt"),b"test").unwrap();
 let mut app=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(app.files.len(),1);
 app.handle(json!({"cmd":"star","name":file}));
 assert_eq!(app.files[0]["star"],true);
 let mut loaded=App::new(HWND::default(),root.clone(),root.clone());
 assert_eq!(loaded.files[0]["star"],true);
 loaded.handle(json!({"cmd":"star","name":"../missing.mp4"}));
 assert!(!loaded.problem.is_empty());
 loaded.handle(json!({"cmd":"star","name":file}));
 assert_eq!(loaded.files[0]["star"],false);
 for f in [file,"empty.mp4","other.txt","settings.json"]{fs::remove_file(root.join(f)).unwrap();}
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
}

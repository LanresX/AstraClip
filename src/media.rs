//! Clip playback and export jobs run off the UI and recording threads.
use crate::model::tr;
use serde_json::{json, Value};
use std::{
    collections::HashMap,
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Sender, Receiver},
    thread,
};

fn ffmpeg(en: bool) -> Result<Command, String> {
    let dir = std::env::current_exe().map_err(|e|e.to_string())?;
    let base = dir.parent().ok_or_else(|| tr(en, "Не удалось найти папку AstraClip", "Could not find the AstraClip folder"))?;
    let mut path = base.join("tools/ffmpeg.exe");
    if !path.is_file() && base.parent().and_then(Path::file_name).is_some_and(|n| n=="target") {
        path=base.join("../../tools/ffmpeg.exe");
    }
    if !path.is_file(){return Err(tr(en, "Не найден tools/ffmpeg.exe рядом с AstraClip", "tools/ffmpeg.exe was not found next to AstraClip").into())}
    let mut cmd = Command::new(path);
    cmd.creation_flags(0x08000000 | 0x00004000)
        .args(["-nostdin","-hide_banner","-nostats","-protocol_whitelist","file","-threads","2"])
        .stdin(Stdio::null()).stdout(Stdio::null());
    Ok(cmd)
}

#[derive(Clone)]
struct Info { tracks:Vec<String>, seconds:f64, poster:String }

fn parse_info(text:&str, en:bool) -> Info {
    let mut info=Info{tracks:vec![],seconds:0.,poster:String::new()};
    let mut audio=false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("Stream mapping:") || line.starts_with("Output #") { break }
        if let Some(time)=line.strip_prefix("Duration: ") {
            let numbers=time.split(',').next().unwrap_or("").split(':');
            info.seconds=numbers.filter_map(|v|v.parse::<f64>().ok()).fold(0.,|s,n|s*60.+n);
        }
        if line.starts_with("Stream #0:") {
            audio=line.contains("Audio:");
            if audio {
                let prefix = tr(en, "Дорожка", "Track");
                info.tracks.push(format!("{prefix} {}",info.tracks.len()+1));
            }
        } else if audio && let Some((key,name))=line.split_once(':')
            && key.trim().eq_ignore_ascii_case("title") && !name.trim().is_empty() {
            *info.tracks.last_mut().unwrap()=name.trim().to_owned();
        }
    }
    info
}

fn inspect(input:&Path, cache:&Path, id:u64, en:bool) -> Result<Info,String> {
    let filename=format!("frame{id}.jpg");
    let output=ffmpeg(en)?.arg("-i").arg(input)
        .args(["-map","0:v:0","-an","-frames:v","1","-vf","scale=480:-2","-q:v","4","-update","1","-y"])
        .arg(cache.join(&filename)).output().map_err(|e|e.to_string())?;
    if !output.status.success(){return Err(tr(en, "Не удалось прочитать клип", "Could not read clip").into())}
    let mut info=parse_info(&String::from_utf8_lossy(&output.stderr), en);
    info.poster=filename;
    Ok(info)
}

fn render(input:&Path, output:&Path, selected:&[usize], en:bool) -> Result<(),String> {
    let mut cmd=ffmpeg(en)?;
    cmd.arg("-i").arg(input).args(["-map","0:v:0","-c:v","copy","-map_metadata","-1"]);
    match selected {
        []=>{cmd.arg("-an");},
        [i]=>{cmd.args(["-map",&format!("0:a:{i}"),"-c:a","copy"]);},
        ids=>{
            let labels:String=ids.iter().map(|i|format!("[0:a:{i}]")).collect();
            let mix=format!("{labels}amix=inputs={}:duration=longest:normalize=0,alimiter=limit=0.96:level=0:latency=1[a]",ids.len());
            cmd.args(["-filter_complex",&mix,"-map","[a]","-c:a","aac","-b:a","192k"]);
        }
    }
    let result=cmd.arg("-y").arg(output).output().map_err(|e|e.to_string())?;
    if !result.status.success() {
        let _=fs::remove_file(output);
        return Err(tr(en, "Не удалось собрать MP4. Проверьте исходный файл и свободное место.", "Could not build MP4. Check the source file and free disk space.").into());
    }
    Ok(())
}

// Reserve a fresh export name. Never replace a source file or an earlier mix.

const MIN_SEGMENT: f64 = 0.1;
const MAX_SEGMENTS: usize = 32;
type Segment = [f64; 2];

fn validate_segments(segments: &[Segment], duration: f64, en: bool) -> Result<(), String> {
    let mut previous_end = 0.0;
    if segments.is_empty() || segments.len() > MAX_SEGMENTS {
        return Err(tr(en, "Оставьте от 1 до 32 фрагментов", "Keep between 1 and 32 segments").into());
    }
    for &[start, end] in segments {
        if !start.is_finite() || !end.is_finite() || start < previous_end
            || end > duration + 0.15 || end - start < MIN_SEGMENT - 0.000001
        {
            return Err(tr(en, "Фрагменты должны идти по порядку и длиться не меньше 0,1 с.", "Segments must be in order and at least 0.1 s long.").into());
        }
        previous_end = end;
    }
    Ok(())
}

fn cut(input: &Path, output: &Path, segments: &[Segment], audio: bool, en: bool) -> Result<(), String> {
    let mut filters = Vec::new();
    let mut concat_inputs = String::new();
    // Split once. Each trim consumes its own pad while decoding the source once.
    if segments.len() > 1 {
        let count = segments.len();
        let video_pads: String = (0..count).map(|i| format!("[vi{i}]")).collect();
        filters.push(format!("[0:v:0]split={count}{video_pads}"));
        if audio {
            let audio_pads: String = (0..count).map(|i| format!("[ai{i}]")).collect();
            filters.push(format!("[0:a:0]aresample=async=1:first_pts=0,asplit={count}{audio_pads}"));
        }
    }
    for (i, &[start, end]) in segments.iter().enumerate() {
        let video_input = if segments.len() > 1 { format!("vi{i}") } else { "0:v:0".into() };
        filters.push(format!(
            "[{video_input}]trim=start={start:.6}:end={end:.6},setpts=PTS-STARTPTS[v{i}]"
        ));
        concat_inputs.push_str(&format!("[v{i}]"));
        if audio {
            let audio_input = if segments.len() > 1 { format!("ai{i}") } else { "0:a:0".into() };
            let resample = if segments.len() == 1 { "aresample=async=1:first_pts=0," } else { "" };
            let length = end - start;
            filters.push(format!(
                "[{audio_input}]{resample}atrim=start={start:.6}:end={end:.6},asetpts=PTS-STARTPTS,apad,atrim=duration={length:.6}[a{i}]"
            ));
            concat_inputs.push_str(&format!("[a{i}]"));
        }
    }
    let outputs = if audio { "[v][a]" } else { "[v]" };
    filters.push(format!("{concat_inputs}concat=n={}:v=1:a={}{outputs}", segments.len(), u8::from(audio)));

    let mut cmd = ffmpeg(en)?;
    cmd.arg("-i").arg(input)
        .args(["-filter_complex_threads", "2", "-filter_complex", &filters.join(";"),
            "-map", "[v]", "-c:v", "libx264", "-preset", "veryfast",
            "-crf", "18", "-pix_fmt", "yuv420p", "-fps_mode", "vfr", "-threads", "2"]);
    if audio {
        cmd.args(["-map", "[a]", "-c:a", "aac", "-b:a", "192k"]);
    }
    let result = cmd.args(["-movflags", "+faststart", "-y"]).arg(output).output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        let _ = fs::remove_file(output);
        return Err(tr(en, "Не удалось нарезать клип. Проверьте границы и свободное место.", "Could not cut clip. Check the trim bounds and free disk space.").into());
    }
    Ok(())
}

struct Preview {
    name: String,
    id: u64,
    path: PathBuf,
    duration: f64,
    audio: bool,
}

// Reserve a fresh export name. Never replace a source file or an earlier export.
fn export(preview:&Path, source:&Path, en:bool) -> Result<String,String> {
    let stem=source.file_stem().unwrap().to_string_lossy();
    for i in 1..10000 {
        let name=format!("{stem}_mix_{i}.mp4");
        let dest=source.with_file_name(&name);
        let mut target=match fs::File::create_new(&dest) {
            Ok(file)=>file,
            Err(e) if e.kind()==io::ErrorKind::AlreadyExists=>continue,
            Err(e)=>return Err(e.to_string()),
        };
        let copied=fs::File::open(preview).and_then(|mut src|io::copy(&mut src,&mut target));
        if let Err(e)=copied {
            drop(target);
            let _=fs::remove_file(dest);
            return Err(e.to_string());
        }
        return Ok(name);
    }
    Err(tr(en, "Не удалось подобрать имя файла", "Could not choose an output filename").into())
}

fn resolve_tracks(raw: &[String], overrides: Option<&[Value]>) -> Vec<Value> {
    raw.iter().enumerate()
        .map(|(index, name)| {
            let resolved = overrides
                .and_then(|arr| arr.get(index))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(name.as_str());
            (index, resolved)
        })
        .filter(|(_, name)| !name.starts_with(crate::audio::EMPTY_TRACK_PREFIX))
        .map(|(index, name)| json!({"index":index,"name":name}))
        .collect()
}

struct Worker {
    cache:PathBuf,
    clips:PathBuf,
    info:HashMap<String,Info>,
    preview:Option<Preview>,
    serial:u64,
}

impl Worker {
    fn clear(&mut self) {
        if let Some(p)=self.preview.take(){let _=fs::remove_file(p.path);}
    }
    fn process(&mut self, request:&Value) -> Result<Value,String> {
        let action=request["cmd"].as_str().unwrap_or("");
        let en = request["lang"].as_str() == Some("en");
        if action=="release" {self.clear();return Ok(Value::Null)}
        let name=request["name"].as_str().ok_or_else(|| tr(en, "Не указан клип", "No clip specified"))?;
        let input=self.clips.join(name);
        let id=request["id"].as_u64().unwrap_or_default();
        if action=="export"{
            let preview = self.preview.as_ref().filter(|p| p.id == id && p.name == name)
                .ok_or_else(|| tr(en, "Видео ещё готовится", "Video preview is still preparing"))?;
            if request["segments"].is_null() {
                return Ok(json!({"file":export(&preview.path,&input,en)?}));
            }
            let segments: Vec<Segment> = serde_json::from_value(request["segments"].clone())
                .map_err(|_| tr(en, "Некорректные границы фрагментов", "Invalid segment bounds"))?;
            validate_segments(&segments, preview.duration, en)?;
            self.serial += 1;
            let edited = self.cache.join(format!("edit{}.mp4", self.serial));
            cut(&preview.path, &edited, &segments, preview.audio, en)?;
            let result = export(&edited, &input, en);
            let _ = fs::remove_file(edited);
            return Ok(json!({"file":result?}));
        }
        let meta=fs::metadata(&input).map_err(|e|e.to_string())?;
        let key=format!("{name}/{}/{:?}",meta.len(),meta.modified().ok());
        self.serial+=1;
        if !self.info.contains_key(&key) {
            self.info.insert(key.clone(),inspect(&input,&self.cache,self.serial,en)?);
        }
        let info=self.info[&key].clone();
        if action=="poster" {
            return Ok(json!({"poster":info.poster,"seconds":info.seconds}));
        }
        let muted:Vec<usize>=serde_json::from_value(request["muted"].clone()).map_err(|e|e.to_string())?;
        if info.tracks.len()>crate::audio::MIXES{return Err(tr(en, "Слишком много аудиодорожек", "Too many audio tracks").into())}
        let tracks = resolve_tracks(&info.tracks, request["trackNames"].as_array().map(Vec::as_slice));
        let enabled: Vec<_> = tracks.iter().filter_map(|track| {
            let index = track["index"].as_u64()? as usize;
            (!muted.contains(&index)).then_some(index)
        }).collect();
        self.clear();
        let filename=format!("play{}.mp4",self.serial);
        let output=self.cache.join(&filename);
        render(&input,&output,&enabled,en)?;
        self.preview=Some(Preview {name:name.into(), id, path:output, duration:info.seconds, audio:!enabled.is_empty()});
        Ok(json!({"src":filename,"tracks":tracks,"seconds":info.seconds}))
    }
}

pub struct Media {
    tx:Sender<Value>,
    pub rx:Receiver<Value>,
    pub cache:PathBuf,
}
impl Media {
    pub fn new(base:&Path,clips:&Path)->Self{
        let cache=base.join("preview");
        let (tx,jobs)=mpsc::channel::<Value>();
        let (done,rx)=mpsc::channel();
        let mut worker=Worker{cache:cache.clone(),clips:clips.into(),preview:None,info:HashMap::new(),serial:0};
        thread::spawn(move||{
            for request in jobs {
                let mut result=worker.process(&request).unwrap_or_else(|e|json!({"error":e}));
                if result.is_null(){continue}
                for key in ["cmd","name","id"] {result[key]=request[key].clone();}
                if done.send(result).is_err(){break}
            }
            worker.clear();
        });
        Self{tx,rx,cache}
    }
    pub fn prepare(&self)->io::Result<()>{
        fs::create_dir_all(&self.cache)?;
        for file in fs::read_dir(&self.cache)?.flatten(){
            let name=file.file_name();
            let name=name.to_string_lossy();
            let number=name.strip_prefix("frame").and_then(|n|n.strip_suffix(".jpg"))
                .or_else(||name.strip_prefix("play").and_then(|n|n.strip_suffix(".mp4")))
                .or_else(||name.strip_prefix("edit").and_then(|n|n.strip_suffix(".mp4")));
            if number.is_some_and(|n|n.parse::<u64>().is_ok()){let _=fs::remove_file(file.path());}
        }
        Ok(())
    }
    pub fn request(&self,job:Value)->Result<(),String>{
        let en = job["lang"].as_str() == Some("en");
        self.tx.send(job).map_err(|_| tr(en, "Не удалось запустить обработку клипа", "Could not start clip processing").into())
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    #[test]
    fn rejects_overlapping_empty_and_out_of_bounds_cuts() {
        assert!(validate_segments(&[[0.0, 1.0], [2.0, 4.0]], 4.0, false).is_ok());
        for segments in [
            vec![],
            vec![[0.0, 2.0], [1.0, 3.0]],
            vec![[0.0, 0.05]],
            vec![[1.0, 5.0]],
            vec![[f64::NAN, 2.0]],
        ] {
            assert!(validate_segments(&segments, 4.0, false).is_err());
        }
    }
    #[test]
    fn identifies_ordered_tracks(){
        let info=parse_info("Duration: 00:01:03.50, start: 0\nStream #0:0: Video: h264\nStream #0:1: Audio: aac\n title : Игра.exe\nStream #0:2: Audio: aac\n title : Микрофон\nStream mapping:\nStream #0:1: Audio: fake", false);
        assert_eq!(info.seconds,63.5);
        assert_eq!(info.tracks,["Игра.exe","Микрофон"]);
        let untitled=parse_info("Duration: 00:00:05.00\nStream #0:1: Audio: aac", true);
        assert_eq!(untitled.tracks,["Track 1"]);
    }
    #[test]
    fn track_names_override_reveals_mid_recording_apps(){
        let raw = vec![
            "Discord.exe".to_owned(),
            format!("{}1", crate::audio::EMPTY_TRACK_PREFIX),
            format!("{}2", crate::audio::EMPTY_TRACK_PREFIX),
        ];
        let overrides = vec![
            json!("Discord.exe"),
            json!("Spotify.exe"),
            json!(format!("{}2", crate::audio::EMPTY_TRACK_PREFIX)),
        ];
        let tracks = resolve_tracks(&raw, Some(&overrides));
        assert_eq!(tracks, vec![
            json!({"index": 0, "name": "Discord.exe"}),
            json!({"index": 1, "name": "Spotify.exe"}),
        ]);
    }
}

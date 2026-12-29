//! Clip playback and export jobs run off the UI and recording threads.
use crate::model::tr;
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, Sender},
    thread,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const BELOW_NORMAL_PRIORITY_CLASS: u32 = 0x0000_4000;

fn ffmpeg(en: bool, background: bool) -> Result<Command, String> {
    let dir = std::env::current_exe().map_err(|e| e.to_string())?;
    let base = dir.parent().ok_or_else(|| {
        tr(en, "Не удалось найти папку AstraClip", "Could not find the AstraClip folder")
    })?;
    let mut path = base.join("tools/ffmpeg.exe");
    if !path.is_file() && base.parent().and_then(Path::file_name).is_some_and(|n| n == "target") {
        path = base.join("../../tools/ffmpeg.exe");
    }
    if !path.is_file() {
        return Err(tr(
            en,
            "Не найден tools/ffmpeg.exe рядом с AstraClip",
            "tools/ffmpeg.exe was not found next to AstraClip",
        )
        .into());
    }
    let mut cmd = Command::new(path);
    let flags = if background {
        CREATE_NO_WINDOW | BELOW_NORMAL_PRIORITY_CLASS
    } else {
        CREATE_NO_WINDOW
    };
    cmd.creation_flags(flags)
        .args(["-nostdin", "-hide_banner", "-nostats", "-protocol_whitelist", "file"]);
    if background {
        cmd.args(["-threads", "2"]);
    }
    cmd.stdin(Stdio::null()).stdout(Stdio::null());
    Ok(cmd)
}

#[derive(Clone)]
struct Info {
    tracks: Vec<Option<String>>,
    codecs: Vec<String>,
    seconds: f64,
    poster: String,
}

impl Info {
    fn localized_tracks(&self, en: bool) -> Vec<String> {
        let prefix = tr(en, "Дорожка", "Track");
        self.tracks
            .iter()
            .enumerate()
            .map(|(i, title)| title.clone().unwrap_or_else(|| format!("{prefix} {}", i + 1)))
            .collect()
    }
    fn audio_is_aac(&self) -> Vec<bool> {
        self.codecs.iter().map(|c| c == "aac").collect()
    }
}

fn parse_info(text: &str) -> Info {
    let mut info = Info {
        tracks: vec![],
        codecs: vec![],
        seconds: 0.,
        poster: String::new(),
    };
    let mut audio = false;
    for line in text.lines().map(str::trim) {
        if line.starts_with("Stream mapping:") || line.starts_with("Output #") {
            break;
        }
        if let Some(time) = line.strip_prefix("Duration: ") {
            let numbers = time.split(',').next().unwrap_or("").split(':');
            info.seconds = numbers.filter_map(|v| v.parse::<f64>().ok()).fold(0., |s, n| s * 60. + n);
        }
        if line.starts_with("Stream #0:") {
            audio = line.contains("Audio:");
            if audio {
                let codec = line
                    .split_once("Audio:")
                    .and_then(|(_, rest)| rest.trim().split([' ', ',']).next())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                info.tracks.push(None);
                info.codecs.push(codec);
            }
        } else if line.starts_with("Chapter #") || line.starts_with("Program ") || line.starts_with("Input #") {
            audio = false;
        } else if audio
            && let Some((key, name)) = line.split_once(':')
            && key.trim().eq_ignore_ascii_case("title")
            && !name.trim().is_empty()
        {
            *info.tracks.last_mut().unwrap() = Some(name.trim().to_owned());
        }
    }
    info
}

fn inspect(input: &Path, cache: &Path, id: u64, en: bool) -> Result<Info, String> {
    let filename = format!("frame{id}.jpg");
    let output = ffmpeg(en, true)?
        .arg("-i")
        .arg(input)
        .args(["-map", "0:v:0", "-an", "-frames:v", "1", "-vf", "scale=480:-2", "-q:v", "4", "-update", "1", "-y"])
        .arg(cache.join(&filename))
        .output()
        .map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err(tr(en, "Не удалось прочитать клип", "Could not read clip").into());
    }
    let mut info = parse_info(&String::from_utf8_lossy(&output.stderr));
    info.poster = filename;
    Ok(info)
}

struct SplitResult {
    video: String,
    tracks: Vec<(usize, String, String)>,
    files: Vec<PathBuf>,
}

/// Split video and each non-empty audio track in one pass (stream-copying AAC, transcoding non-AAC).
fn split_preview(
    input: &Path,
    cache: &Path,
    serial: u64,
    tracks: &[(usize, String, bool)],
    en: bool,
) -> Result<SplitResult, String> {
    let mut cmd = ffmpeg(en, false)?;
    cmd.arg("-i").arg(input);
    let mut files = Vec::new();
    let video_name = format!("video{serial}.mp4");
    let video_path = cache.join(&video_name);
    cmd.args(["-map", "0:v:0", "-c:v", "copy", "-an", "-map_metadata", "-1", "-y"])
        .arg(&video_path);
    files.push(video_path);

    let mut track_files = Vec::with_capacity(tracks.len());
    for (index, name, is_aac) in tracks {
        let audio_name = format!("track{serial}_{index}.m4a");
        let audio_path = cache.join(&audio_name);
        cmd.args(["-map", &format!("0:a:{index}")]);
        if *is_aac {
            cmd.args(["-c:a", "copy"]);
        } else {
            cmd.args(["-c:a", "aac", "-b:a", "192k"]);
        }
        cmd.args(["-vn", "-map_metadata", "-1", "-y"]).arg(&audio_path);
        files.push(audio_path);
        track_files.push((*index, name.clone(), audio_name));
    }

    let result = cmd.output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        for f in &files {
            let _ = fs::remove_file(f);
        }
        return Err(tr(
            en,
            "Не удалось подготовить предпросмотр. Проверьте исходный файл и свободное место.",
            "Could not prepare preview. Check the source file and free disk space.",
        )
        .into());
    }
    Ok(SplitResult {
        video: video_name,
        tracks: track_files,
        files,
    })
}

fn mute_volume_filter(cuts: &[Segment]) -> Option<String> {
    if cuts.is_empty() {
        return None;
    }
    let expr = cuts
        .iter()
        .map(|[a, b]| format!("between(t,{a:.6},{b:.6})"))
        .collect::<Vec<_>>()
        .join("+");
    Some(format!("volume=enable='{expr}':volume=0"))
}

fn validate_audio_cuts(
    raw: &Value,
    duration: f64,
    allowed_tracks: &[usize],
    en: bool,
) -> Result<BTreeMap<usize, Vec<Segment>>, String> {
    let mut out = BTreeMap::new();
    let Some(map) = raw.as_object() else {
        return Ok(out);
    };
    for (key, val) in map {
        let index: usize = key
            .parse()
            .map_err(|_| tr(en, "Некорректный номер аудиодорожки", "Invalid audio track index"))?;
        if !allowed_tracks.contains(&index) {
            continue;
        }
        let ranges: Vec<Segment> = serde_json::from_value(val.clone())
            .map_err(|_| tr(en, "Некорректные границы аудиодорожки", "Invalid audio track cut bounds"))?;
        if ranges.len() > MAX_SEGMENTS {
            return Err(tr(en, "Слишком много вырезов на одной дорожке", "Too many cuts on one audio track").into());
        }
        let mut clean = Vec::with_capacity(ranges.len());
        let mut prev_end = 0.0;
        for [start, end] in ranges {
            if !start.is_finite()
                || !end.is_finite()
                || start < 0.0
                || start < prev_end - 0.000001
                || end > duration + 0.15
                || end - start < 0.01
            {
                return Err(tr(
                    en,
                    "Некорректные границы аудиодорожки",
                    "Invalid audio track cut bounds",
                )
                .into());
            }
            prev_end = end;
            clean.push([start, end]);
        }
        if !clean.is_empty() {
            out.insert(index, clean);
        }
    }
    Ok(out)
}

fn render(
    input: &Path,
    output: &Path,
    selected: &[usize],
    audio_aac: &[bool],
    audio_cuts: &BTreeMap<usize, Vec<Segment>>,
    en: bool,
) -> Result<(), String> {
    let mut cmd = ffmpeg(en, false)?;
    cmd.arg("-i").arg(input).args(["-map", "0:v:0", "-c:v", "copy", "-map_metadata", "-1"]);
    let has_cuts = selected
        .iter()
        .any(|i| audio_cuts.get(i).is_some_and(|c| !c.is_empty()));
    match selected {
        [] => {
            cmd.arg("-an");
        }
        [i] if !has_cuts => {
            cmd.args(["-map", &format!("0:a:{i}")]);
            if audio_aac.get(*i).copied().unwrap_or(false) {
                cmd.args(["-c:a", "copy"]);
            } else {
                cmd.args(["-c:a", "aac", "-b:a", "192k"]);
            }
        }
        [i] => {
            let vol = mute_volume_filter(&audio_cuts[i]).unwrap();
            let filter = format!("[0:a:{i}]{vol}[a]");
            cmd.args(["-filter_complex", &filter, "-map", "[a]", "-c:a", "aac", "-b:a", "192k"]);
        }
        ids => {
            let mut chains = Vec::new();
            let mut labels = String::new();
            for &i in ids {
                if let Some(vol) = audio_cuts.get(&i).and_then(|c| mute_volume_filter(c)) {
                    chains.push(format!("[0:a:{i}]{vol}[at{i}]"));
                    labels.push_str(&format!("[at{i}]"));
                } else {
                    labels.push_str(&format!("[0:a:{i}]"));
                }
            }
            chains.push(format!(
                "{labels}amix=inputs={}:duration=longest:normalize=0,alimiter=limit=0.96:level=0:latency=1[a]",
                ids.len()
            ));
            cmd.args([
                "-filter_complex",
                &chains.join(";"),
                "-map",
                "[a]",
                "-c:a",
                "aac",
                "-b:a",
                "192k",
            ]);
        }
    }
    let result = cmd.arg("-y").arg(output).output().map_err(|e| e.to_string())?;
    if !result.status.success() {
        let _ = fs::remove_file(output);
        return Err(tr(
            en,
            "Не удалось собрать MP4. Проверьте исходный файл и свободное место.",
            "Could not build MP4. Check the source file and free disk space.",
        )
        .into());
    }
    Ok(())
}

const MIN_SEGMENT: f64 = 0.1;
const MAX_SEGMENTS: usize = 32;
type Segment = [f64; 2];

fn validate_segments(segments: &[Segment], duration: f64, en: bool) -> Result<(), String> {
    let mut previous_end = 0.0;
    if segments.is_empty() || segments.len() > MAX_SEGMENTS {
        return Err(tr(en, "Оставьте от 1 до 32 фрагментов", "Keep between 1 and 32 segments").into());
    }
    for &[start, end] in segments {
        if !start.is_finite()
            || !end.is_finite()
            || start < previous_end
            || end > duration + 0.15
            || end - start < MIN_SEGMENT - 0.000001
        {
            return Err(tr(
                en,
                "Фрагменты должны идти по порядку и длиться не меньше 0,1 с.",
                "Segments must be in order and at least 0.1 s long.",
            )
            .into());
        }
        previous_end = end;
    }
    Ok(())
}

fn build_cut_filter(
    segments: &[Segment],
    selected: &[usize],
    audio_cuts: &BTreeMap<usize, Vec<Segment>>,
) -> String {
    let mut filters = Vec::new();
    let mut concat_inputs = String::new();
    let audio = !selected.is_empty();
    let count = segments.len();

    // Split once so each trim consumes its own pad while decoding the source once.
    if count > 1 {
        let video_pads: String = (0..count).map(|i| format!("[vi{i}]")).collect();
        filters.push(format!("[0:v:0]split={count}{video_pads}"));
    }
    let audio_source = match selected {
        [] => None,
        [i] => {
            let vol = audio_cuts
                .get(i)
                .and_then(|c| mute_volume_filter(c))
                .map(|v| format!("{v},"))
                .unwrap_or_default();
            if count > 1 {
                let audio_pads: String = (0..count).map(|k| format!("[ai{k}]")).collect();
                filters.push(format!(
                    "[0:a:{i}]{vol}aresample=async=1:first_pts=0,asplit={count}{audio_pads}"
                ));
                None
            } else if !vol.is_empty() {
                filters.push(format!("[0:a:{i}]{vol}aresample=async=1:first_pts=0[amix]"));
                Some("amix".to_owned())
            } else {
                Some(format!("0:a:{i}"))
            }
        }
        ids => {
            let mut labels = String::new();
            for &i in ids {
                if let Some(vol) = audio_cuts.get(&i).and_then(|c| mute_volume_filter(c)) {
                    filters.push(format!("[0:a:{i}]{vol}[at{i}]"));
                    labels.push_str(&format!("[at{i}]"));
                } else {
                    labels.push_str(&format!("[0:a:{i}]"));
                }
            }
            let mix = format!(
                "{labels}amix=inputs={}:duration=longest:normalize=0,alimiter=limit=0.96:level=0:latency=1,aresample=async=1:first_pts=0",
                ids.len()
            );
            if count > 1 {
                let audio_pads: String = (0..count).map(|k| format!("[ai{k}]")).collect();
                filters.push(format!("{mix},asplit={count}{audio_pads}"));
                None
            } else {
                filters.push(format!("{mix}[amix]"));
                Some("amix".to_owned())
            }
        }
    };

    for (k, &[start, end]) in segments.iter().enumerate() {
        let video_input = if count > 1 { format!("vi{k}") } else { "0:v:0".into() };
        filters.push(format!(
            "[{video_input}]trim=start={start:.6}:end={end:.6},setpts=PTS-STARTPTS[v{k}]"
        ));
        concat_inputs.push_str(&format!("[v{k}]"));
        if audio {
            let (audio_input, resample) = match &audio_source {
                Some(src) if src == "amix" => ("amix".to_owned(), ""),
                Some(src) => (src.clone(), "aresample=async=1:first_pts=0,"),
                None => (format!("ai{k}"), ""),
            };
            let length = end - start;
            filters.push(format!(
                "[{audio_input}]{resample}atrim=start={start:.6}:end={end:.6},asetpts=PTS-STARTPTS,apad,atrim=duration={length:.6}[a{k}]"
            ));
            concat_inputs.push_str(&format!("[a{k}]"));
        }
    }
    let outputs = if audio { "[v][a]" } else { "[v]" };
    filters.push(format!("{concat_inputs}concat=n={count}:v=1:a={}{outputs}", u8::from(audio)));
    filters.join(";")
}

fn cut(
    input: &Path,
    output: &Path,
    segments: &[Segment],
    selected: &[usize],
    audio_cuts: &BTreeMap<usize, Vec<Segment>>,
    en: bool,
) -> Result<(), String> {
    let filter = build_cut_filter(segments, selected, audio_cuts);
    let mut cmd = ffmpeg(en, false)?;
    cmd.arg("-i").arg(input).args([
        "-filter_complex",
        &filter,
        "-map",
        "[v]",
        "-c:v",
        "libx264",
        "-preset",
        "veryfast",
        "-crf",
        "18",
        "-pix_fmt",
        "yuv420p",
        "-fps_mode",
        "vfr",
    ]);
    if !selected.is_empty() {
        cmd.args(["-map", "[a]", "-c:a", "aac", "-b:a", "192k"]);
    }
    let result = cmd
        .args(["-map_metadata", "-1", "-movflags", "+faststart", "-y"])
        .arg(output)
        .output()
        .map_err(|e| e.to_string())?;
    if !result.status.success() {
        let _ = fs::remove_file(output);
        return Err(tr(
            en,
            "Не удалось нарезать клип. Проверьте границы и свободное место.",
            "Could not cut clip. Check the trim bounds and free disk space.",
        )
        .into());
    }
    Ok(())
}

// Reserve a fresh export name directly in the export folder so export skips an extra full copy.
fn reserve_export(source: &Path, export_dir: &Path, en: bool) -> Result<(PathBuf, String), String> {
    fs::create_dir_all(export_dir).map_err(|e| e.to_string())?;
    let stem = source.file_stem().unwrap().to_string_lossy();
    for i in 1..10000 {
        let name = format!("{stem}_mix_{i}.mp4");
        let dest = export_dir.join(&name);
        match fs::File::create_new(&dest) {
            Ok(_) => return Ok((dest, name)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e.to_string()),
        }
    }
    Err(tr(en, "Не удалось подобрать имя файла", "Could not choose an output filename").into())
}

struct Preview {
    name: String,
    id: u64,
    files: Vec<PathBuf>,
    tracks: Vec<usize>,
    audio_aac: Vec<bool>,
    duration: f64,
}

fn resolve_tracks(raw: &[String], overrides: Option<&[Value]>) -> Vec<(usize, String)> {
    raw.iter()
        .enumerate()
        .map(|(index, name)| {
            let resolved = overrides
                .and_then(|arr| arr.get(index))
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .unwrap_or(name.as_str());
            (index, resolved.to_owned())
        })
        .filter(|(_, name)| !name.starts_with(crate::audio::EMPTY_TRACK_PREFIX))
        .collect()
}

struct Worker {
    cache: PathBuf,
    clips: PathBuf,
    info: HashMap<String, Info>,
    preview: Option<Preview>,
    serial: u64,
}

impl Worker {
    fn clear(&mut self) {
        if let Some(p) = self.preview.take() {
            for f in p.files {
                let _ = fs::remove_file(f);
            }
        }
    }
    fn process(&mut self, request: &Value) -> Result<Value, String> {
        let action = request["cmd"].as_str().unwrap_or("");
        let en = request["lang"].as_str() == Some("en");
        if action == "release" {
            self.clear();
            return Ok(Value::Null);
        }
        let name = request["name"]
            .as_str()
            .ok_or_else(|| tr(en, "Не указан клип", "No clip specified"))?;
        let clips_dir = request["clips"]
            .as_str()
            .map(PathBuf::from)
            .unwrap_or_else(|| self.clips.clone());
        let rel = request["rel"].as_str().unwrap_or(name);
        let input = clips_dir.join(rel);
        let id = request["id"].as_u64().unwrap_or_default();
        if action == "export" {
            let preview = self
                .preview
                .as_ref()
                .filter(|p| p.id == id && p.name == name)
                .ok_or_else(|| tr(en, "Видео ещё готовится", "Video preview is still preparing"))?;
            let muted: Vec<usize> = request["muted"]
                .as_array()
                .map(|arr| arr.iter().filter_map(|v| v.as_u64().map(|n| n as usize)).collect())
                .unwrap_or_default();
            let enabled: Vec<usize> = preview
                .tracks
                .iter()
                .copied()
                .filter(|index| !muted.contains(index))
                .collect();
            let duration = if preview.duration > 0.0 {
                preview.duration
            } else {
                request["duration"]
                    .as_f64()
                    .filter(|d| d.is_finite() && *d > 0.0 && *d <= 86_400.0)
                    .unwrap_or(0.0)
            };
            let audio_cuts = validate_audio_cuts(&request["audioCuts"], duration, &enabled, en)?;
            let segments = if request["segments"].is_null() {
                None
            } else {
                let segments: Vec<Segment> = serde_json::from_value(request["segments"].clone())
                    .map_err(|_| tr(en, "Некорректные границы фрагментов", "Invalid segment bounds"))?;
                validate_segments(&segments, duration, en)?;
                Some(segments)
            };
            let export_dir = request["exportDir"]
                .as_str()
                .map(PathBuf::from)
                .unwrap_or_else(|| clips_dir.join("Exported"));
            let (dest, export_name) = reserve_export(&input, &export_dir, en)?;
            let outcome = match segments {
                None => render(&input, &dest, &enabled, &preview.audio_aac, &audio_cuts, en),
                Some(segments) => cut(&input, &dest, &segments, &enabled, &audio_cuts, en),
            };
            if let Err(e) = outcome {
                let _ = fs::remove_file(&dest);
                return Err(e);
            }
            return Ok(json!({ "file": export_name, "dir": "Exported" }));
        }
        let meta = fs::metadata(&input).map_err(|e| e.to_string())?;
        let key = format!("{}/{}/{}/{:?}", clips_dir.display(), rel, meta.len(), meta.modified().ok());
        self.serial += 1;
        if !self.info.contains_key(&key) {
            self.info.insert(key.clone(), inspect(&input, &self.cache, self.serial, en)?);
        }
        let info = self.info[&key].clone();
        if action == "poster" {
            return Ok(json!({ "poster": info.poster, "seconds": info.seconds }));
        }
        if info.tracks.len() > crate::audio::MIXES {
            return Err(tr(en, "Слишком много аудиодорожек", "Too many audio tracks").into());
        }
        let localized = info.localized_tracks(en);
        let audio_aac = info.audio_is_aac();
        let resolved = resolve_tracks(&localized, request["trackNames"].as_array().map(Vec::as_slice));
        let track_indices: Vec<usize> = resolved.iter().map(|(i, _)| *i).collect();
        self.clear();

        // Single-track or silent MP4 plays directly from the clips folder with zero copying.
        let is_mp4 = name.to_ascii_lowercase().ends_with(".mp4");
        if is_mp4 && resolved.len() <= 1 {
            let tracks: Vec<_> = resolved
                .iter()
                .map(|(index, label)| json!({ "index": index, "name": label }))
                .collect();
            self.preview = Some(Preview {
                name: name.into(),
                id,
                files: vec![],
                tracks: track_indices,
                audio_aac,
                duration: info.seconds,
            });
            return Ok(json!({
                "direct": true,
                "tracks": tracks,
                "seconds": info.seconds,
            }));
        }

        let split_inputs: Vec<_> = resolved
            .into_iter()
            .map(|(index, label)| (index, label, audio_aac.get(index).copied().unwrap_or(false)))
            .collect();
        let split = split_preview(&input, &self.cache, self.serial, &split_inputs, en)?;
        let tracks: Vec<_> = split
            .tracks
            .into_iter()
            .map(|(index, label, src)| json!({ "index": index, "name": label, "src": src }))
            .collect();
        self.preview = Some(Preview {
            name: name.into(),
            id,
            files: split.files,
            tracks: track_indices,
            audio_aac,
            duration: info.seconds,
        });
        Ok(json!({
            "direct": false,
            "src": split.video,
            "tracks": tracks,
            "seconds": info.seconds,
        }))
    }
}

pub struct Media {
    tx: Option<Sender<Value>>,
    pub rx: Receiver<Value>,
    pub cache: PathBuf,
    handle: Option<thread::JoinHandle<()>>,
}
impl Media {
    pub fn new(base: &Path, clips: &Path, wake_hwnd: usize) -> Self {
        let cache = base.join("preview");
        let (tx, jobs) = mpsc::channel::<Value>();
        let (done, rx) = mpsc::channel();
        let mut worker = Worker {
            cache: cache.clone(),
            clips: clips.into(),
            preview: None,
            info: HashMap::new(),
            serial: 0,
        };
        let handle = thread::spawn(move || {
            for request in jobs {
                let mut result = worker.process(&request).unwrap_or_else(|e| json!({ "error": e }));
                if result.is_null() {
                    continue;
                }
                for key in ["cmd", "name", "id"] {
                    result[key] = request[key].clone();
                }
                if done.send(result).is_err() {
                    break;
                }
                crate::window::wake_raw(wake_hwnd);
            }
            worker.clear();
        });
        Self {
            tx: Some(tx),
            rx,
            cache,
            handle: Some(handle),
        }
    }
    pub fn shutdown(&mut self) {
        self.tx.take();
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
    pub fn prepare(&self) -> io::Result<()> {
        fs::create_dir_all(&self.cache)?;
        for file in fs::read_dir(&self.cache)?.flatten() {
            let name = file.file_name();
            let name = name.to_string_lossy();
            let temp = name
                .strip_prefix("frame")
                .and_then(|n| n.strip_suffix(".jpg"))
                .or_else(|| name.strip_prefix("play").and_then(|n| n.strip_suffix(".mp4")))
                .or_else(|| name.strip_prefix("edit").and_then(|n| n.strip_suffix(".mp4")))
                .or_else(|| name.strip_prefix("video").and_then(|n| n.strip_suffix(".mp4")))
                .is_some_and(|n| n.parse::<u64>().is_ok())
                || name
                    .strip_prefix("track")
                    .and_then(|n| n.strip_suffix(".m4a"))
                    .and_then(|n| n.split_once('_'))
                    .is_some_and(|(a, b)| a.parse::<u64>().is_ok() && b.parse::<u64>().is_ok());
            if temp {
                let _ = fs::remove_file(file.path());
            }
        }
        Ok(())
    }
    pub fn request(&self, job: Value) -> Result<(), String> {
        let en = job["lang"].as_str() == Some("en");
        let err = || {
            tr(en, "Не удалось запустить обработку клипа", "Could not start clip processing")
                .to_owned()
        };
        self.tx
            .as_ref()
            .ok_or_else(err)?
            .send(job)
            .map_err(|_| err())
    }
}
impl Drop for Media {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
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
    fn identifies_ordered_tracks() {
        let info = parse_info(
            "Duration: 00:01:03.50, start: 0\nStream #0:0: Video: h264\nStream #0:1: Audio: aac (LC)\n title : Игра.exe\nStream #0:2: Audio: opus\n title : Микрофон\nChapter #0:0: start 0\n title : Intro\nStream mapping:\nStream #0:1: Audio: fake",
        );
        assert_eq!(info.seconds, 63.5);
        assert_eq!(info.localized_tracks(false), ["Игра.exe", "Микрофон"]);
        assert_eq!(info.audio_is_aac(), [true, false]);
        let untitled = parse_info("Duration: 00:00:05.00\nStream #0:1: Audio: aac");
        assert_eq!(untitled.localized_tracks(true), ["Track 1"]);
        assert_eq!(untitled.localized_tracks(false), ["Дорожка 1"]);
    }
    #[test]
    fn track_names_override_reveals_mid_recording_apps() {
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
        assert_eq!(
            tracks,
            vec![(0, "Discord.exe".to_owned()), (1, "Spotify.exe".to_owned())]
        );
    }
    #[test]
    fn builds_single_pass_cut_filters_for_zero_one_and_many_tracks() {
        let empty = BTreeMap::new();
        let silent = build_cut_filter(&[[1.0, 3.0]], &[], &empty);
        assert!(silent.contains("[0:v:0]trim=start=1.000000:end=3.000000"));
        assert!(silent.contains("concat=n=1:v=1:a=0[v]"));
        let single = build_cut_filter(&[[0.0, 1.0], [2.0, 4.0]], &[2], &empty);
        assert!(single.contains("[0:a:2]aresample=async=1:first_pts=0,asplit=2[ai0][ai1]"));
        assert!(single.contains("concat=n=2:v=1:a=1[v][a]"));
        let mixed = build_cut_filter(&[[1.0, 3.0]], &[0, 3], &empty);
        assert!(mixed.contains("[0:a:0][0:a:3]amix=inputs=2:duration=longest:normalize=0,alimiter=limit=0.96:level=0:latency=1,aresample=async=1:first_pts=0[amix]"));
        assert!(mixed.contains("[amix]atrim=start=1.000000:end=3.000000"));
        let mut audio_cuts = BTreeMap::new();
        audio_cuts.insert(3, vec![[1.2, 2.5]]);
        let with_track_cut = build_cut_filter(&[[1.0, 3.0]], &[0, 3], &audio_cuts);
        assert!(with_track_cut.contains("[0:a:3]volume=enable='between(t,1.200000,2.500000)':volume=0[at3]"));
        assert!(with_track_cut.contains("[0:a:0][at3]amix=inputs=2"));
    }
}

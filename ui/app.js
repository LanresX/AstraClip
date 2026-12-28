'use strict'
const $=id=>document.getElementById(id)
const icons={
speaker:'<path d="M3 9h4l5-5v16l-5-5H3zM16 8a6 6 0 0 1 0 8M19 5a10 10 0 0 1 0 14"/>',
copy:'<rect x="8" y="8" width="13" height="13" rx="2"/><path d="M15 5V4q0-2-2-2H4q-2 0-2 2v9q0 2 2 2h1"/>',
grid:'<rect x="3" y="3" width="7" height="7" rx="2"/><rect x="14" y="3" width="7" height="7" rx="2"/><rect x="3" y="14" width="7" height="7" rx="2"/><rect x="14" y="14" width="7" height="7" rx="2"/>',
sliders:'<path d="M3 7h4m4 0h10M3 17h10m4 0h4"/><circle cx="9" cy="7" r="2.5"/><circle cx="15" cy="17" r="2.5"/>',
folder:'<path d="M3 18V6q0-2 2-2h5l3 3h6q2 0 2 2v1H6L3 19q0 1 2 1h13q2 0 2-2l2-8h-2"/>',
power:'<path d="M12 2v9m5-6a9 9 0 1 1-10 0"/>',
clock:'<circle cx="12" cy="12" r="9"/><path d="M12 6v6l4 2"/>',
screen:'<rect x="2" y="3" width="20" height="14" rx="2"/><path d="M12 17v4m-4 0h8"/>',
film:'<rect x="2" y="4" width="20" height="16" rx="3"/><path d="m10 9 5 3-5 3Z"/>',
search:'<circle cx="10" cy="10" r="7"/><path d="m15 15 6 6"/>',
heart:'<path d="M12 21 3.6 12.5C-1.4 6 7 0 12 6.2 17 0 25.4 6 20.4 12.5Z"/>',
sort:'<path d="M3 6h11M3 12h8m-8 6h5m10-13v14m-3.5-3.5L18 19l3.5-3.5"/>',
refresh:'<path d="M20.5 11a8.5 8.5 0 1 0-2 7M21 4v7h-7"/>',
x:'<path d="m6 6 12 12M6 18 18 6"/>',
play:'<path d="M7 4v16l13-8Z" fill="currentColor"/>',
save:'<path d="M12 3v12m-5-5 5 5 5-5M4 15v4q0 2 2 2h12q2 0 2-2v-4"/>',
stop:'<rect x="5" y="5" width="14" height="14" rx="3" fill="currentColor"/>'
}
const icon=k=>'<i aria-hidden="true"><svg class="icon-'+k+'" viewBox="0 0 24 24" stroke="currentColor" fill="none" stroke-width="1.55" stroke-linecap="round" stroke-linejoin="round">'+icons[k]+'</svg></i>'
document.querySelectorAll('[data-i]').forEach(e=>e.outerHTML=icon(e.dataset.i))

const I18N={
ru:{
  locale:'ru-RU',
  sectionsAria:'Разделы',
  clips:'Клипы',
  settings:'Настройки',
  clipsFolder:'Папка клипов',
  langAria:'Язык интерфейса',
  captureAria:'Запись',
  saveClipAria:'Сохранить клип',
  recordStartAria:'Начать запись видео',
  recordStopAria:'Остановить и сохранить запись',
  retryAria:'Повторить запуск записи',
  close:'Закрыть',
  searchPlaceholder:'Поиск по имени или дате',
  searchAria:'Поиск клипов',
  favoritesAria:'Избранные клипы',
  favorites:'Избранные',
  sortTitle:'Изменить порядок',
  sortNewest:'Сначала новые',
  sortOldest:'Сначала старые',
  sortAria:'{order}. Изменить порядок',
  refreshList:'Обновить список',
  refreshApps:'Обновить список приложений',
  resetDefaults:'По умолчанию',
  settingsGroupsAria:'Группы настроек',
  video:'Видео',
  replay:'Откат',
  audio:'Звук',
  cancel:'Отмена',
  saveBtn:'Сохранить',
  display:'Экран',
  captureMethod:'Метод захвата',
  auto:'Автоматически',
  resolution:'Разрешение',
  nativeRes:'Исходное',
  fps:'Частота кадров',
  h264Encoding:'Кодирование H.264',
  encoderAuto:'Автовыбор видеокарты',
  encoderCpu:'x264 (процессор)',
  bitrate:'Битрейт',
  showCursor:'Показывать курсор',
  clipFormat:'Формат клипа',
  formatMkv:'MKV с отдельными дорожками',
  formatMp4:'MP4 с общим звуком',
  bufferLength:'Длина буфера, с',
  quickDurAria:'Готовые варианты длительности',
  saveKey:'Клавиша сохранения',
  addCombo:'Добавить Ctrl + Shift',
  recKey:'Клавиша записи видео (MKV)',
  recAddCombo:'Ctrl + Shift для записи',
  hotkeyConflict:'Клавиши сохранения и записи должны различаться.',
  appAudio:'Звук приложений',
  audioAuto:'Отдельные дорожки (авто)',
  audioSystem:'Весь системный звук',
  audioSelected:'Только выбранные',
  audioOff:'Выключен',
  appsTitle:'Приложения',
  appPlaceholder:'Найти приложение или ввести .exe',
  appNameAria:'Имя приложения',
  addBtn:'Добавить',
  mic:'Микрофон',
  saveSound:'Сигнал сохранения',
  favorite:'Избранное',
  showSource:'Показать исходник в папке',
  showFile:'Показать {name} в папке',
  copySource:'Копировать исходник',
  editorAria:'Монтаж клипа',
  editing:'Монтаж',
  previewCuts:'Учитывать вырезы',
  timelineTitle:'Перетащите края для обрезки или нажмите правой кнопкой мыши, чтобы вырезать фрагмент',
  scrubAria:'Позиция в клипе',
  startHandle:'Начало клипа',
  endHandle:'Конец клипа',
  cutStartHandle:'Начало выреза',
  cutEndHandle:'Конец выреза',
  cutSegment:'Вырезать фрагмент',
  confirmCut:'Подтвердить вырез',
  undo:'Отменить',
  reset:'Сбросить',
  tracks:'Дорожки',
  saveEdits:'Сохранить правки',
  exportMp4:'Экспорт в MP4',
  exporting:'Экспорт…',
  mp4Saved:'MP4 сохранён',
  timelineMenuAria:'Действия на шкале',
  cutHere:'Вырезать здесь…',
  trimBefore:'Обрезать до этой точки',
  trimAfter:'Обрезать после этой точки',
  today:'Сегодня',
  yesterday:'Вчера',
  secUnit:'{n} сек',
  minUnit:'{n} мин',
  mbpsUnit:'{n} Мбит/с',
  audioLimit:'Все дорожки заняты. Некоторые приложения не записываются.',
  audioMissing:'Нет звука от {apps}',
  statusRecording:'Запись идёт',
  statusStarting:'Запуск записи…',
  statusStopped:'Запись остановлена',
  saveLabel:'Сохранить',
  savingLabel:'Сохранение…',
  recordLabel:'Записать',
  recStartingLabel:'Запуск…',
  recStoppingLabel:'Сохранение…',
  recStopResetHint:'Остановите запись перед изменением настроек.',
  recBadge:'Запись',
  retryLabel:'Повторить',
  hotkeySharedTitle:'Другая программа тоже получает {key}',
  hotkeyUnavailableTitle:'Выберите другую клавишу в настройках',
  hotkeyUnavailable:'{key} недоступна. Выберите другую клавишу.',
  hotkeyShared:'{key} занята другой программой. Можно добавить Ctrl + Shift.',
  resetHint:'Изменения записи сбросят буфер.',
  emptySearch:'Клипы не найдены',
  emptyFav:'Нет избранных клипов',
  emptyNone:'Пока нет клипов',
  emptyHintBefore:'Нажмите ',
  emptyHintAfter:', чтобы сохранить клип.',
  openClip:'Открыть клип {title}',
  openVideoError:'Не удалось открыть видео',
  preparingAudio:'Подготовка звука…',
  noAudio:'В клипе нет звука',
  tracksOff:'Дорожки выключены',
  primaryMonitor:'Основной монитор',
  allMonitors:'Все мониторы',
  displayN:'Экран {i} · {w}×{h}',
  removeApp:'Убрать {name}',
  appsFull:'Все дорожки заняты. Снимите отметку с одного приложения.',
  appsEmpty:'Запустите приложение и обновите список или введите имя .exe.',
  cpuWarning:'x264 использует процессор и может снизить FPS в игре.',
  pickLimit:'Можно выбрать до {n} приложений для этого формата.',
  pickRequired:'Выберите приложение или выключите звук.',
  durationAfter:'{time} после монтажа',
  minSegmentHint:'Оставьте хотя бы 0,1 с видео',
  cutHint:'Перетащите оранжевые границы и подтвердите вырез.',
  cutLimitHint:'Оставьте хотя бы 0,1 с видео. Можно сделать до 31 выреза.',
  savingEdits:'Сохранение…',
  connecting:'Подключение…',
},
en:{
  locale:'en-US',
  sectionsAria:'Sections',
  clips:'Clips',
  settings:'Settings',
  clipsFolder:'Clips folder',
  langAria:'Interface language',
  captureAria:'Recording',
  saveClipAria:'Save clip',
  recordStartAria:'Start video recording',
  recordStopAria:'Stop and save recording',
  retryAria:'Retry starting recording',
  close:'Close',
  searchPlaceholder:'Search by name or date',
  searchAria:'Search clips',
  favoritesAria:'Favorite clips',
  favorites:'Favorites',
  sortTitle:'Change order',
  sortNewest:'Newest first',
  sortOldest:'Oldest first',
  sortAria:'{order}. Change order',
  refreshList:'Refresh list',
  refreshApps:'Refresh app list',
  resetDefaults:'Defaults',
  settingsGroupsAria:'Settings sections',
  video:'Video',
  replay:'Replay',
  audio:'Audio',
  cancel:'Cancel',
  saveBtn:'Save',
  display:'Display',
  captureMethod:'Capture method',
  auto:'Automatic',
  resolution:'Resolution',
  nativeRes:'Original',
  fps:'Frame rate',
  h264Encoding:'H.264 encoder',
  encoderAuto:'Auto (GPU)',
  encoderCpu:'x264 (CPU)',
  bitrate:'Bitrate',
  showCursor:'Show cursor',
  clipFormat:'Clip format',
  formatMkv:'MKV with separate tracks',
  formatMp4:'MP4 with mixed sound',
  bufferLength:'Buffer length, s',
  quickDurAria:'Duration presets',
  saveKey:'Save hotkey',
  addCombo:'Add Ctrl + Shift',
  recKey:'Record hotkey (MKV)',
  recAddCombo:'Ctrl + Shift for recording',
  hotkeyConflict:'Save and record hotkeys must be different.',
  appAudio:'App audio',
  audioAuto:'Separate tracks (auto)',
  audioSystem:'All system audio',
  audioSelected:'Selected only',
  audioOff:'Off',
  appsTitle:'Apps',
  appPlaceholder:'Search app or type .exe',
  appNameAria:'App name',
  addBtn:'Add',
  mic:'Microphone',
  saveSound:'Save sound',
  favorite:'Favorite',
  showSource:'Show source in folder',
  showFile:'Show {name} in folder',
  copySource:'Copy source',
  editorAria:'Clip editor',
  editing:'Edit',
  previewCuts:'Preview cuts',
  timelineTitle:'Drag edges to trim, or right-click to cut a section',
  scrubAria:'Clip position',
  startHandle:'Clip start',
  endHandle:'Clip end',
  cutStartHandle:'Cut start',
  cutEndHandle:'Cut end',
  cutSegment:'Cut segment',
  confirmCut:'Confirm cut',
  undo:'Undo',
  reset:'Reset',
  tracks:'Tracks',
  saveEdits:'Save edits',
  exportMp4:'Export to MP4',
  exporting:'Exporting…',
  mp4Saved:'MP4 saved',
  timelineMenuAria:'Timeline actions',
  cutHere:'Cut here…',
  trimBefore:'Trim to this point',
  trimAfter:'Trim after this point',
  today:'Today',
  yesterday:'Yesterday',
  secUnit:'{n} s',
  minUnit:'{n} min',
  mbpsUnit:'{n} Mbps',
  audioLimit:'All tracks are full. Some apps are not being recorded.',
  audioMissing:'No audio from {apps}',
  statusRecording:'Recording',
  statusStarting:'Starting…',
  statusStopped:'Recording stopped',
  saveLabel:'Save',
  savingLabel:'Saving…',
  recordLabel:'Record',
  recStartingLabel:'Starting…',
  recStoppingLabel:'Saving…',
  recStopResetHint:'Stop recording before changing settings.',
  recBadge:'REC',
  retryLabel:'Retry',
  hotkeySharedTitle:'Another app also receives {key}',
  hotkeyUnavailableTitle:'Choose another key in Settings',
  hotkeyUnavailable:'{key} is unavailable. Choose another key.',
  hotkeyShared:'{key} is used by another app. You can add Ctrl + Shift.',
  resetHint:'Changing recording settings clears the buffer.',
  emptySearch:'No clips found',
  emptyFav:'No favorite clips',
  emptyNone:'No clips yet',
  emptyHintBefore:'Press ',
  emptyHintAfter:' to save a clip.',
  openClip:'Open clip {title}',
  openVideoError:'Could not open video',
  preparingAudio:'Preparing audio…',
  noAudio:'This clip has no audio',
  tracksOff:'All tracks muted',
  primaryMonitor:'Primary monitor',
  allMonitors:'All monitors',
  displayN:'Display {i} · {w}×{h}',
  removeApp:'Remove {name}',
  appsFull:'All tracks are full. Uncheck one app first.',
  appsEmpty:'Launch an app and refresh the list, or type an .exe name.',
  cpuWarning:'x264 uses the CPU and may lower game FPS.',
  pickLimit:'You can pick up to {n} apps for this format.',
  pickRequired:'Pick an app or turn audio off.',
  durationAfter:'{time} after edits',
  minSegmentHint:'Keep at least 0.1 s of video',
  cutHint:'Drag the orange handles and confirm the cut.',
  cutLimitHint:'Keep at least 0.1 s of video. Up to 31 cuts allowed.',
  savingEdits:'Saving…',
  connecting:'Connecting…',
}
}

let lang='ru',dateTime,dayFormat
const t=(key,vars={})=>(I18N[lang][key]??I18N.ru[key]??key).replace(/\{(\w+)\}/g,(_,k)=>vars[k]??'')
function rebuildFormatters(){
 const loc=I18N[lang].locale
 dateTime=new Intl.DateTimeFormat(loc,{hour:'2-digit',minute:'2-digit',second:'2-digit'})
 dayFormat=new Intl.DateTimeFormat(loc,{day:'numeric',month:'long',year:'numeric'})
}
rebuildFormatters()

function applyLang(next){
 if(!I18N[next])next='ru'
 lang=next
 document.documentElement.lang=lang
 rebuildFormatters()
 $('langRu').classList.toggle('on',lang==='ru')
 $('langRu').setAttribute('aria-pressed',String(lang==='ru'))
 $('langEn').classList.toggle('on',lang==='en')
 $('langEn').setAttribute('aria-pressed',String(lang==='en'))
 document.querySelectorAll('[data-t]').forEach(el=>el.textContent=t(el.dataset.t))
 document.querySelectorAll('[data-tp]').forEach(el=>el.placeholder=t(el.dataset.tp))
 document.querySelectorAll('[data-tt]').forEach(el=>el.title=t(el.dataset.tt))
 document.querySelectorAll('[data-ta]').forEach(el=>el.setAttribute('aria-label',t(el.dataset.ta)))
 document.querySelectorAll('.quick button').forEach(b=>b.textContent=duration(+b.value))
 refreshSettingsLabels()
 if(playing){
   $('clipname').textContent=title(playing)
   $('show').title=t('showFile',{name:playing.name})
   $('export').textContent=t(exporting?'exporting':'exportMp4')
   if(!edit.loading&&!exporting)$('mixHint').textContent=trackStatus()
   paintEdit()
 }
}
function refreshSettingsLabels(){
 const sel=$('display')
 if(sel.options.length>=2){
   sel.options[0].textContent=t('primaryMonitor')
   sel.options[1].textContent=t('allMonitors')
   if(state)state.monitors.forEach((d,i)=>{
     if(sel.options[i+2])sel.options[i+2].textContent=t('displayN',{i:i+1,w:d.w,h:d.h})
   })
 }
 estimate()
 if(!$('prefs').hidden&&!$('audioPicker').hidden)renderApps()
}

const send=(cmd,data={})=>window.chrome.webview.postMessage({cmd,...data})
const time=n=>Math.floor(Math.round(n)/60)+':'+String(Math.round(n)%60).padStart(2,'0')
const keyLabel=c=>(c.key_combo?'Ctrl+Shift+':'')+'F'+c.key
const recKeyLabel=c=>(c.rec_key_combo?'Ctrl+Shift+':'')+'F'+c.rec_key
const duration=s=>s%60?t('secUnit',{n:s}):t('minUnit',{n:s/60})
const date=f=>new Date(f.time).toLocaleString(I18N[lang].locale,{day:'numeric',month:'short',hour:'2-digit',minute:'2-digit',second:'2-digit'})
const isRec=f=>f.name.startsWith('AstraRec_')
const isAutoName=f=>f.name.startsWith('Astra_')||isRec(f)
const title=f=>isAutoName(f)?date(f):f.name.replace(/\.[^.]+$/,'')
function dayLabel(timestamp){
 const day=new Date(timestamp)
 const now=new Date()
 if(day.toDateString()===now.toDateString())return t('today')
 now.setDate(now.getDate()-1)
 return day.toDateString()===now.toDateString()?t('yesterday'):dayFormat.format(day)
}
const mkv=f=>/\.mkv$/i.test(f.name)
const url=f=>'https://clips.astra.invalid/'+encodeURIComponent(f.name)
let state,filter=false,reverse=false,playing,toastTimer,lastGrid,recTimer=null,recStartedAt=0
const defaults={container:"mkv",seconds:30,fps:60,height:1080,mbps:16,key:8,key_combo:false,rec_key:9,rec_key_combo:false,display:'primary',method:0,encoder:'auto',mic:false,cursor:true,save_sound:true}
let pickedApps=[]

function syncRecButton(){
 if(!state)return
 const s=state,c=s.config,shortcut=recKeyLabel(c),btn=$('record')
 btn.hidden=!s.active
 btn.classList.toggle('combo',!!c.rec_key_combo)
 btn.classList.toggle('recording',!!s.recording&&!s.recStopping)
 btn.classList.toggle('plain',!s.recording||!!s.recStopping)
 btn.title=s.recHotkey==='shared'?t('hotkeySharedTitle',{key:shortcut}):s.recHotkey==='unavailable'?t('hotkeyUnavailableTitle'):shortcut
 btn.setAttribute('aria-label',t(s.recording?'recordStopAria':'recordStartAria'))
 btn.disabled=!!s.recStarting||!!s.recStopping||!s.ready
 if(s.recStopping){
   btn.textContent=t('recStoppingLabel')
 }else if(s.recStarting){
   btn.textContent=t('recStartingLabel')
 }else if(s.recording){
   const elapsed=Math.max(0,Math.floor((Date.now()-recStartedAt)/1000))
   btn.innerHTML='<span class="recLabel"><b class="recDot"></b>'+time(elapsed)+'</span><kbd>'+shortcut+'</kbd>'
 }else{
   btn.innerHTML='<span class="recLabel">'+t('recordLabel')+'</span><kbd>'+shortcut+'</kbd>'
 }
}
function updateRecTimer(s){
 if(s.recording&&!s.recStopping){
   const baseMs=(s.recSeconds||0)*1000
   if(!recTimer){
     recStartedAt=Date.now()-baseMs
     recTimer=setInterval(syncRecButton,1000)
   }
 }else if(recTimer){
   clearInterval(recTimer)
   recTimer=null
 }
}
function update(s){
 const langChanged=(s.lang||'ru')!==lang
 state=s
 if(langChanged)applyLang(s.lang||'ru')
 if(playing&&s.error)$('info').textContent=s.error
 const c=s.config
 const missing=c.audio_apps.filter(name=>!s.connected.includes(name))
 const audioStatus=$('audioCaptureStatus')
 audioStatus.textContent=s.audioLimit?t('audioLimit')
   :c.selected_only&&s.ready&&missing.length?t('audioMissing',{apps:missing.join(', ')}):''
 audioStatus.hidden=!audioStatus.textContent
 if(!$('prefs').hidden&&!$('audioPicker').hidden)renderApps()
 $('warning').hidden=!s.error
 $('warning').firstElementChild.textContent=s.error
 if(playing&&s.note){
 $('editStatus').textContent=s.note
 }else if(s.note){
 $('toast').hidden=false;$('toast').textContent=s.note
 clearTimeout(toastTimer);toastTimer=setTimeout(()=>$('toast').hidden=true,2200)
 }
 $('light').className=s.ready?'live':''
 $('headline').textContent=t(s.ready?'statusRecording':s.active?'statusStarting':'statusStopped')
 const recBusy=!!s.recording||!!s.recStarting||!!s.recStopping
 $('apply').disabled=s.saving||recBusy
 const shortcut=keyLabel(c),recShortcut=recKeyLabel(c)
 $('save').classList.toggle('combo',c.key_combo)
 $('save').innerHTML=s.active?(s.saving?t('savingLabel'):t('saveLabel')+' <kbd>'+shortcut+'</kbd>'):t('retryLabel')
 $('save').setAttribute('aria-label',t(s.active?'saveClipAria':'retryAria'))
 $('save').title=s.hotkey==='shared'?t('hotkeySharedTitle',{key:shortcut}):s.hotkey==='unavailable'?t('hotkeyUnavailableTitle'):shortcut
 $('shortcutStatus').textContent=s.hotkey==='unavailable'?t('hotkeyUnavailable',{key:shortcut}):s.hotkey==='shared'?t('hotkeyShared',{key:shortcut}):''
 $('recShortcutStatus').textContent=s.recHotkey==='unavailable'?t('hotkeyUnavailable',{key:recShortcut}):s.recHotkey==='shared'?t('hotkeyShared',{key:recShortcut}):''
 $('save').disabled=s.saving||(s.active&&!s.ready)
 updateRecTimer(s)
 syncRecButton()
 $('folder').title=s.folder
 $('hint').textContent=recBusy?t('recStopResetHint'):s.active?t('resetHint'):''
 if(playing)paintLike()
 render(langChanged)
}
let posterTarget=null,serial=0,playerId=0,tracks=[],muted=[],exporting=false,position=0,resume=false
let queue=[],generation=0,loading=false
const observer=new IntersectionObserver(entries=>{
 for(const e of entries)if(e.isIntersecting){
 observer.unobserve(e.target);queue.push(e.target)
 }
 next()
},{rootMargin:'160px'})
// Decode one frame per visible clip, then release the media element.
function next(){
 if(loading||document.hidden||playing||!queue.length)return
 const thumb=queue.shift()
 if(!thumb.isConnected)return next()
 loading=true
 if(thumb.dataset.mkv){
   posterTarget=thumb
   send('poster',{name:thumb.title,id:++serial})
   return
 }
 const v=document.createElement('video'),id=generation
 v.muted=true;v.preload='auto'
 const timer=setTimeout(finish,9000)
 function finish(){
 clearTimeout(timer);v.onloadedmetadata=v.onseeked=v.onerror=null;v.removeAttribute('src');v.load()
 loading=false;next()
 }
 v.onerror=finish
 v.onloadedmetadata=()=>{
 if(id!==generation||!Number.isFinite(v.duration))return finish()
 thumb.querySelector('.stamp').textContent=time(v.duration)
 v.currentTime=Math.min(3,v.duration*.42)
 }
 v.onseeked=()=>{
 const canvas=thumb.querySelector('canvas')
 if(v.videoHeight&&id===generation){
 canvas.width=560;canvas.height=Math.round(560*v.videoHeight/v.videoWidth)
 canvas.getContext('2d').drawImage(v,0,0,canvas.width,canvas.height)
 }
 finish()
 }
 v.src=thumb.dataset.url
}
function render(force=false){
 if(!state)return
 const q=$('query').value.trim().toLowerCase()
 const key=JSON.stringify([lang,state.files,keyLabel(state.config),state.ready,q,filter,reverse])
 if(!force&&key===lastGrid)return
 generation++;lastGrid=key;observer.disconnect();queue=[]
 const files=state.files.filter(f=>(!filter||f.star)&&(f.name+' '+date(f)+' '+dayLabel(f.time)).toLowerCase().includes(q))
 if(reverse)files.reverse()
 $('favorite').classList.toggle('active',filter)
 $('favorite').setAttribute('aria-pressed',String(filter))
 $('sort').classList.toggle('reverse',reverse)
 const order=$('sort').querySelector('span')
 order.textContent=t(reverse?'sortOldest':'sortNewest')
 $('sort').setAttribute('aria-label',t('sortAria',{order:order.textContent}))
 $('grid').replaceChildren()
 $('empty').hidden=!!files.length
 $('empty').querySelector('h2').textContent=t(q?'emptySearch':filter?'emptyFav':'emptyNone')
 const emptyGuide=$('empty').querySelector('p')
 emptyGuide.replaceChildren()
 if(!q&&!filter&&state.ready){
   const keycap=document.createElement('kbd')
   keycap.textContent=keyLabel(state.config)
   emptyGuide.replaceChildren(t('emptyHintBefore'),keycap,t('emptyHintAfter'))
 }
 let groupKey='',row=null
 for(const f of files){
 const day=dayFormat.format(new Date(f.time))
 if(day!==groupKey){
   const group=document.createElement('section')
   const heading=document.createElement('h2')
   row=document.createElement('div')
   group.className='clip-day'
   heading.textContent=dayLabel(f.time)
   row.className='clip-row'
   group.append(heading,row)
   $('grid').append(group)
   groupKey=day
 }
 const el=document.createElement('article')
 el.className='card'
 el.innerHTML='<button class="thumb"><canvas></canvas><span class="play">'+icon('play')+'</span><span class="stamp">MP4</span></button><button class="star'+(f.star?' active':'')+'" title="'+t('favorite')+'">'+icon('heart')+'</button><div class="meta"><strong></strong></div>'
 const thumb=el.firstChild
 thumb.dataset.url=url(f);thumb.title=f.name
 thumb.setAttribute('aria-label',t('openClip',{title:title(f)}))
 if(mkv(f)){thumb.dataset.mkv='1';thumb.querySelector('.stamp').textContent='MKV'}
 thumb.onclick=()=>openPlayer(f)
 const star=el.querySelector('.star')
 star.setAttribute('aria-label',t('favorite'))
 star.setAttribute('aria-pressed',String(f.star))
 star.onclick=()=>send('star',{name:f.name})
 el.querySelector('strong').textContent=isAutoName(f)?dateTime.format(f.time):title(f)
 if(isRec(f)){
   const badge=document.createElement('span')
   badge.className='recBadge'
   badge.textContent=t('recBadge')
   el.querySelector('.meta').append(badge)
 }
 row.append(el)
 observer.observe(thumb)
 }
}
function paintLike(){
 $('like').innerHTML=icon('heart')
 const starred=!!state.files.find(f=>f.name===playing.name)?.star
 $('like').classList.toggle('active',starred)
 $('like').setAttribute('aria-pressed',String(starred))
}
function openPlayer(f){
 playing=f;paintLike()
 tracks=[];muted=f.edit?.muted.slice()||[];position=0;resume=false
 resetEditor()
 $('tracks').replaceChildren()
 $('clipname').textContent=title(f)
 $('info').textContent=''
 $('mixer').hidden=$('export').hidden=false
 $('copy').hidden=mkv(f)
 $('show').title=t('showFile',{name:f.name})
 $('export').textContent=t('exportMp4')
 $('player').showModal()
 prepareMix()
}
function playFile(src){
 const v=$('movie')
 v.onloadedmetadata=()=>{
   if(!edit.duration&&Number.isFinite(v.duration))setDuration(v.duration,playing.edit)
   if(position>0)v.currentTime=Math.min(position,v.duration)
   if(resume)v.play().catch(()=>{})
 }
 v.onerror=()=>{if(playing)$('info').textContent=t('openVideoError')}
 v.src=src
}
function resetMovie(){
 const v=$('movie')
 v.onloadedmetadata=v.onerror=null
 v.pause();v.removeAttribute('src');v.load()
}
function prepareMix(){
 const v=$('movie')
 if(v.readyState){position=v.currentTime;resume=!v.paused}
 resetMovie()
 $('mixHint').textContent=t('preparingAudio')
 $('export').disabled=true
 edit.loading=true;paintEdit()
 for(const input of $('tracks').querySelectorAll('input'))input.disabled=true
 playerId=++serial
 send('preview',{name:playing.name,id:playerId,muted})
}
function paintTracks(){
 $('tracks').replaceChildren()
 tracks.forEach(({name,index})=>{
   const row=document.createElement('label'), input=document.createElement('input')
   input.type='checkbox';input.checked=!muted.includes(index);input.disabled=exporting
   input.onchange=()=>{
     muted=input.checked?muted.filter(n=>n!==index):[...muted,index]
     $('editStatus').textContent=''
     prepareMix()
   }
   const label=document.createElement('span')
   label.textContent=name
   row.append(label,input)
   $('tracks').append(row)
 })
}
function trackStatus(){
 return !tracks.length?t('noAudio'):tracks.length===muted.length?t('tracksOff'):''
}
function receive(r){
 if(r.cmd==='poster'){
   const thumb=posterTarget
   if(thumb&&thumb.isConnected&&r.poster&&r.name===thumb.title){
     const img=new Image()
     img.alt='';img.src='https://preview.astra.invalid/'+r.poster+'?v='+Date.now()
     thumb.querySelector('canvas').replaceWith(img)
     if(r.seconds)thumb.querySelector('.stamp').textContent=time(r.seconds)
   }
   loading=false;posterTarget=null;next();return
 }
 if(!playing||r.id!==playerId||r.name!==playing.name)return
 if(r.cmd==='export'){
   exporting=false
   $('export').disabled=$('close').disabled=false
   $('export').textContent=t('exportMp4')
   $('mixHint').textContent=r.error||trackStatus()
   if(r.file)$('editStatus').textContent=t('mp4Saved')
   paintTracks();paintEdit()
   if(r.file)send('show',{name:r.file})
   return
 }
 if(r.error){$('mixHint').textContent=r.error;edit.loading=false;paintEdit();return}
 tracks=r.tracks
 muted=muted.filter(index=>tracks.some(t=>t.index===index))
 edit.loading=false;paintEdit()
 $('mixHint').textContent=trackStatus()
 paintTracks()
 $('export').disabled=false
 playFile('https://preview.astra.invalid/'+r.src+'?v='+Date.now())
}
$('export').onclick=()=>{
 exporting=true
 $('export').disabled=$('close').disabled=true
 $('export').textContent=t('exporting')
 paintTracks();paintEdit()
 const segments=hasCuts()?keptRanges():null
 send('export',{name:playing.name,id:playerId,segments})
}
function closePlayer(){
 if(!$('player').open)return
 const release=!!playing
 playing=null;resetMovie();resetEditor()
 if(release)send('release')
 $('player').close()
 next()
}
$('player').oncancel=e=>{
 e.preventDefault()
 if(!$('editMenu').hidden)hideMenu()
 else if(edit.selection)cancelCut()
 else if(!exporting)closePlayer()
}
$('close').onclick=closePlayer
$('player').onclick=e=>{if(!exporting&&e.target===$('player'))closePlayer()}
$('like').onclick=()=>send('star',{name:playing.name})
$('copy').onclick=()=>send('copy',{name:playing.name})
$('show').onclick=()=>send('show',{name:playing.name})
$('query').oninput=()=>render()
$('favorite').onclick=()=>{filter=!filter;render()}
$('sort').onclick=()=>{reverse=!reverse;render()}
$('refresh').onclick=()=>{lastGrid=null;send('refresh')}
$('folder').onclick=()=>send('folder')
$('dismiss').onclick=()=>send('dismiss')
$('save').onclick=()=>send(state.active?'save':'start')
$('record').onclick=()=>send('rec_toggle')
$('langRu').onclick=()=>send('lang',{lang:'ru'})
$('langEn').onclick=()=>send('lang',{lang:'en'})
document.onvisibilitychange=()=>{if(!document.hidden)next();else $('movie').pause()}
function page(settings){
 $('library').hidden=settings;$('prefs').hidden=!settings
 $('home').classList.toggle('on',!settings)
 $('settings').classList.toggle('on',settings)
 $('home').setAttribute('aria-current',settings?'false':'page')
 $('settings').setAttribute('aria-current',settings?'page':'false')
 window.scrollTo(0,0)
 if(settings&&state)populate(state.config)
}
for(let k=1;k<=11;k++){$('key').add(new Option('F'+k,k));$('rec_key').add(new Option('F'+k,k))}
for(const o of $('height').options)if(o.value!=='0'){o.value=o.text;o.text+='p'}
for(const n of [15,30,60,120,300]){
 const b=document.createElement('button');b.type='button';b.textContent=duration(n);b.value=n
 b.onclick=()=>{$('seconds').value=n;estimate()}
 document.querySelector('.quick').append(b)
}
function populate(c){
 $('display').replaceChildren(new Option(t('primaryMonitor'),'primary'),new Option(t('allMonitors'),'all'))
 state.monitors.forEach((d,i)=>$('display').add(new Option(t('displayN',{i:i+1,w:d.w,h:d.h}),d.name)))
 for(const key of Object.keys(defaults)){
 const v=c[key]
 if(typeof v==='boolean')$(key).checked=v
 else $(key).value=v
 }
 pickedApps=[...(c.audio_apps||[])]
 $('appQuery').value=''
 $('audioMode').value=c.selected_only?'selected':c.audio===false?'off':c.auto_tracks!==false && c.container==='mkv'?'auto':'system'
 showPicker()
 estimate()
}
function showPicker(){
 $('audioPicker').hidden=$('audioMode').value!=='selected'
 if(!$('audioPicker').hidden){
   renderApps()
   send('applications')
 }
}
const sameApp=(a,b)=>a.toLowerCase()===b.toLowerCase()
function toggleApp(name){
 const index=pickedApps.findIndex(n=>sameApp(n,name))
 if(index>=0)pickedApps.splice(index,1)
 else if(pickedApps.length<limit())pickedApps.push(name)
 renderApps()
}
function limit(){
 return $('container').value==='mkv'?6-Number($('mic').checked):state.maxApps
}
function renderApps(){
 estimate()
 const q=$('appQuery').value.trim()
 const full=pickedApps.length>=limit()
 $('picked').replaceChildren()
 $('audioCount').textContent=pickedApps.length+' / '+limit()
 for(const name of pickedApps){
   const chip=document.createElement('button')
   chip.type='button';chip.className='active';chip.title=t('removeApp',{name})
   chip.innerHTML=icon('x');chip.prepend(document.createTextNode(name))
   chip.onclick=()=>toggleApp(name)
   $('picked').append(chip)
 }
 $('appList').replaceChildren()
 const names=state.applications.filter(n=>n.toLowerCase().includes(q.toLowerCase()))
 for(const name of names){
   const row=document.createElement('label'),box=document.createElement('input'),text=document.createElement('span')
   text.textContent=name;row.title=name;box.type='checkbox'
   box.checked=pickedApps.some(n=>sameApp(n,name))
   box.disabled=full&&!box.checked
   box.onchange=()=>{
     const scroll=$('appList').scrollTop
     toggleApp(name)
     $('appList').scrollTop=scroll
     $('appList').querySelectorAll('input')[names.indexOf(name)]?.focus({preventScroll:true})
   }
   row.append(text,box);$('appList').append(row)
 }
 $('addExe').hidden=full||!/^([^\\/:*?"<>|\x00-\x1f])+\.exe$/i.test(q)
   ||[...pickedApps,...names].some(n=>sameApp(n,q))
 $('audioHelp').textContent=full?t('appsFull'):names.length?'':t('appsEmpty')
}
$('audioMode').onchange=()=>{
 if($('audioMode').value==='auto')$('container').value='mkv'
 estimate()
 showPicker()
 if(!$('audioPicker').hidden)$('audioPicker').scrollIntoView({block:'nearest',behavior:'smooth'})
}
$('scanApps').onclick=()=>send('applications')
$('appQuery').oninput=renderApps
$('addExe').onclick=()=>{
 const name=$('appQuery').value.trim()
 $('appQuery').value=''
 toggleApp(name)
}
$('appQuery').onkeydown=e=>{
 if(e.key!=='Enter')return
 e.preventDefault()
 if(!$('addExe').hidden)$('addExe').click()
 else if($('appList').childElementCount===1)$('appList').querySelector('input').click()
}
function estimate(){
 const seconds=+$('seconds').value,rate=+$('mbps').value
 document.querySelectorAll('.quick button').forEach(b=>b.classList.toggle('active',+b.value===seconds))
 $('rate').textContent=t('mbpsUnit',{n:rate})
 const quality=$('quality')
 quality.textContent=$('encoder').value==='cpu'?t('cpuWarning'):''
 quality.hidden=!quality.textContent
}
$('options').oninput=estimate
$('mic').onchange=()=>{if(!$('audioPicker').hidden)renderApps()}
$('container').onchange=()=>{
 if($('container').value==='mp4'&&$('audioMode').value==='auto')$('audioMode').value='system'
 estimate()
 if(!$('audioPicker').hidden)renderApps()
}
$('options').onsubmit=e=>{
 e.preventDefault()
 const config={audio:$('audioMode').value!=='off',selected_only:$('audioMode').value==='selected',auto_tracks:$('audioMode').value==='auto',audio_apps:pickedApps}
 if(config.selected_only&&pickedApps.length>limit()){
   $('audioHelp').textContent=t('pickLimit',{n:limit()})
   $('audioHelp').scrollIntoView({block:'nearest'})
   return
 }
 if(config.selected_only&&!pickedApps.length){
   $('audioHelp').textContent=t('pickRequired')
   $('appQuery').focus()
   return
 }
 for(const [key,v] of Object.entries(defaults)){
 const el=$(key)
 config[key]=typeof v==='boolean'?el.checked:typeof v==='number'?+el.value:el.value
 }
 if(config.key===config.rec_key&&config.key_combo===config.rec_key_combo){
   $('recShortcutStatus').textContent=t('hotkeyConflict')
   $('recShortcutStatus').scrollIntoView({block:'nearest'})
   $('rec_key').focus()
   return
 }
 send('config',{config});page(false)
}
$('settings').onclick=()=>page(true)
document.querySelectorAll('[data-section]').forEach(button=>{
 button.onclick=()=>$(button.dataset.section).scrollIntoView({block:'start'})
})
$('reset').onclick=()=>populate(defaults)
$('home').onclick=$('back').onclick=()=>page(false)

const movie=$('movie')
const minSegment=.1
const edit={duration:0,start:0,end:0,cuts:[],undo:[],selection:null,loading:false}
const formatPosition=seconds=>{
 const cs=Math.floor(Math.max(0,seconds)*100+1e-6)
 return Math.floor(cs/6000)+':'+String(Math.floor(cs/100)%60).padStart(2,'0')+'.'+String(cs%100).padStart(2,'0')
}
function resetEditor(){
 Object.assign(edit,{duration:0,start:0,end:0,cuts:[],selection:null,undo:[],loading:false})
 $('editPreview').checked=true
 $('editStatus').textContent=''
 $('editHint').textContent=''
 hideMenu()
 paintEdit()
}
function setDuration(seconds,saved){
 edit.duration=seconds
 edit.start=Math.max(0,Math.min(saved?.start??0,seconds-minSegment))
 edit.end=Math.min(seconds,Math.max(edit.start+minSegment,saved?.end??seconds))
 edit.cuts=saved?.cuts||[]
 if(!keptRanges().length)restore([0,seconds,[]])
 paintEdit()
}
function snapshotEdit(){ return [edit.start,edit.end,edit.cuts] }
function restore([start,end,cuts]){ Object.assign(edit,{start,end,cuts,selection:null}) }
function keptRanges(){
 let cursor=edit.start
 const ranges=[]
 for(const [a,b] of edit.cuts){
  if(b<=cursor||a>=edit.end)continue
  if(a>cursor)ranges.push([cursor,a])
  cursor=Math.max(cursor,b)
 }
 if(cursor<edit.end)ranges.push([cursor,edit.end])
 return ranges.filter(([a,b])=>b-a>=minSegment-1e-6)
}
function hasCuts(){
 return edit.start>0||edit.end<edit.duration||edit.cuts.length>0
}
function commit(before){
 if(JSON.stringify(before)!==JSON.stringify(snapshotEdit())){
  edit.undo.push(before)
  $('editStatus').textContent=''
 }
 paintEdit()
}
const handles={
 startHandle:['start',false],endHandle:['end',false],
 cutStartHandle:[0,true],cutEndHandle:[1,true]
}
function paintEdit(){
 const duration=edit.duration||1
 const inactive=!edit.duration||edit.duration<minSegment||edit.loading||exporting
 const selecting=!!edit.selection
 $('scrub').max=duration
 $('scrub').disabled=inactive
 $('beginCut').hidden=selecting
 $('beginCut').disabled=inactive
 $('applyCut').hidden=$('cancelCut').hidden=!selecting
 $('applyCut').disabled=inactive
 $('undoEdit').disabled=inactive||!edit.undo.length
 $('resetEdit').disabled=inactive||!hasCuts()
 $('editPreview').disabled=inactive
 $('saveEdits').disabled=inactive||selecting||!keptRanges().length
 $('export').disabled=inactive||selecting
 $('editEnd').textContent=formatPosition(edit.duration)
 const durationAfter=keptRanges().reduce((sum,[a,b])=>sum+b-a,0)
 $('editDuration').textContent=hasCuts()?t('durationAfter',{time:formatPosition(durationAfter)}):''
 for(const [id,[key,isCut]] of Object.entries(handles)){
  const button=$(id)
  const value=isCut?(edit.selection?.[key]??0):edit[key]
  button.hidden=!edit.duration||(isCut&&!selecting)
  button.disabled=inactive||(selecting&&!isCut)
  button.style.left=100*value/duration+'%'
  button.setAttribute('aria-valuemin','0')
  button.setAttribute('aria-valuemax',String(duration))
  button.setAttribute('aria-valuenow',String(value))
  button.setAttribute('aria-valuetext',formatPosition(value))
  button.title=button.getAttribute('aria-label')+' · '+formatPosition(value)
 }
 $('cutSelection').hidden=!selecting
 if(selecting){
  const [a,b]=edit.selection
  $('cutSelection').style.left=100*a/duration+'%'
  $('cutSelection').style.width=100*(b-a)/duration+'%'
 }
 const blocks=keptRanges().map(([a,b])=>{
  const block=document.createElement('div')
  block.style.left=100*a/duration+'%'
  block.style.width=100*(b-a)/duration+'%'
  return block
 })
 $('editSegments').replaceChildren(...blocks)
 paintPosition()
}
function paintPosition(){
 $('scrub').value=Math.min(movie.currentTime,edit.duration)
 $('editPosition').textContent=formatPosition(movie.currentTime)
}
const clamp=(t,lo,hi)=>Math.min(Math.max(t,lo),hi)
function seekTo(t){
 movie.pause()
 if(movie.readyState)movie.currentTime=t
}
function moveHandle(key,isCut,t){
 t=Math.round(t*1000)/1000
 if(isCut){
  const [a,b]=edit.selection
  edit.selection[key]=key===0?clamp(t,edit.start,b-minSegment):clamp(t,a+minSegment,edit.end)
  return edit.selection[key]
 }
 edit[key]=key==='start'?clamp(t,0,edit.end-minSegment):clamp(t,edit.start+minSegment,edit.duration)
 return edit[key]
}
function pointerTime(clientX){
 const rect=$('timelineTrack').getBoundingClientRect()
 return clamp((clientX-rect.left)/rect.width,0,1)*edit.duration
}
function finishTrim(before){
 if(!keptRanges().length){
  restore(before)
  $('editHint').textContent=t('minSegmentHint')
  paintEdit()
 }else{
  $('editHint').textContent=''
  commit(before)
 }
}
for(const [id,[key,isCut]] of Object.entries(handles)){
 const handle=$(id)
 let drag=null
 handle.onpointerdown=e=>{
  if(e.button!==0||handle.disabled)return
  e.preventDefault()
  handle.focus({preventScroll:true})
  movie.pause()
  const trackWidth=$('timelineTrack').getBoundingClientRect().width
  const value=isCut?edit.selection[key]:edit[key]
  drag={pointer:e.pointerId,x:e.clientX,scale:edit.duration/trackWidth,value,before:snapshotEdit(),cut:edit.selection?.slice()}
  handle.setPointerCapture(e.pointerId)
 }
 handle.onpointermove=e=>{
  if(drag?.pointer!==e.pointerId)return
  seekTo(moveHandle(key,isCut,drag.value+(e.clientX-drag.x)*drag.scale))
  paintEdit()
 }
 handle.onpointerup=e=>{
  if(drag?.pointer!==e.pointerId)return
  const {before}=drag
  drag=null
  if(!isCut)finishTrim(before)
 }
 handle.onlostpointercapture=()=>{
  if(!drag)return
  if(isCut)edit.selection=drag.cut
  else restore(drag.before)
  drag=null
  paintEdit()
 }
 handle.onkeydown=e=>{
  if(!['ArrowLeft','ArrowRight','Home','End'].includes(e.key))return
  e.preventDefault()
  const before=snapshotEdit()
  const value=isCut?edit.selection[key]:edit[key]
  const step=e.shiftKey?1:.1
  const target={ArrowLeft:value-step,ArrowRight:value+step,Home:0,End:edit.duration}[e.key]
  seekTo(moveHandle(key,isCut,target))
  if(isCut)paintEdit()
  else finishTrim(before)
 }
}
function beginCut(t){
 const width=Math.min(1,(edit.end-edit.start)/2)
 if(width<minSegment)return
 const a=clamp(t-width/2,edit.start,edit.end-width)
 edit.selection=[a,a+width]
 seekTo(t)
 $('editHint').textContent=t('cutHint')
 paintEdit()
 $('cutStartHandle').focus({preventScroll:true})
}
function cancelCut(){
 edit.selection=null
 $('editHint').textContent=''
 paintEdit()
}
$('beginCut').onclick=()=>beginCut(movie.currentTime)
$('cancelCut').onclick=cancelCut
$('applyCut').onclick=()=>{
 if(!edit.selection)return
 const before=snapshotEdit()
 const cuts=[...edit.cuts,edit.selection].sort((a,b)=>a[0]-b[0])
 edit.cuts=[]
 for(const [a,b] of cuts){
  const last=edit.cuts.at(-1)
  if(last&&a<=last[1])last[1]=Math.max(last[1],b)
  else edit.cuts.push([a,b])
 }
 if(!keptRanges().length||edit.cuts.length>31){
  edit.cuts=before[2]
  $('editHint').textContent=t('cutLimitHint')
  return
 }
 cancelCut()
 commit(before)
}
let menuTime=0
function hideMenu(){ $('editMenu').hidden=true }
function openMenu(x,y,t){
 if($('scrub').disabled)return
 menuTime=t
 const menu=$('editMenu')
 menu.hidden=false
 menu.style.left=clamp(x,8,innerWidth-menu.offsetWidth-8)+'px'
 menu.style.top=clamp(y,8,innerHeight-menu.offsetHeight-8)+'px'
 $('menuStart').disabled=$('menuEnd').disabled=!!edit.selection
 $('menuCut').focus({preventScroll:true})
}
$('timeline').oncontextmenu=e=>{
 e.preventDefault()
 openMenu(e.clientX,e.clientY,pointerTime(e.clientX))
}
$('scrub').onkeydown=e=>{
 if(e.key!=='ContextMenu'&&!(e.key==='F10'&&e.shiftKey))return
 e.preventDefault()
 const rect=$('timelineTrack').getBoundingClientRect()
 openMenu(rect.left+rect.width*movie.currentTime/edit.duration,rect.bottom,movie.currentTime)
}
document.addEventListener('pointerdown',e=>{
 if(!$('editMenu').hidden&&!$('editMenu').contains(e.target))hideMenu()
})
$('menuCut').onclick=()=>{hideMenu();beginCut(menuTime)}
for(const [id,key] of [['menuStart','start'],['menuEnd','end']]){
 $(id).onclick=()=>{
  hideMenu()
  const before=snapshotEdit()
  seekTo(moveHandle(key,false,menuTime))
  finishTrim(before)
 }
}
$('saveEdits').onclick=()=>{
 $('editStatus').textContent=t('savingEdits')
 send('save_edit',{name:playing.name,edit:{muted,start:edit.start,end:edit.end,cuts:edit.cuts}})
}
function skipRemoved(){
 if(!playing||movie.paused||!$('editPreview').checked||!hasCuts()||movie.seeking)return
 const time=movie.currentTime
 const ranges=keptRanges()
 if(ranges.some(([a,b])=>time>=a-.001&&time<b-.001))return
 const next=ranges.find(([a])=>a>time)
 if(next)movie.currentTime=next[0]
 else{
  movie.pause()
  movie.currentTime=ranges[0]?.[0]??0
 }
}
let frameCheck=0
movie.addEventListener('play',()=>{
 skipRemoved()
 if(frameCheck||!movie.requestVideoFrameCallback)return
 function watch(){
  frameCheck=0
  skipRemoved()
  if(!movie.paused&&playing)frameCheck=movie.requestVideoFrameCallback(watch)
 }
 if(!movie.paused)frameCheck=movie.requestVideoFrameCallback(watch)
})
movie.addEventListener('pause',()=>{
 if(frameCheck){
  movie.cancelVideoFrameCallback(frameCheck)
  frameCheck=0
 }
})
movie.addEventListener('timeupdate',()=>{paintPosition();skipRemoved()})
$('scrub').oninput=()=>{
 const target=Number($('scrub').value)
 movie.pause()
 movie.currentTime=target
}
$('undoEdit').onclick=()=>{
 restore(edit.undo.pop())
 $('editStatus').textContent=''
 $('editHint').textContent=''
 paintEdit()
}
$('resetEdit').onclick=()=>{
 const before=snapshotEdit()
 restore([0,edit.duration,[]])
 $('editHint').textContent=''
 commit(before)
}
window.chrome.webview.addEventListener('message',e=>e.data.media?receive(e.data.media):update(e.data))
send('init')

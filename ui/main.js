'use strict';
const $=q=>document.querySelector(q);
const {invoke,convertFileSrc}=window.__TAURI__.core;
const {listen}=window.__TAURI__.event;
const names={ru:'Русский',en:'English',uk:'Українська'};
let preferences, system, hasAccess, shortcut, directory, phase, data=[], toastTimeout, current, generation=0, selectedId;
let peak=0, amplitude=0;
icons(document);
function notify(msg) {
  if($('#prefs').open && msg){
    $('#prefsError').textContent=String(msg);
    $('#prefsError').hidden=false;
    return;
  }
  clearTimeout(toastTimeout);
  $('#toast').textContent=String(msg);
  $('#toast').hidden=!msg;
  toastTimeout=setTimeout(()=>$('#toast').hidden=true,4200);
}
const act=(cmd,args)=>invoke(cmd,args).catch(e=>{notify(e);return null});
function time(seconds) {
  const num=n=>String(Math.floor(n)).padStart(2,'0');
  return (seconds>=3600?num(seconds/3600)+':':'')+num(seconds/60%60)+':'+num(seconds%60);
}
let mic, available, checking=false, installing=false;
function permissions(){
  const mac=system==='macos', needMic=mac&&mic!=='granted', needPaste=preferences.auto_paste&&!hasAccess;
  $('#permission').hidden=!needPaste;
  $('#grant').hidden=!mac;
  $('#grantMic').hidden=!needMic;
  $('#accessHint').hidden=!mac||(!needPaste&&!needMic);
  $('#accessHint span').textContent=needMic?'Для диктовки нужен доступ к микрофону':'Для автовставки нужен универсальный доступ';
  $('#accessHint button').textContent=needMic&&mic==='ask'?'Разрешить':'Открыть настройки';
  $('#permissionText').textContent=mac
    ?'Включите Sona в разделе «Конфиденциальность и безопасность → Универсальный доступ».'
    :'В Wayland назначьте сочетанию команду sona --toggle в настройках системы. Текст доступен в истории.';
  $('#micStep').hidden=$('#pasteStep').hidden=!mac;
  $('#allowMic').textContent=mic==='denied'?'Настройки':'Разрешить';
  $('#allowMic').hidden=!needMic;
  $('#allowPaste').hidden=!needPaste;
  $('#micDone').hidden=needMic;
  $('#pasteDone').hidden=needPaste;
  const ready=phase==='idle';
  $('#continue').disabled=!ready;
  $('#continue').textContent=ready?(needMic||mac&&needPaste?'Настроить позже':'Начать работу'):'Подготовка…';
  $('#skipNote').textContent=mac?'Разрешения можно выдать позже в настройках.':'Доступ к микрофону понадобится при первой диктовке.';
}
function settings(){
  $('#lang').value=preferences.lang;
  $('#language').textContent=names[preferences.lang];
  $('#paste').checked=preferences.auto_paste;
  $('#tray').checked=preferences.show_tray;
  $('#clipboard').value=preferences.clipboard;
  const help={
    always:'После каждой диктовки текст заменит содержимое буфера обмена.',
    on_failure:system==='macos'?'Если Sona не сможет вставить текст или проверить результат, она скопирует его.':
      'Система не подтверждает вставку. Sona оставит копию текста в буфере обмена.',
    never:system==='linux'?'В Linux для автовставки нужен буфер обмена. В этом режиме текст останется в истории.':
      'Буфер обмена не изменится. Текст можно скопировать вручную из истории.'
  };
  $('#copyHelp').textContent=help[preferences.clipboard];
  $('#welcome').hidden=preferences.onboarded;
  document.body.classList.toggle('setup',!preferences.onboarded);
  permissions();
}
let pending=Promise.resolve();
function save(change) {
  pending=pending.then(async()=>{
    const next={...preferences,...change};
    try{await invoke('save_settings',{settings:next});preferences=next;}
    catch(e){notify('Не удалось сохранить настройки · '+e)}
    settings();
  });
  return pending;
}
function showPrefs(appTab=false) {
  $('#appPrefs').hidden=!appTab;
  $('#dictationPrefs').hidden=appTab;
  $('#appTab').setAttribute('aria-pressed',String(appTab));
  $('#dictationTab').setAttribute('aria-pressed',String(!appTab));
  $('#prefsError').hidden=true;
  if(!$('#prefs').open)$('#prefs').showModal();
  notify('');
  $('#prefs').scrollTop=0;
}
async function checkPermissions(){
  const state=await act('permissions');
  if(state){hasAccess=state.access;mic=state.mic;permissions();}
}
async function request(microphone) {
  await act('request_permission',{mic:microphone});
  await checkPermissions();
}
function updateButtons(){
  $('#upgrade').hidden=!available||installing;
  $('#upgrade span').textContent='Доступна Sona '+available;
  $('#checkUpdate').disabled=installing||checking||!!available&&phase!=='idle';
  $('#checkUpdate').textContent=installing?'Устанавливаю…':checking?'Проверяю…':available?'Установить '+available:'Проверить обновления';
}
async function checkUpdates(manual=false){
  if(checking||installing)return;
  checking=true;
  updateButtons();
  try{
    available=await invoke('check_update');
    $('#updateInfo').textContent=available?'После установки Sona перезапустится.':'Установлена последняя версия.';
  }catch{
    if(manual)$('#updateInfo').textContent='Не удалось проверить обновления. Попробуйте позже.';
  }finally{checking=false;updateButtons();}
}
async function install(){
  if(!available)return checkUpdates(true);
  if(phase!=='idle'||installing)return;
  installing=true;updateButtons();
  $('#updateInfo').textContent='Скачиваю обновление…';
  try{await invoke('install_update',{version:available})}
  catch{
    installing=false;available=null;updateButtons();
    $('#updateInfo').textContent='Установка не удалась. Проверьте обновления ещё раз.';
  }
}
function bindSettings(initial){
  $('#version').textContent=initial.version;
  $('#about').textContent='Sona '+initial.version;
  $('#autostart').checked=initial.autostart===true;
  $('#autostart').disabled=initial.autostart==null;
  if(initial.autostart==null)$('#loginHelp').textContent='Настройки автозапуска недоступны.';
  $('#tray').disabled=!initial.tray;
  if(system==='macos'){
    $('#trayLabel').textContent='Показывать значок в строке меню';
    $('#backgroundHelp').textContent='После закрытия окна Sona исчезает из Dock. Диктовка работает даже без значка. Вернуться можно через Spotlight или Finder.';
  }
  $('#autostart').onchange=async e=>{
    const el=e.target, wanted=el.checked;
    el.disabled=true;
    try{el.checked=await invoke('autostart',{enabled:wanted})}
    catch(err){el.checked=!wanted;notify('Не удалось изменить автозапуск · '+err)}
    finally{el.disabled=false}
  };
  $('#tray').onchange=e=>save({show_tray:e.target.checked});
  $('#lang').onchange=e=>save({lang:e.target.value});
  $('#paste').onchange=e=>save({auto_paste:e.target.checked});
  $('#clipboard').onchange=e=>save({clipboard:e.target.value});
  $('#settings').onclick=$('#engine').onclick=$('#dictationTab').onclick=()=>showPrefs();
  $('#appTab').onclick=$('#upgrade button').onclick=()=>showPrefs(true);
  $('#checkUpdate').onclick=install;
  $('#quit').onclick=()=>{ $('#prefs').close();act('quit'); };
  $('#grant').onclick=$('#allowPaste').onclick=()=>request(false);
  $('#allowMic').onclick=$('#grantMic').onclick=()=>request(true);
  $('#accessHint button').onclick=()=>request(mic!=='granted');
  $('#continue').onclick=()=>save({onboarded:true});
  $('#retryModel').onclick=()=>act('download');
  window.addEventListener('focus',checkPermissions);
  document.addEventListener('visibilitychange',()=>{if(!document.hidden)checkPermissions()});
  if(system==='macos')setInterval(()=>{
    if(!document.hidden&&(!preferences.onboarded||$('#prefs').open||!$('#accessHint').hidden))checkPermissions();
  },3000);
  checkUpdates();
  setInterval(()=>checkUpdates(),6*60*60*1000);
}
function render(s) {
  const prev=phase;
  phase=s.phase;
  const idle=phase==='idle', recording=phase==='recording', failed=phase==='failed', loading=['init','loading'].includes(phase);
  document.body.classList.toggle('recording',recording);
  document.body.classList.toggle('busy',!idle);
  if (!idle) {
    notify('');
    if (current) current.audio.pause();
  }
  if (!recording) peak=0;
  if (idle || phase==='starting' || phase==='importing') {
    $('#timer').textContent='00:00';
    $('#subtitle').hidden=true;
    $('#subtitle').textContent='';
  }
  const texts={
    init:'Подготовка',loading:'Загрузка модели',failed:'Повторить загрузку',idle:'Начать запись',
    updating:'Обновление',starting:'Отменить',recording:'Остановить',finishing:'Завершаю',processing:'Распознаю',importing:'Распознаю'
  };
  $('#record').disabled=!(idle||failed||recording||phase==='starting');
  $('#record span').textContent=texts[phase];
  $('#record kbd').hidden=!shortcut||!(idle||recording);
  icon($('#record i'),failed?'retry':recording||phase==='starting'?'stop':'mic');
  $('#add').disabled=$('#dropzone').disabled=!idle;
  $('#lang').disabled=!idle&&!failed;
  const percent=s.progress||0;
  $('.progress').hidden=!(loading||phase==='importing'||phase==='processing');
  $('.progress div').style.width=percent+'%';
  const note=loading?(percent===100?'Запускаю TinyASR…':'Скачиваю TinyASR · 36 МБ · '+percent+'%'):
    failed?'Не удалось загрузить модель. Проверьте подключение и повторите попытку.':
    phase==='importing'?'Обрабатываю аудио'+(percent?' · '+percent+'%':'…'):
    phase==='starting'?'Подключаю микрофон…':'';
  $('#activity').hidden=!note;$('#activity').textContent=note;
  $('#modelState').textContent=loading?'Загрузка · '+percent+'%':failed?'Нет связи':'На устройстве';
  $('#modelDetails').textContent=failed?s.message:'Распознавание на устройстве. После загрузки модели интернет не нужен.';
  $('#modelDone').hidden=loading||failed;
  $('#loadTrack').hidden=!loading;
  $('#loadTrack div').style.width=percent+'%';
  $('#downloadInfo').textContent=failed?'Не удалось скачать модель. Проверьте сеть.':loading?note:'Готова к работе без интернета';
  $('#retryModel').hidden=!failed;
  $('#allowMic').disabled=$('#allowPaste').disabled=!idle;
  permissions();
  updateButtons();
  if (idle && s.message && prev!==undefined) notify(s.message);
}
function meter([seconds,level,caption]) {
  if(phase!=='recording')return;
  peak=level;
  $('#timer').textContent=time(seconds);
  const el=$('#subtitle');
  if(el.textContent!==caption) {
    el.textContent=caption;el.hidden=!caption;el.scrollTop=el.scrollHeight;
  }
}
function stopPlayer(){
  if(!current)return;
  current.audio.pause();current.audio.removeAttribute('src');current.audio.load();current=null;
}
function player(article,item) {
  const btn=article.querySelector('.play'),slider=article.querySelector('input'),elapsed=article.querySelector('.player span');
  let audio;
  function paint(on){
    icon(btn.firstElementChild,on?'pause':'play');
    btn.title=on?'Пауза':'Прослушать';
    btn.setAttribute('aria-label',btn.title);
  }
  function update(){
    slider.style.setProperty('--pos',slider.value/10+'%');
    elapsed.textContent=time(slider.value*item.seconds/1000);
  }
  async function play(){
    if(current?.audio===audio&&audio&&!audio.paused){audio.pause();return;}
    if(current?.audio!==audio||!audio){
      stopPlayer();
      audio=new Audio(convertFileSrc(directory+(system==='windows'?'\\':'/')+item.id+'.wav'));
      current={audio};
      audio.onloadedmetadata=()=>{audio.currentTime=+slider.value*audio.duration/1000;};
      audio.ontimeupdate=()=>{if(audio.duration&&!slider.matches(':active')){slider.value=1000*audio.currentTime/audio.duration;update();}};
      audio.onplay=()=>paint(true);
      audio.onpause=()=>paint(false);
      audio.onended=()=>{slider.value=0;update();paint(false);};
    }
    try{await audio.play();}catch(e){if(e.name!=='AbortError')notify('Не удалось воспроизвести запись');}
  }
  btn.onclick=play;
  slider.oninput=update;
  slider.onchange=()=>{if(audio?.duration)audio.currentTime=slider.value*audio.duration/1000;};
}
function historyView(){
  stopPlayer();
  const search=$('#query').value.toLocaleLowerCase().trim(), filter=$('#filter').value;
  const filtered=data.filter(x=>(!filter||(x.filename?'file':'mic')===filter)&&
      (x.text+' '+(x.filename||'')).toLocaleLowerCase().includes(search));
  document.body.classList.toggle('library-mode',data.length>0);
  $('#finder').hidden=$('#count').hidden=!data.length;
  $('.filter').classList.toggle('on',!!filter);
  $('#count').textContent=filtered.length;
  $('#dropzone').hidden=!!data.length;
  $('#noresults').hidden=!data.length||!!filtered.length;
  const list=$('#items');
  list.replaceChildren();list.scrollTop=0;
  const today=new Date().toDateString();
  for(const entry of filtered) {
    const article=$('#entry').content.firstElementChild.cloneNode(true);
    const q=s=>article.querySelector(s), id=entry.id, date=new Date(entry.created);
    icons(article);icon(q('.source'),entry.filename?'audio':'mic');
    q('.name').textContent=entry.filename||'Диктовка';
    q('.name').title=entry.filename||'Диктовка';
    q('time').textContent=(today===date.toDateString()?'Сегодня':date.toLocaleDateString('ru-RU',{day:'numeric', month:'short',year:date.getFullYear()===new Date().getFullYear()?undefined:'numeric'}))
      +', '+date.toLocaleTimeString('ru-RU',{hour:'2-digit',minute:'2-digit'});
    q('.length').textContent=time(entry.seconds)+' · '+entry.lang.toUpperCase();
    q('.text').textContent=entry.text||entry.error;
    q('.text').classList.add('collapsed');
    q('.copy').disabled=!entry.text;
    q('.copy').onclick=async()=>{
      try{await invoke('copy_text',{id})}catch(e){notify(e);return}
      icon(q('.copy i'),'check');notify('Текст скопирован');
      setTimeout(()=>icon(q('.copy i'),'copy'),1800);
    };
    q('.retry').onclick=()=>act('retry',{id});
    q('.remove').onclick=()=>{selectedId=id;$('#confirm').showModal();};
    q('.more').onclick=()=>{q('.more').textContent=q('.text').classList.toggle('collapsed')?'Показать полностью':'Свернуть';};
    player(article,entry);
    list.append(article);
  }
  requestAnimationFrame(()=>list.querySelectorAll('article').forEach(article=>{
    const t=article.querySelector('.text');
    article.querySelector('.more').hidden=t.classList.contains('collapsed')&&t.scrollHeight<=t.clientHeight+1;
  }));
}
async function load(reset=false){
  const n=++generation;
  const results=await act('entries');
  if(!results||n!==generation)return;
  if(reset){$('#query').value='';$('#filter').value='';}
  data=results;
  historyView();
}
function animate() {
  const canvas=$('#wave'),ctx=canvas.getContext('2d');
  const reduced=matchMedia('(prefers-reduced-motion: reduce)');
  let last=0;
  function frame(now){
    requestAnimationFrame(frame);
    const live=phase==='recording';
    if(document.hidden||!preferences.onboarded||(last&&now-last<(live?30:64)))return;
    if(reduced.matches&&!live&&last&&canvas.width===Math.round(canvas.clientWidth*devicePixelRatio))return;
    last=now;
    const w=canvas.clientWidth,h=canvas.clientHeight,scale=devicePixelRatio;
    if(!w||!h)return;
    if(canvas.width!==Math.round(w*scale)||canvas.height!==Math.round(h*scale)){
      canvas.width=Math.round(w*scale);canvas.height=Math.round(h*scale);ctx.setTransform(scale,0,0,scale,0,0);
    }
    ctx.clearRect(0,0,w,h);
    amplitude+=(peak-amplitude)*(peak>amplitude?.55:.2);
    const t=reduced.matches?0:now/3200;
    const strength=live?.25+amplitude*1.35:.92;
    const N=38;
    for(let i=0;i<N;i++){
      const u=i/(N-1), f=u-.5;
      const light=.075+.45*Math.pow(Math.abs(2*f),5);
      ctx.beginPath();
      for(let j=0;j<=320;j++){
        const x=j/320,v=x-.5;
        const envelope=Math.exp(-14*v*v);
        const a=Math.sin(v*17.5+f*2.6+.5*Math.sin(t));
        const b=Math.sin(v*32-1.6*f+.6*Math.cos(t*1.32));
        const c=Math.cos(v*7+1.6*f+t*.42);
        const y=(a*.64+b*.27+c*.18)*envelope + Math.sin(24*v+f*3+t*.35)*.065;
        const offset=(y+f*.23*envelope)*h*.34*strength;
        ctx.lineTo(x*w,h*.5+offset);
      }
      ctx.strokeStyle='rgba(237,241,247,'+light+')';ctx.lineWidth=i===0||i===N-1?1.15:.72;ctx.stroke();
    }
  }
  frame(performance.now());
}
async function start(){
  const initial=await invoke('snapshot');
  ({settings:preferences,platform:system,access:hasAccess,mic,shortcut,dir:directory}=initial);
  document.body.classList.toggle('mac',system==='macos');
  const keys=system==='macos'?['⌥','⇧','Пробел']:['Alt','Shift','Space'];
  for(const el of document.querySelectorAll('kbd'))for(const k of keys){
    const tag=document.createElement('span');tag.textContent=k;el.append(tag);
  }
  if(!shortcut)$('#keysHelp').textContent='Сочетание занято или недоступно. Освободите его и перезапустите Sona. Пока работает кнопка записи.';
  $('#directory').textContent=directory;
  settings();render(initial.status);bindSettings(initial);animate();
  document.body.classList.remove('boot');
  for(const btn of document.querySelectorAll('.dismiss'))btn.onclick=()=>btn.closest('dialog').close();
  for(const dialog of document.querySelectorAll('dialog'))dialog.onclick=e=>{
    if(e.target===dialog&&e.target.matches(':modal')&&(e.offsetX<0||e.offsetX>dialog.clientWidth||e.offsetY<0||e.offsetY>dialog.clientHeight))dialog.close();
  };
  $('#record').onclick=()=>act(phase==='failed'?'download':'toggle');
  $('#add').onclick=$('#dropzone').onclick=()=>act('choose');
  $('#query').oninput=$('#filter').onchange=historyView;
  $('#reset').onclick=()=>{$('#query').value='';$('#filter').value='';historyView();};
  $('#delete').onclick=async()=>{
    $('#confirm').close();stopPlayer();
    await act('remove',{id:selectedId});await load();
  };
  window.addEventListener('keydown',e=>{
    if(!preferences.onboarded||$('#prefs').open)return;
    if(e.metaKey||e.ctrlKey) {
      if(e.key.toLowerCase()==='f'&&data.length){e.preventDefault();$('#query').focus();}
      if(e.key.toLowerCase()==='o'&&phase==='idle'){e.preventDefault();act('choose');}
    }
  });
  await Promise.all([
    listen('status',e=>render(e.payload)),
    listen('meter',e=>meter(e.payload)),
    listen('history-changed',()=>load(true)),
    listen('update-progress',e=>$('#updateInfo').textContent='Скачиваю обновление · '+e.payload+'%'),
    listen('notice',e=>notify(e.payload)),
    listen('dragging',e=>$('#drop').hidden=!e.payload)
  ]);
  render((await invoke('snapshot')).status);
  if(!shortcut) notify('Сочетание клавиш недоступно. Проверьте настройки.');
  await load();
  await invoke('mounted');
}
start().catch(e=>notify('Ошибка запуска · '+e));

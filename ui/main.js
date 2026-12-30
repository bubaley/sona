'use strict';
const $=q=>document.querySelector(q);
const {invoke,convertFileSrc}=window.__TAURI__.core;
const {listen}=window.__TAURI__.event;
const names={ru:'Русский',en:'English',uk:'Українська'};
let preferences, system, hasAccess, shortcut, directory, phase, data=[], toastTimeout, current, generation=0, selectedId;
let peak=0, amplitude=0;
icons(document);
function notify(msg) {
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
function permissions(){
  const show=preferences.auto_paste&&!hasAccess;
  $('#permission').hidden=!show;
  $('#grant').hidden=system!=='macos';
  $('#accessHint').hidden=!show||system!=='macos';
  $('#permissionText').textContent=system==='macos'
    ?'Для вставки включите Sona в разделе «Конфиденциальность и безопасность → Универсальный доступ». Пока доступна вставка через ⌘V.'
    :'В Wayland назначьте сочетанию команду sona --toggle в настройках системы. Для вставки используйте Ctrl+V.';
}
function settings(){
  $('#lang').value=preferences.lang;
  $('#language').textContent=names[preferences.lang];
  $('#paste').checked=preferences.auto_paste;
  permissions();
}
async function save() {
  const next={lang:$('#lang').value,auto_paste:$('#paste').checked};
  try{await invoke('save_settings',{settings:next});preferences=next;}catch(e){notify(e)}
  settings();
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
    starting:'Отменить',recording:'Остановить',finishing:'Завершаю',processing:'Распознаю',importing:'Распознаю'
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
    if(document.hidden||(last&&now-last<(live?30:64)))return;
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
  ({settings:preferences,platform:system,access:hasAccess,shortcut,dir:directory}=initial);
  document.body.classList.toggle('mac',system==='macos');
  const keys=system==='macos'?['⌥','⇧','Пробел']:['Alt','Shift','Space'];
  for(const el of document.querySelectorAll('kbd'))for(const k of keys){
    const tag=document.createElement('span');tag.textContent=k;el.append(tag);
  }
  if(!shortcut)$('#keysHelp').textContent='Сочетание занято или недоступно. Освободите его и перезапустите Sona. Пока работает кнопка записи.';
  $('#directory').textContent=directory;
  settings();render(initial.status);animate();
  $('#settings').onclick=$('#engine').onclick=()=>$('#prefs').showModal();
  for(const btn of document.querySelectorAll('.dismiss'))btn.onclick=()=>btn.closest('dialog').close();
  for(const dialog of document.querySelectorAll('dialog'))dialog.onclick=e=>{
    if(e.target===dialog&&e.target.matches(':modal')&&(e.offsetX<0||e.offsetX>dialog.clientWidth||e.offsetY<0||e.offsetY>dialog.clientHeight))dialog.close();
  };
  $('#record').onclick=()=>act(phase==='failed'?'download':'toggle');
  $('#add').onclick=$('#dropzone').onclick=()=>act('choose');
  $('#lang').onchange=$('#paste').onchange=save;
  $('#query').oninput=$('#filter').onchange=historyView;
  $('#reset').onclick=()=>{$('#query').value='';$('#filter').value='';historyView();};
  $('#delete').onclick=async()=>{
    $('#confirm').close();stopPlayer();
    await act('remove',{id:selectedId});await load();
  };
  async function check(prompt){hasAccess=await act('access',{prompt});permissions();}
  $('#grant').onclick=$('#accessHint').onclick=()=>check(true);
  window.addEventListener('focus',()=>check(false));
  window.addEventListener('keydown',e=>{
    if(e.metaKey||e.ctrlKey) {
      if(e.key.toLowerCase()==='f'&&data.length){e.preventDefault();$('#query').focus();}
      if(e.key.toLowerCase()==='o'&&phase==='idle'){e.preventDefault();act('choose');}
    }
  });
  await Promise.all([
    listen('status',e=>render(e.payload)),
    listen('meter',e=>meter(e.payload)),
    listen('history-changed',()=>load(true)),
    listen('notice',e=>notify(e.payload)),
    listen('dragging',e=>$('#drop').hidden=!e.payload)
  ]);
  render((await invoke('snapshot')).status);
  if(!shortcut) notify('Сочетание клавиш недоступно. Проверьте настройки.');
  await load();
  await invoke('mounted');
}
start().catch(e=>notify('Ошибка запуска · '+e));

'use strict';
const $=q=>document.querySelector(q);
const {invoke,convertFileSrc}=window.__TAURI__.core;
const {listen}=window.__TAURI__.event;
let systemLanguage;
let preferences, system, hasAccess, shortcut, directory, phase, data=[], toastTimeout, current, generation=0, selectedId;
let peak=0, amplitude=0;
icons(document);
function notify(msg) {
  if($('#prefs').open && msg){
    $('#prefsError').textContent=t(String(msg));
    $('#prefsError').hidden=false;
    return;
  }
  clearTimeout(toastTimeout);
  $('#toast').textContent=t(String(msg));
  $('#toast').hidden=!msg;
  toastTimeout=setTimeout(()=>$('#toast').hidden=true,4200);
}
const act=(cmd,args)=>invoke(cmd,args).catch(e=>{notify(e);return null});
function time(seconds) {
  const num=n=>String(Math.floor(n)).padStart(2,'0');
  return (seconds>=3600?num(seconds/3600)+':':'')+num(seconds/60%60)+':'+num(seconds%60);
}
let mic, available, checking=false, installing=false, requestedPaste=false;
function permissions(){
  const mac=system==='macos', needMic=mac&&mic!=='granted', needPaste=!hasAccess;
  const recovery=$('#pasteRecovery');
  recovery.hidden=!mac||!needPaste;
  if(!needPaste){requestedPaste=false;recovery.open=false;}
  $('#permission').hidden=!needPaste;
  $('#pasteHelp').hidden=needPaste;
  $('.permissionActions').hidden=!mac||(!needPaste&&!needMic);
  $('#grant').hidden=!mac||!needPaste;
  $('#grantMic').hidden=!needMic;
  $('#accessHint').hidden=!mac||(!needPaste&&!needMic);
  $('#accessHint span').textContent=needMic?t('Для диктовки нужен доступ к микрофону'):t('Для автовставки нужен универсальный доступ');
  $('#accessHint button').textContent=needMic&&mic==='ask'?t('Разрешить'):requestedPaste&&!needMic?t('Как исправить'):t('Открыть настройки');
  $('#permissionText').textContent=mac
    ?t('Включите Sona в разделе «Конфиденциальность и безопасность → Универсальный доступ».')
    :t('Нет доступа к клавиатуре. Включите копирование и вставляйте текст через Ctrl+V.');
  $('#micStep').hidden=!mac;
  $('#pasteStep').hidden=!mac&&!wayland;
  $('#waylandPaste').hidden=!wayland;
  if(wayland){
    $('#permission').hidden=$('#pasteHelp').hidden=true;
    $('#pasteNote').textContent=t('При вставке система может запросить доступ к клавиатуре');
    $('#allowKeyboard').textContent=hasAccess?t('Отключить вставку'):t('Включить вставку');
    $('#allowPaste').textContent=t('Включить');
    $('#waylandInfo').textContent=hasAccess
      ?t('При вставке подтвердите доступ к клавиатуре, если попросит система. После Ctrl+V Sona сразу завершит сеанс.')
      :t('Sona запросит доступ к клавиатуре только при вставке. Можно просто копировать текст и вставлять вручную.');
    $('#accessHint').hidden=hasAccess||preferences.copy_after;
    $('#accessHint span').textContent=t('Настройте вставку текста в Wayland');
    $('#accessHint button').textContent=t('Настройки');
  }
  $('#allowMic').textContent=mic==='denied'?t('Настройки'):t('Разрешить');
  $('#allowMic').hidden=!needMic;
  $('#allowPaste').hidden=!needPaste;
  $('#micDone').hidden=needMic;
  $('#pasteDone').hidden=needPaste;
  const ready=phase==='idle';
  $('#continue').disabled=!ready;
  $('#continue').textContent=ready?(needMic||(mac||wayland)&&needPaste?t('Настроить позже'):t('Начать работу')):t('Подготовка…');
  $('#skipNote').textContent=mac||wayland?t('Разрешения можно выдать позже в настройках.'):t('Доступ к микрофону понадобится при первой диктовке.');
  if(requestedPaste&&needPaste)$('#skipNote').textContent=t('Sona уже включена? Удалите её из «Универсального доступа» кнопкой «−» и разрешите вставку заново.');
}
let defaultKey,wayland,gnome,keyLabel,lastStatus;
const symbols={Backquote:'`',Minus:'−',Equal:'=',BracketLeft:'[',BracketRight:']',Backslash:'\\',Semicolon:';',Quote:"'",Comma:',',Period:'.',Slash:'/',ArrowLeft:'←',ArrowRight:'→',ArrowDown:'↓',ArrowUp:'↑'};
function keyName(key){
  const mods=system==='macos'?{Ctrl:'⌃',Alt:'⌥',Shift:'⇧',Super:'⌘'}:{Super:system==='windows'?'Win':'Super'};
  return mods[key]||symbols[key]||(key==='Space'?t('Пробел'):key.replace(/^(Key|Digit)/,''));
}
function paintKeys(el,keys){
  el.replaceChildren();
  for(const key of keys){
    const span=document.createElement('span');
    span.textContent=keyName(key);
    el.append(span);
  }
}
function drawKeys(){
  const keys=wayland&&keyLabel?[keyLabel]:preferences.hotkey.split('+');
  for(const el of document.querySelectorAll('#record kbd,.keyActions kbd'))paintKeys(el,keys);
  const help=wayland&&!shortcut?t('В Wayland разрешите сочетание в системном диалоге. Если он недоступен, назначьте команду sona --toggle в настройках клавиатуры.'):
    !shortcut?t('Сочетание занято или недоступно. Выберите другое.'):'';
  const systemHelp=gnome?t('Сочетание сохранится в GNOME. Нажмите один раз для записи и ещё раз для остановки. Удержание недоступно.'):
    wayland&&shortcut?t('Нажмите «Изменить» и выберите сочетание для Sona в системном окне. Удерживайте клавиши или нажмите дважды для старта и остановки.'):'';
  $('#setupHelp').textContent=gnome?t('Сохраните сочетание в GNOME для записи по нажатию.'):help||t('Нажмите, чтобы изменить');
  $('#keysHelp').textContent=systemHelp||help||t('Одно нажатие начинает диктовку, следующее завершает. Можно удерживать клавиши, пока говорите.');
  $('#record kbd').hidden=!shortcut||!['idle','recording'].includes(phase);
}
function cancelEdit(){
  if($('#keyEditor').open)$('#keyEditor').close();
}
function bindKeys(){
  const editor=$('#keyEditor'), select=$('#primaryKey'), hint=$('#keyHint'), submit=$('#saveKey');
  const buttons=[...editor.querySelectorAll('[data-mod]')];
  const choices=['Space',...Array.from('ABCDEFGHIJKLMNOPQRSTUVWXYZ',c=>'Key'+c),
    ...Array.from('0123456789',c=>'Digit'+c),...Array.from({length:20},(_,i)=>'F'+(i+1)),
    ...Object.keys(symbols),...Array.from('0123456789',c=>'Numpad'+c)];
  let mods=[],primary='',busy=false;
  function preview(message=''){
    const valid=mods.length>0&&!!primary;
    paintKeys($('.keyPreview kbd'),[...mods,primary||'…']);
    select.value=primary;
    $('#chosen').textContent=primary?keyName(primary):t('Выберите клавишу');
    for(const btn of buttons)btn.setAttribute('aria-pressed',String(mods.includes(btn.dataset.mod)));
    const same=[...mods,primary].join('+')===preferences.hotkey&&shortcut;
    hint.textContent=message||(!mods.length?t('Добавьте хотя бы одну клавишу из верхнего ряда.'):
      !primary?t('Добавьте букву, цифру, пробел или другую клавишу из списка.'):
      same?t('Это текущее сочетание.'):t('Нажмите «Сохранить», чтобы применить сочетание.'));
    submit.disabled=busy||!valid||same;
  }
  function preset(value){
    const keys=value.split('+');
    primary=keys.pop();
    mods=keys;
    preview();
  }
  for(const btn of buttons){
    const mod=btn.dataset.mod;
    if(system==='macos')btn.textContent=keyName(mod)+' '+({Ctrl:'Ctrl',Alt:'Option',Super:'Cmd',Shift:'Shift'})[mod];
    else btn.textContent=keyName(mod);
    btn.onclick=()=>{
      btn.setAttribute('aria-pressed',String(!mods.includes(mod)));
      mods=buttons.filter(b=>b.getAttribute('aria-pressed')==='true').map(b=>b.dataset.mod);
      preview();
    };
  }
  select.onchange=()=>{primary=select.value;preview();$('.keyPreview').focus()};
  $('#defaultKey').onclick=()=>preset(defaultKey);
  for(const el of document.querySelectorAll('.editKey'))el.onclick=async()=>{
    $('#prefsError').hidden=true;
    if(wayland&&!gnome){
      await act('edit_shortcut',{editing:true});
      return;
    }
    $('#editorIntro').textContent=gnome?t('При сохранении Sona добавит команду диктовки в сочетания клавиш GNOME. Работает по нажатию.'):t('Нажмите новое сочетание или выберите клавиши ниже.');
    select.replaceChildren(new Option(t('Выберите клавишу'),''),...choices.map(code=>new Option(keyName(code),code)));
    preset(preferences.hotkey);
    editor.showModal();
    $('.keyPreview').focus();
    try{await invoke('edit_shortcut',{editing:true})}
    catch(e){editor.close();notify(e)}
  };
  editor.addEventListener('close',()=>act('edit_shortcut',{editing:false}));
  window.addEventListener('blur',()=>{if(editor.open)act('edit_shortcut',{editing:false})});
  window.addEventListener('focus',()=>{if(editor.open)act('edit_shortcut',{editing:true})});
  window.addEventListener('keydown',e=>{
    if(!editor.open)return;
    e.stopImmediatePropagation();
    if(e.key==='Escape'){e.preventDefault();cancelEdit();return;}
    if(e.key==='Tab'||e.target===select)return;
    const held=[e.ctrlKey&&'Ctrl',e.altKey&&'Alt',e.shiftKey&&'Shift',e.metaKey&&'Super'].filter(Boolean);
    if(!held.length&&e.target.closest('button')&&['Enter','Space'].includes(e.code))return;
    e.preventDefault();
    if(e.repeat||busy)return;
    if(!held.length&&e.key==='Enter'){submit.click();return;}
    if(held.length)mods=held;
    if(['Control','Alt','Shift','Meta','AltGraph'].includes(e.key)||/^(Control|Alt|Shift|Meta)(Left|Right)$/.test(e.code)){
      primary='';preview();return;
    }
    const code=e.code||(/^[a-z]$/i.test(e.key)?'Key'+e.key.toUpperCase():e.key===' '?'Space':e.key);
    if(!choices.includes(code)){
      primary='';preview(t('Эта клавиша недоступна. Выберите другую из списка.'));return;
    }
    primary=code;
    preview();
  },true);
  submit.onclick=async()=>{
    if(submit.disabled)return;
    busy=true;submit.disabled=true;
    const ok=await save({hotkey:[...mods,primary].join('+')});
    busy=false;
    if(ok)editor.close();
    else submit.disabled=false;
  };
  return listen('shortcut-preview',()=>{if(editor.open)preset(preferences.hotkey)});
}
function bindLinuxHeader(){
  document.body.classList.add('linux');
  const win=window.__TAURI__.window.getCurrentWindow();
  $('#windowControls').hidden=false;
  $('#closeWindow').onclick=()=>win.close().catch(notify);
  $('#minimize').onclick=()=>win.minimize().catch(notify);
  $('#maximize').onclick=()=>win.toggleMaximize().catch(notify);
  window.addEventListener('resize',updateMaximize);
}
async function updateMaximize(){
  if(system!=='linux')return;
  const maximized=await window.__TAURI__.window.getCurrentWindow().isMaximized();
  document.body.classList.toggle('maximized',maximized);
  const button=$('#maximize');
  button.title=t(maximized?'Восстановить размер':'Развернуть окно');
  button.setAttribute('aria-label',button.title);
  icon(button.firstElementChild,maximized?'restore':'maximize');
}
function localize(){
  setLocale(preferences.interface==='system'?systemLanguage:preferences.interface);
  updateMaximize();
  if($('#autostart').disabled)$('#loginHelp').textContent=t('Настройки автозапуска недоступны.');
  if(system==='macos'){
    $('#trayLabel').textContent=t('Показывать значок в строке меню');
    $('#backgroundHelp').textContent=t('Без значка диктовка работает. Открыть Sona можно в Spotlight.');
  }
  if(lastStatus){
    render({...lastStatus,message:lastStatus.phase==='idle'?'':lastStatus.message});
    historyView();
  }
}
function indicatorSettings(){
  const {hud_position:position,hud_actions:actions}=preferences;
  for(const btn of document.querySelectorAll('[data-pos]'))btn.setAttribute('aria-pressed',String(btn.dataset.pos===position));
  for(const btn of document.querySelectorAll('[data-actions]'))btn.setAttribute('aria-pressed',String(btn.dataset.actions===actions));
  const demo=$('#hudPreview');
  demo.dataset.placement=position;
  demo.dataset.mode=actions;
  $('#positionHelp').textContent=position==='cursor'?t('Остаётся там, где была мышь в начале записи.'):t('На экране, где была мышь в начале записи.');
  $('#actionHelp').textContent=actions==='hidden'?t('Остановить запись можно сочетанием клавиш или в Sona.'):
    actions==='hover'?t('Наведите мышь на таймер. Попробуйте на примере выше.'):
      t('× — оставить в истории, ⧉ — скопировать, ↗ — вставить без Enter.');
}
function settings(){
  indicatorSettings();
  if(wayland)hasAccess=preferences.wayland_paste;
  drawKeys();
  $('#lang').value=preferences.lang;
  $('.interface').value=preferences.interface;
  for(const el of document.querySelectorAll('.locale select')){
    el.parentElement.querySelector('span').textContent=el.selectedOptions[0].textContent;
  }
  $('#language').textContent=$('#lang').selectedOptions[0].textContent;
  $('#keepCopy').checked=preferences.copy_after;
  $('#tray').checked=preferences.show_tray;
  $('#copyHelp').textContent=preferences.copy_after
    ?t('Текст останется в системном буфере обмена. Его можно вставить в другое приложение.')
    :wayland&&!hasAccess?t('Без разрешения включите копирование и нажимайте Ctrl+V. Или копируйте нужный текст из истории.'):system==='windows'?t('Sona отправит текст без копирования. Скопировать его можно из истории.'):
      t('После вставки Sona восстановит буфер. Копия останется в истории.');
  $('#welcome').hidden=preferences.onboarded;
  document.body.classList.toggle('setup',!preferences.onboarded);
  permissions();
}
let pending=Promise.resolve();
function save(change) {
  pending=pending.then(async()=>{
    const next={...preferences,...change};
    const localeChanged=preferences.interface!==next.interface;
    try{
      await invoke('save_settings',{settings:next});
      preferences=next;
      $('#prefsError').hidden=true;
      if(localeChanged)localize();
    }
    catch(e){
      if($('#keyEditor').open)$('#keyHint').textContent=t(String(e));
      else notify(t('Не удалось сохранить настройки · ')+t(String(e)));
      settings();return false;
    }
    settings();return true;
  });
  return pending;
}
function showPrefs(tab='dictation') {
  for(const name of ['dictation','hud','app']){
    $('#'+name+'Prefs').hidden=name!==tab;
    $('#'+name+'Tab').setAttribute('aria-pressed',String(name===tab));
  }
  $('#prefsError').hidden=true;
  if(!$('#prefs').open)$('#prefs').showModal();
  notify('');
  $('#prefs').scrollTop=0;
}
async function checkPermissions(){
  const state=await act('permissions');
  if(state){
    if(!wayland)hasAccess=state.access;
    mic=state.mic;permissions();
  }
  return !!state;
}
async function refreshPermissions({currentTarget:btn}) {
  btn.disabled=true;
  const ok=await checkPermissions();
  btn.disabled=false;
  if(ok){
    icon(btn.firstElementChild,'check');
    clearTimeout(btn.resetIcon);
    btn.resetIcon=setTimeout(()=>icon(btn.firstElementChild,'retry'),1300);
  }
}
async function request(microphone) {
  if(!microphone)requestedPaste=true;
  await act('request_permission',{mic:microphone});
  await checkPermissions();
}
function updateButtons(){
  $('#upgrade').hidden=!available||installing;
  $('#upgrade span').textContent=available?t('Доступно обновление Sona ')+available:'';
  $('#upgrade button').disabled=phase!=='idle';
  $('#checkUpdate').disabled=installing||checking||!!available&&phase!=='idle';
  $('#checkUpdate').textContent=installing?t('Устанавливаю…'):checking?t('Проверяю…'):available?t('Установить ')+available:t('Проверить обновления');
}
let lastCheck=0;
async function checkUpdates(manual=false){
  if(checking||installing)return;
  lastCheck=Date.now();
  checking=true;
  updateButtons();
  try{
    available=await invoke('check_update');
    $('#updateInfo').textContent=available?t('После установки Sona перезапустится.'):t('Установлена последняя версия.');
  }catch{
    if(manual)$('#updateInfo').textContent=t('Не удалось проверить обновления. Попробуйте позже.');
  }finally{checking=false;updateButtons();}
}
async function install(){
  if(!available)return checkUpdates(true);
  if(phase!=='idle'||installing)return;
  installing=true;updateButtons();
  $('#updateInfo').textContent=t('Скачиваю обновление…');
  try{await invoke('install_update',{version:available})}
  catch{
    installing=false;updateButtons();
    $('#updateInfo').textContent=t('Установка не удалась. Проверьте обновления ещё раз.');
  }
}
function bindSettings(initial){
  $('#version').textContent=initial.version;
  $('#clipboardHint').hidden=!initial.needsClipboard;
  $('#about').textContent='Sona '+initial.version;
  $('#autostart').checked=initial.autostart===true;
  $('#autostart').disabled=initial.autostart==null;
  $('#tray').disabled=!initial.tray;
  $('.interface').onchange=e=>save({interface:e.target.value});

  $('#autostart').onchange=async e=>{
    const el=e.target, wanted=el.checked;
    el.disabled=true;
    try{el.checked=await invoke('autostart',{enabled:wanted})}
    catch(err){el.checked=!wanted;notify(t('Не удалось изменить автозапуск · ')+err)}
    finally{el.disabled=false}
  };
  $('#tray').onchange=e=>save({show_tray:e.target.checked});
  $('#lang').onchange=e=>save({lang:e.target.value});
  $('#keepCopy').onchange=e=>save({copy_after:e.target.checked});
  $('#settings').onclick=$('#dictationTab').onclick=()=>showPrefs();
  $('#hudTab').onclick=()=>showPrefs('hud');
  for(const btn of document.querySelectorAll('[data-pos]'))btn.onclick=()=>save({hud_position:btn.dataset.pos});
  for(const btn of document.querySelectorAll('[data-actions]'))btn.onclick=()=>save({hud_actions:btn.dataset.actions});
  $('#appTab').onclick=$('#engine').onclick=()=>showPrefs('app');
  $('#upgrade button').onclick=()=>{showPrefs('app');$('#checkUpdate').scrollIntoView({block:'nearest'});};
  $('#checkUpdate').onclick=install;
  $('#quit').onclick=()=>{ $('#prefs').close();act('quit'); };
  async function keyboardAccess(){
    const btn=$('#allowKeyboard');
    if(btn.disabled)return;
    btn.disabled=$('#allowPaste').disabled=true;
    $('#prefsError').hidden=true;
    try{await save({wayland_paste:!hasAccess});}
    finally{btn.disabled=false;$('#allowPaste').disabled=phase!=='idle';}
  }
  for(const btn of document.querySelectorAll('.refreshPermissions')){
    btn.hidden=system!=='macos';
    btn.onclick=refreshPermissions;
  }
  $('#allowKeyboard').onclick=keyboardAccess;
  $('#grant').onclick=$('#allowPaste').onclick=wayland?keyboardAccess:()=>request(false);
  $('#allowMic').onclick=$('#grantMic').onclick=()=>request(true);
  $('#accessHint button').onclick=()=>{
    if(wayland)return showPrefs();
    if(mic==='granted'&&requestedPaste){
      $('#pasteRecovery').open=true;
      showPrefs();
    }else request(mic!=='granted');
  };
  $('#continue').onclick=()=>save({onboarded:true});
  $('#retryModel').onclick=()=>act('download');
  const refresh=()=>{
    checkPermissions();
    if(Date.now()-lastCheck>=60000)checkUpdates();
  };
  window.addEventListener('focus',refresh);
  document.addEventListener('visibilitychange',()=>{if(!document.hidden)refresh()});
  if(system==='macos')setInterval(()=>{
    if(!document.hidden&&(!preferences.onboarded||$('#prefs').open||!$('#accessHint').hidden))checkPermissions();
  },3000);
  checkUpdates();
  setInterval(()=>checkUpdates(),15*60*1000);
}
function render(s) {
  lastStatus=s;
  const canEdit=['idle','loading','init','failed'].includes(s.phase);
  if(!canEdit)cancelEdit();
  for(const el of document.querySelectorAll('.keyActions button'))el.disabled=!canEdit;
  const prev=phase;
  phase=s.phase;
  const idle=phase==='idle', recording=phase==='recording', failed=phase==='failed', loading=['init','loading'].includes(phase);
  document.body.classList.toggle('recording',recording||phase==='starting');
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
    init:t('Подготовка'),loading:t('Загрузка модели'),failed:t('Повторить загрузку'),idle:t('Начать запись'),
    updating:t('Обновление'),starting:t('Остановить'),recording:t('Остановить'),finishing:t('Завершаю'),processing:t('Распознаю'),importing:t('Распознаю')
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
  const note=loading?(percent===100?t('Запускаю TinyASR…'):t('Скачиваю TinyASR · 36 МБ · ')+percent+'%'):
    failed?t('Не удалось загрузить модель. Проверьте подключение и повторите попытку.'):
    phase==='importing'?t('Обрабатываю аудио')+(percent?' · '+percent+'%':'…'):'';
  $('#activity').hidden=!note;$('#activity').textContent=note;
  $('#modelState').textContent=loading?t('Загрузка · ')+percent+'%':failed?t('Нет связи'):t('На устройстве');
  $('#modelDetails').hidden=!failed;
  $('#modelDetails').textContent=failed?t(s.message):'';
  $('#modelDone').hidden=loading||failed;
  $('#loadTrack').hidden=!loading;
  $('#loadTrack div').style.width=percent+'%';
  $('#downloadInfo').textContent=failed?t('Не удалось скачать модель. Проверьте сеть.'):loading?note:t('Готова к работе без интернета');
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
    btn.title=on?t('Пауза'):t('Прослушать');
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
    try{await audio.play();}catch(e){if(e.name!=='AbortError')notify(t('Не удалось воспроизвести запись'));}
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
    q('.name').textContent=entry.filename||t('Диктовка');
    q('.name').title=entry.filename||t('Диктовка');
    const locale=document.documentElement.lang;
    q('time').textContent=(today===date.toDateString()?t('Сегодня'):date.toLocaleDateString(locale,{day:'numeric', month:'short',year:date.getFullYear()===new Date().getFullYear()?undefined:'numeric'}))
      +', '+date.toLocaleTimeString(locale,{hour:'2-digit',minute:'2-digit'});
    q('.length').textContent=time(entry.seconds)+' · '+entry.lang.toUpperCase();
    q('.text').textContent=entry.text||t(entry.error);
    q('.text').classList.add('collapsed');
    q('.copy').disabled=!entry.text;
    q('.copy').onclick=async()=>{
      try{await invoke('copy_text',{id})}catch(e){notify(e);return}
      icon(q('.copy i'),'check');notify(t('Текст скопирован'));
      setTimeout(()=>icon(q('.copy i'),'copy'),1800);
    };
    q('.retry').onclick=()=>act('retry',{id});
    q('.remove').onclick=()=>{selectedId=id;$('#confirm').showModal();};
    q('.more').onclick=()=>{q('.more').textContent=q('.text').classList.toggle('collapsed')?t('Показать полностью'):t('Свернуть');};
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
  if(system==='linux')bindLinuxHeader();
  ({defaultKey,wayland,gnome,keyLabel,systemLanguage}=initial);
  $('#directory').textContent=directory;
  bindSettings(initial);localize();settings();render(initial.status);animate();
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
    bindKeys(),
    listen('status',e=>render(e.payload)),
    listen('meter',e=>meter(e.payload)),
    listen('history-changed',()=>load(true)),
    listen('update-progress',e=>$('#updateInfo').textContent=t('Скачиваю обновление · ')+e.payload+'%'),
    listen('shortcut-status',e=>{[shortcut,keyLabel,gnome]=e.payload;drawKeys();}),
    listen('notice',e=>notify(e.payload)),
    listen('dragging',e=>$('#drop').hidden=!e.payload)
  ]);
  const latest=await invoke('snapshot');
  ({shortcut,keyLabel,gnome}=latest);drawKeys();render(latest.status);
  if(!shortcut&&!wayland) notify(t('Сочетание клавиш недоступно. Проверьте настройки.'));
  await load();
  await invoke('mounted');
}
start().catch(e=>notify(t('Ошибка запуска · ')+e));

import { webkit, chromium } from 'playwright';
import assert from 'node:assert/strict';
import { mkdir } from 'node:fs/promises';
const out = new URL('../.cache/',import.meta.url);
await mkdir(out,{recursive:true});
const engine=process.env.BROWSER==='chromium'?chromium:webkit;
const browser=await engine.launch({executablePath:process.env.EXE,headless:true});
const errors=[];
try {
  const page=await browser.newPage({viewport:{width:900,height:672}});
  page.on('pageerror',err=>errors.push(err.message));
  await page.addInitScript(()=>{
    const listeners={};
    const wayland=location.search==='?wayland';
    const linux=location.search==='?linux'||wayland;
    const access=linux&&!wayland;
    const defaultKey=linux?'Ctrl+Alt+Space':'Alt+Shift+Space';
    let maximized=false;
    const native={
      close:async()=>calls.push('close'),
      minimize:async()=>calls.push('minimize'),
      toggleMaximize:async()=>{
        calls.push('toggleMaximize');
        maximized=!maximized;
        window.dispatchEvent(new Event('resize'));
      },
      isMaximized:async()=>maximized
    };
    const systemLanguage=location.search==='?english'?'en':'ru';
    const settings=window.saved={lang:systemLanguage,interface:'system',hotkey:defaultKey,copy_after:false,wayland_paste:false,hud_position:"bottom",hud_actions:"always",show_tray:true,onboarded:false};
    const status={phase:'idle',progress:0,message:''};
    let entries=[];
    window.fire=(evt,payload)=>listeners[evt]?.({payload});
    window.calls=[];
    window.__TAURI__={
      window:{getCurrentWindow:()=>native},
      core:{invoke:async(cmd,args)=>{
        calls.push(cmd);
        if(cmd==='snapshot')return {version:'0.3.6',systemLanguage,defaultKey,tray:true,autostart:false,mic:'granted',settings,status,platform:linux?'linux':'macos',dir:'/tmp/audio',shortcut:!wayland,wayland,gnome:wayland,access};
        if(cmd==='stop_dictation')window.lastStop=args;
        if(cmd==='hud_bounds')window.lastBounds=args;
        if(cmd==='entries')return entries;
        if(cmd==='permissions')return window.testPermissions||{access,mic:'granted'};
        if(cmd==='save_settings'&&args.settings.hotkey==='Alt+KeyX')throw 'Сочетание занято или недоступно. Выберите другое.';
        if(cmd==='save_settings')Object.assign(settings,args.settings);
        if(cmd==='autostart')return args.enabled;
        if(cmd==='check_update')return window.newVersion||null;
        if(cmd==='install_update')throw new Error('test failure');
        if(cmd==='remove')entries=entries.filter(item=>item.id!==args.id);
        if(cmd==='toggle'){
          status.phase=status.phase==='idle'?'recording':'idle';
          fire('status',status);
        }
        return null;
      }, convertFileSrc:x=>x},
      event:{listen:async(name,cb)=>listeners[name]=cb}
    };
    window.seed=()=>{
      entries=[{id:'one',created:Date.now(),filename:null,lang:'ru',seconds:4.84,text:'Привет, проверка записи. Давай встретимся завтра в 5 часов вечера.'},
        {id:'two',created:Date.now()-40000000,filename:'voice.m4a',lang:'ru',seconds:62,text:'Это расшифровка файла. '.repeat(60)}];
      fire('history-changed');
    };
  });
  const load=async file=>page.goto(new URL('../ui/'+file+'.html',import.meta.url).href);
  const shot=async name=>page.screenshot({path:new URL(name+'.png',out).pathname});
  const expectText=async (selector,text)=>assert.equal(await page.textContent(selector),text);
  await page.goto(new URL('../ui/index.html?english',import.meta.url).href);
  await page.waitForSelector('#continue:enabled',{timeout:3000});
  await shot('welcome');
  assert.equal(await page.getAttribute('#setupRefresh','aria-label'),'Check permissions');
  const refreshAccess=async(selector,access,mic)=>{
    const button=page.locator(selector);
    // Reveal the new OS state on the click itself. A background poll can
    // otherwise dismiss the permission banner while WebKit waits to click it.
    await button.evaluate((el,state)=>{
      el.addEventListener('click',()=>{
        window.testPermissions=state;
        window.permissionsBeforeClick=calls.filter(c=>c==='permissions').length;
      },{capture:true,once:true});
    },{access,mic});
    await button.click();
    assert.ok(await page.evaluate(()=>calls.filter(c=>c==='permissions').length>window.permissionsBeforeClick));
    assert.ok(await page.evaluate(()=>!calls.includes('request_permission')));
  };
  await refreshAccess('#setupRefresh',true,'granted');
  assert.ok(await page.isVisible('#pasteDone'));
  await refreshAccess('#setupRefresh',false,'denied');
  assert.ok(await page.isVisible('#allowPaste')&&await page.isVisible('#allowMic'));
  assert.ok(await page.isHidden('#windowControls'));
  assert.equal(await page.locator('header select,#welcome select').count(),0);
  assert.equal(await page.locator('#appPrefs .languages select').count(),2);
  await expectText('#welcome h1','Set up dictation');
  await page.click('#welcome .editKey');
  await page.keyboard.press('Control+Shift+d');
  await page.click('#saveKey');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Ctrl+Shift+KeyD');
  await page.click('#welcome .editKey');
  await page.keyboard.press('Alt+x');
  await page.click('#saveKey');
  await expectText('#keyHint','Shortcut unavailable or in use. Try another one.');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Ctrl+Shift+KeyD');
  await page.click('#defaultKey');
  await page.click('#saveKey');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Alt+Shift+Space');
  await page.click('#continue');
  assert.ok(await page.isHidden('#setupRefresh'));
  await refreshAccess('#accessHint .refreshPermissions',true,'granted');
  assert.ok(await page.isHidden('#accessHint'));
  await page.click('#settings');
  await refreshAccess('#dictationPrefs .refreshPermissions',false,'denied');
  assert.ok(await page.isVisible('#grantMic')&&await page.isVisible('#grant'));
  await refreshAccess('#dictationPrefs .refreshPermissions',true,'granted');
  assert.ok(await page.isHidden('.permissionActions'));
  await page.keyboard.press('Escape');
  await page.click('#engine');
  await expectText('#language','English');
  await expectText('#appPrefs .languages .row:last-child label span','System default');
  await page.selectOption('.interface','ru');
  await expectText('#prefs h2','Настройки');
  await expectText('#language','English');
  await load('index');
  await page.waitForSelector('#continue:enabled');
  await expectText('#welcome h1','Настроим диктовку');
  assert.ok(await page.evaluate(()=>!calls.includes('request_permission')));
  await expectText('#version','0.3.6');
  await page.evaluate(()=>fire('status',{phase:'loading',progress:45}));
  assert.ok(await page.isDisabled('#continue'));
  await page.evaluate(()=>fire('status',{phase:'failed',message:'Нет сети'}));
  await page.click('#retryModel');
  await page.evaluate(()=>fire('status',{phase:'idle'}));
  await page.click('#allowPaste');
  assert.ok(await page.evaluate(()=>calls.includes('request_permission')));
  assert.match(await page.textContent('#skipNote'),/Универсального доступа/);
  await page.click('#continue');
  await page.waitForSelector('#accessHint');
  await page.click('#accessHint button');
  assert.ok(await page.isVisible('#pasteRecovery[open] p'));
  await shot('recovery');
  await page.click('#pasteRecovery summary');
  await page.keyboard.press('Escape');
  await page.waitForTimeout(300);
  await shot('home');
  await page.click('#record');
  assert.ok(await page.isDisabled('#lang'));
  await page.evaluate(()=>fire('meter',[5,.55,'Привет, проверка записи. Давай встретимся завтра в 5 часов вечера.']));
  await expectText('#timer','00:05');
  await shot('recording');
  await page.click('#record');
  await page.evaluate(()=>seed());
  await page.waitForSelector('article');
  await shot('history');
  await page.click('.copy');
  await expectText('#toast','Текст скопирован');
  await page.fill('#query','завтра');
  assert.equal(await page.locator('article').count(),1);
  await page.fill('#query','');
  await page.selectOption('#filter','file');
  assert.equal(await page.locator('article').count(),1);
  await page.click('.more');
  await expectText('.more','Свернуть');
  await page.click('.remove');await page.click('#delete');
  await page.waitForSelector('#reset');await page.click('#reset');
  await page.click('#settings');
  const permissions=async (access,mic)=>{
    await page.evaluate(state=>{
      window.testPermissions=state;
      window.dispatchEvent(new Event('focus'));
    },{access,mic});
  };
  const equalButtons=async()=>{
    const paste=await page.locator('#grant').boundingBox();
    const mic=await page.locator('#grantMic').boundingBox();
    assert.equal(paste.height,36);
    assert.equal(paste.height,mic.height);
    assert.equal(paste.width,mic.width);
    assert.equal(paste.y,mic.y);
    assert.ok(paste.x+paste.width<mic.x);
    assert.ok(await page.locator('.permissionActions button').evaluateAll(nodes=>nodes.every(el=>el.scrollWidth<=el.clientWidth)));
  };
  await permissions(false,'denied');
  await equalButtons();
  await shot('settings');
  await page.click('#dictationPrefs .editKey');
  await page.keyboard.down('Alt');
  assert.equal(await page.getAttribute('[data-mod=Alt]','aria-pressed'),'true');
  await page.keyboard.up('Alt');
  await page.click('[data-mod=Shift]');
  await page.selectOption('#primaryKey','KeyM');
  await page.waitForTimeout(230);
  await shot('editor');
  await page.click('#saveKey');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Alt+Shift+KeyM');
  await page.click('#dictationPrefs .editKey');
  await page.keyboard.press('Control+ArrowLeft');
  assert.ok(await page.isEnabled('#saveKey'));
  await page.evaluate(()=>fire('shortcut-preview'));
  assert.ok(await page.isDisabled('#saveKey'));
  await page.keyboard.press('Escape');
  await page.waitForSelector('#keyEditor',{state:'hidden',timeout:1500});
  assert.ok(await page.isVisible('#prefs'));
  await permissions(true,'denied');
  assert.ok(await page.isHidden('#grant')&&await page.isVisible('#grantMic'));
  await permissions(true,'granted');
  assert.ok(await page.isHidden('.permissionActions'));
  assert.ok(await page.isHidden('#pasteRecovery'));
  await permissions(false,'granted');
  assert.ok(await page.isVisible('#grant')&&await page.isHidden('#grantMic'));
  assert.ok(await page.isVisible('#permission'));
  assert.ok(!await page.isChecked('#keepCopy'));
  await page.click('#keepCopy');
  await page.click('#appTab');
  await page.waitForTimeout(250);await shot('app-settings');
  await page.selectOption('#appPrefs .interface','en');
  await expectText('#prefs h2','Settings');
  await expectText('#record span','Start recording');
  assert.equal(await page.evaluate(()=>saved.lang),'ru');
  await permissions(false,'ask');
  await page.click('#dictationTab');
  await equalButtons();
  await page.click('#appTab');
  await permissions(false,'granted');
  await page.selectOption('#appPrefs .interface','system');
  await expectText('#prefs h2','Настройки');
  assert.equal(await page.evaluate(()=>saved.interface),'system');
  await page.click('#tray');await page.click('#autostart');
  assert.ok(await page.isChecked('#autostart'));
  assert.ok(await page.evaluate(()=>!saved.show_tray&&saved.copy_after));
  await page.keyboard.press('Escape');
  await page.evaluate(()=>{
    window.newVersion='0.4.0';
    const time=Date.now();
    Date.now=()=>time+61000;
    window.dispatchEvent(new Event('focus'));
  });
  await page.waitForSelector('#upgrade');
  await expectText('#upgrade span','Доступно обновление Sona 0.4.0');
  await shot('update-banner');
  await page.click('#upgrade button');
  assert.ok(await page.isVisible('#appPrefs'));
  await expectText('#checkUpdate','Установить 0.4.0');
  await page.click('#checkUpdate');
  assert.ok(await page.evaluate(()=>calls.includes('install_update')));
  await page.click('#dictationTab');
  await page.click('#keepCopy');
  assert.ok(await page.evaluate(()=>!saved.copy_after));
  assert.ok(await page.isVisible('#permission'));
  await page.keyboard.press('Escape');
  assert.ok(await page.isVisible('#upgrade'));
  await page.click('#engine');
  assert.ok(await page.isVisible('#appPrefs #lang'));
  await page.selectOption('#lang','uk');
  assert.equal(await page.evaluate(()=>saved.lang),'uk');
  await expectText('#prefs h2','Настройки');
  await page.keyboard.press('Escape');
  await expectText('#language','Українська');
  await page.click('#add');
  assert.ok(await page.evaluate(()=>calls.includes('choose')));
  await page.evaluate(()=>fire('status',{phase:'failed',message:'Нет сети'}));
  await page.click('#record');
  assert.ok(await page.evaluate(()=>calls.includes('download')));
  await page.evaluate(()=>fire('status',{phase:'loading',progress:54}));
  await shot('loading');
  await page.setViewportSize({width:640,height:530});
  await load('index');await page.click('#continue');await page.waitForSelector('#record:enabled');
  await shot('small');
  await page.click('#engine');
  assert.ok(await page.locator('.languages .row').evaluateAll(nodes=>nodes.every(el=>el.scrollWidth<=el.clientWidth)));
  await shot('small-languages');
  await page.keyboard.press('Escape');
  await page.setViewportSize({width:900,height:672});
  await page.goto(new URL('../ui/index.html?linux',import.meta.url).href);
  await page.waitForSelector('#continue:enabled');
  assert.ok(await page.isVisible('#windowControls'));
  await page.click('#continue');
  await page.waitForSelector('#record:enabled');
  await page.waitForTimeout(300);
  await shot('linux');
  assert.ok(await page.isHidden('#pasteRecovery'));
  await expectText('#record kbd','CtrlAltПробел');
  await page.hover('#maximize');
  await page.click('#maximize');
  assert.equal(await page.getAttribute('#maximize','title'),'Восстановить размер');
  await page.click('#maximize');
  await page.click('#minimize');
  await page.click('#closeWindow');
  assert.deepEqual(await page.evaluate(()=>calls.slice(-4)),['toggleMaximize','toggleMaximize','minimize','close']);
  await page.click('#settings');
  await page.click('#dictationPrefs .editKey');
  await page.keyboard.press('Escape');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Ctrl+Alt+Space');
  await page.click('#dictationPrefs .editKey');
  await page.keyboard.press('Control+Shift+d');
  await page.click('#saveKey');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Ctrl+Shift+KeyD');
  await page.keyboard.press('Escape');
  await page.evaluate(()=>seed());
  await page.waitForSelector('article');
  await page.mouse.move(0,0);
  await shot('linux-history');
  await page.click('#settings');
  await page.click('#hudTab');
  await page.mouse.move(0,0);
  await page.waitForTimeout(200);
  await shot('indicator');
  assert.equal(await page.getAttribute('[data-pos=bottom]','aria-pressed'),'true');
  assert.equal(await page.getAttribute('[data-actions=always]','aria-pressed'),'true');
  assert.equal(await page.locator('[data-pos]').count(),5);
  for(const pos of ['top','left','right','cursor','bottom']){
    await page.click('[data-pos='+pos+']');
    assert.equal(await page.evaluate(()=>saved.hud_position),pos);
    assert.equal(await page.locator('#hudPreview').getAttribute('data-placement'),pos);
    if(pos==='left')await shot('indicator-left');
  }
  for(const mode of ['hidden','hover','always']){
    await page.click('[data-actions='+mode+']');
    assert.equal(await page.evaluate(()=>saved.hud_actions),mode);
    assert.equal(await page.isVisible('.previewControls i:first-child'),mode==='always');
    await page.hover('.previewControls');
    assert.equal(await page.isVisible('.previewControls i:first-child'),mode!=='hidden');
  }
  await page.goto(new URL('../ui/index.html?wayland',import.meta.url).href);
  await page.waitForSelector('#continue:enabled');
  assert.equal(await page.locator('.refreshPermissions:not([hidden])').count(),0);
  assert.match(await page.textContent('#setupHelp'),/GNOME/);
  await page.click('#continue');
  await page.click('#accessHint button');
  await page.click('#dictationPrefs .editKey');
  assert.match(await page.textContent('#editorIntro'),/GNOME/);
  await page.keyboard.press('Control+Shift+b');
  await page.click('#saveKey');
  assert.equal(await page.evaluate(()=>saved.hotkey),'Ctrl+Shift+KeyB');
  await shot('wayland-settings');
  await page.click('#allowKeyboard');
  await expectText('#allowKeyboard','Отключить вставку');
  assert.ok(await page.isHidden('#accessHint'));
  await page.click('#allowKeyboard');
  await expectText('#allowKeyboard','Включить вставку');
  await page.evaluate(()=>fire('shortcut-status',[true,'Ctrl+Space',false]));
  await page.click('#dictationPrefs .editKey');
  assert.ok(!await page.isVisible('#keyEditor'));
  await page.setViewportSize({width:360,height:140});
  await load('hud');
  await page.mouse.move(0,0);
  await page.evaluate(()=>fire('hud-layout',{edge:'bottom',actions:'always',epoch:7}));
  await page.evaluate(()=>fire('status',{phase:'starting'}));
  assert.ok(await page.isVisible('#insert')&&await page.isVisible('#copy')&&await page.isVisible('#stop'));
  assert.ok(await page.isVisible('#signal')&&await page.isHidden('#message'));
  await expectText('#seconds','00:00');
  await page.evaluate(()=>{fire('status',{phase:'recording'});fire('meter',[11,.9,'Встреча в пятницу в офисе. Пожалуйста, напомни мне взять с собой все документы. Привет, проверка записи. Давай встретимся завтра в 5 часов вечера.']);});
  await page.waitForTimeout(250);await shot('hud');
  await expectText('#seconds','00:11');
  for(const edge of ['top','left','right','bottom']){
    await page.evaluate(edge=>fire('hud-layout',{edge,actions:'always',epoch:7}),edge);
    await page.waitForTimeout(200);
    await shot('hud-'+edge);
    const pill=await page.locator('#pill').boundingBox();
    const caption=await page.locator('#caption').boundingBox();
    const {bounds}=await page.evaluate(()=>window.lastBounds);
    for(const box of [pill,caption,bounds])assert.ok(box.x>=0&&box.y>=0&&box.x+box.width<=360&&box.y+box.height<=140);
    assert.ok(Math.abs(bounds.x-pill.x)<1 && Math.abs(bounds.y-pill.y)<1);
    if(edge==='top')assert.ok(pill.y+pill.height<caption.y);
    if(edge==='bottom')assert.ok(caption.y+caption.height<pill.y);
    if(edge==='left')assert.ok(pill.x+pill.width<caption.x);
    if(edge==='right')assert.ok(caption.x+caption.width<pill.x);
  }
  for(const edge of ['top','bottom']){
    for(const cursor_dx of [-180,0,180]){
      await page.evaluate(data=>fire('hud-layout',data),{edge,cursor_dx,actions:'always',epoch:7});
      const pill=await page.locator('#pill').boundingBox();
      const {bounds}=await page.evaluate(()=>window.lastBounds);
      assert.equal(edge==='top'?pill.y:140-pill.y-pill.height,6);
      assert.ok(Math.abs(bounds.x-pill.x)<1 && Math.abs(bounds.y-pill.y)<1);
      const x=cursor_dx<0?10:cursor_dx>0?350-pill.width:180-pill.width/2;
      assert.ok(Math.abs(x-pill.x)<1);
    }
  }
  for(const action of ['history','copy','insert']){
    await page.click('[data-action='+action+']');
    assert.deepEqual(await page.evaluate(()=>window.lastStop),{epoch:7,action});
    assert.ok(await page.evaluate(()=>!document.querySelector('button:focus')));
  }
  await page.mouse.move(0,0);
  await page.evaluate(()=>fire('hud-layout',{edge:'bottom',actions:'hidden',epoch:8}));
  assert.equal(await page.locator('#signal button:visible').count(),0);
  assert.equal(await page.evaluate(()=>window.lastBounds.bounds.width),0);
  await page.evaluate(()=>{
    document.activeElement?.blur();
    fire('hud-layout',{edge:'bottom',actions:'hover',epoch:9});
  });
  // Wait for the controls themselves. Linux WebKit can substitute timer
  // fonts with different digit widths between 00:00 and 00:11.
  const waitForButtons=width=>page.waitForFunction(expected=>
    Array.from(document.querySelectorAll('#signal button')).every(b=>
      b.getBoundingClientRect().width===expected &&
      Number(getComputedStyle(b).opacity)===(expected?1:0)
    ),width,{timeout:5000});
  await waitForButtons(0);
  const compactWidth=(await page.locator('#pill').boundingBox()).width;
  await page.hover('#seconds');
  await waitForButtons(26);
  await shot('hud-stop');
  const wider=(await page.locator('#pill').boundingBox()).width;
  assert.ok(wider>=compactWidth+3*26 && wider<=360,JSON.stringify({wider,compactWidth}));
  await page.click('#stop');
  assert.deepEqual(await page.evaluate(()=>window.lastStop),{epoch:9,action:'history'});
  assert.ok(await page.evaluate(()=>!calls.includes('toggle')));
  await page.mouse.move(0,0);
  assert.ok(await page.evaluate(()=>document.querySelector('#words').clientHeight<=54 && document.querySelector('#words').scrollTop>0));
  await page.evaluate(()=>fire('status',{phase:'idle',message:'Текст скопирован · ⌘V'}));
  await page.waitForTimeout(200);await shot('copy');
  await expectText('#message.copied','Текст скопирован · ⌘V');
  assert.ok(await page.isHidden('#caption'));
  await page.evaluate(()=>fire('status',{phase:'idle',message:'Вставка отправлена'}));
  assert.equal(await page.locator('#message.copied').count(),0);
  await page.evaluate(()=>fire('status',{phase:'idle',message:'Слишком короткая запись. Попробуйте ещё раз'}));
  assert.equal(await page.locator('#message.copied').count(),0);
  await page.evaluate(()=>fire('status',{phase:'recording'}));
  assert.ok(await page.isHidden('#message'));
  await expectText('#seconds','00:00');
  assert.deepEqual(errors,[]);
  console.log('UI OK',engine.name());
} finally {await browser.close();}

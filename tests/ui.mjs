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
    const settings={lang:'ru',auto_paste:true};
    const status={phase:'idle',progress:0,message:''};
    let entries=[];
    window.fire=(evt,payload)=>listeners[evt]?.({payload});
    window.calls=[];
    window.__TAURI__={
      core:{invoke:async(cmd,args)=>{
        calls.push(cmd);
        if(cmd==='snapshot')return {settings,status,platform:'macos',dir:'/tmp/audio',shortcut:true,access:false};
        if(cmd==='entries')return entries;
        if(cmd==='access')return false;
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
  await load('index');
  await page.waitForSelector('#record:enabled',{timeout:3000});
  await page.waitForTimeout(300);
  await shot('home');
  await page.click('#record');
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
  await shot('settings');
  assert.ok(await page.isVisible('#permission'));
  await page.click('#paste');
  await page.waitForSelector('#permission',{state:'hidden'});
  await page.keyboard.press('Escape');
  await page.selectOption('#lang','uk');
  await expectText('#language','Українська');
  await page.click('#add');
  assert.ok(await page.evaluate(()=>calls.includes('choose')));
  await page.evaluate(()=>fire('status',{phase:'failed',message:'Нет сети'}));
  await page.click('#record');
  assert.ok(await page.evaluate(()=>calls.includes('download')));
  await page.evaluate(()=>fire('status',{phase:'loading',progress:54}));
  await shot('loading');
  await page.setViewportSize({width:640,height:530});
  await load('index');await page.waitForSelector('#record:enabled');
  await shot('small');
  await page.setViewportSize({width:360,height:140});
  await load('hud');
  await page.evaluate(()=>{fire('status',{phase:'recording'});fire('meter',[11,.9,'Встреча в пятницу в офисе. Пожалуйста, напомни мне взять с собой все документы. Привет, проверка записи. Давай встретимся завтра в 5 часов вечера.']);});
  await page.waitForTimeout(250);await shot('hud');
  await expectText('#seconds','00:11');
  assert.ok(await page.evaluate(()=>document.querySelector('#words').clientHeight<=54 && document.querySelector('#words').scrollTop>0));
  await page.evaluate(()=>fire('status',{phase:'idle',message:'Текст скопирован · ⌘V'}));
  await page.waitForTimeout(200);await shot('copy');
  await expectText('#message.copied','Текст скопирован · ⌘V');
  assert.ok(await page.isHidden('#caption'));
  await page.evaluate(()=>fire('status',{phase:'idle',message:'Слишком короткая запись. Попробуйте ещё раз'}));
  assert.equal(await page.locator('#message.copied').count(),0);
  await page.evaluate(()=>fire('status',{phase:'recording'}));
  assert.ok(await page.isHidden('#message'));
  await expectText('#seconds','00:00');
  assert.deepEqual(errors,[]);
  console.log('UI OK',engine.name());
} finally {await browser.close();}

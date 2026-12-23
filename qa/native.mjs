// Windows WebView2 test. Only this process's temporary profile and loopback fixtures.
import {chromium} from 'playwright-core';
import {createServer as tcp} from 'node:net';
import {createServer as http} from 'node:http';
import {mkdirSync} from 'node:fs';
import {setTimeout as delay} from 'node:timers/promises';
import {once} from 'node:events';
import assert from 'node:assert/strict';

mkdirSync('qa/artifacts',{recursive:true});
const port=Number(process.argv[2]);
assert(port>1024 && port<65536);
let browser,page;
const listen=async s=>{s.listen(0,'127.0.0.1');await once(s,'listening');return s.address().port};
let served=0,updates=0;
const peer=tcp(socket=>{
  let step=0;
  socket.on('error',()=>{});
  socket.on('data',data=>{
    if(step===0 && data[0]===5){step=1;socket.write(Buffer.from([5,0]));return}
    if(step===1 && data[0]===5){step=2;socket.write(Buffer.from([5,0,0,1,127,0,0,1,0,80]));return}
    if(step===2 && /^(GET|HEAD) /.test(data.toString('ascii'))){
      served++;
      setTimeout(()=>socket.end('HTTP/1.1 204 No Content\r\nContent-Length: 0\r\nConnection: close\r\n\r\n'),28);
      return;
    }
    socket.destroy();
  })
});
const socks=await listen(peer);
const subscription=http((req,res)=>{
  updates++;
  res.writeHead(200,{'Content-Type':'text/plain','Profile-Title':'Chuma QA','Subscription-Userinfo':'upload=1048576; download=5242880; total=16777216; expire=2113063200'});
  res.end('socks5://127.0.0.1:'+socks+'#Loopback%20QA');
});
const sub=await listen(subscription);
const local=tcp();const clientPort=await listen(local);local.close();
try{
  let endpoint;
  for(let n=0;n<80;n++){
    try {const response=await fetch('http://127.0.0.1:'+port+'/json/version');if(response.ok){endpoint=await response.json();break}}catch{}
    await delay(200);
  }
  assert(endpoint?.webSocketDebuggerUrl,'test WebView2 endpoint did not become ready');
  // Playwright otherwise overrides the Windows reduced-motion preference.
  browser=await chromium.connectOverCDP(endpoint.webSocketDebuggerUrl,{noDefaults:true});
  const errors=[];
  for(let n=0;n<60;n++){
    page=browser.contexts().flatMap(c=>c.pages()).find(p=>/^https?:\/\/tauri\.localhost\//.test(p.url()));
    if(page)break;
    await delay(100);
  }
  assert(page,'Could not find Chuma WebView2 page');
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error')errors.push(m.text().slice(0,200))});
  page.setDefaultTimeout(11000);
  const btn=(name,root=page)=>root.getByRole('button',{name,exact:true});
  const nav=name=>btn(name,page.locator('.dock nav')).click();
  const shot=async label=>{await page.waitForTimeout(300);await page.screenshot({path:'qa/artifacts/native-'+label+'.png'})};
  await page.waitForSelector('.welcome');
  // Keep the host's actual WebView2 media preference for this probe.
  const motion = await page.evaluate(() => ({
    reduced: matchMedia('(prefers-reduced-motion: reduce)').matches,
    disabled: document.querySelector('.shell').classList.contains('no-motion'),
    duration: getComputedStyle(document.querySelector('.nav-highlight')).transitionDuration
  }));
  console.log('WebView2 motion on startup', motion);
  assert.equal(motion.disabled,false);
  assert(parseFloat(motion.duration)>0);
  const nativeLanguage=()=>page.evaluate(()=>window.__TAURI__.core.invoke('ui_language'));
  if(await nativeLanguage()==='ru')await btn('Switch to English').click();
  await page.waitForSelector('html[lang="en"] .welcome');
  assert.equal(await nativeLanguage(),'en');
  await shot('welcome-en');
  const toggle=page.getByRole('switch',{name:'Smooth transitions'});
  for(const enabled of [false,true]){
    await nav('Settings');
    assert.equal(await toggle.getAttribute('aria-checked'),String(!enabled));
    if(!enabled)await shot('motion-on');
    await toggle.click();
    await page.waitForFunction(async expected=>{
      const state=JSON.parse(await window.chumaInvoke(JSON.stringify({Poll:{revision:0}})));
      return state.State.snapshot.settings.motion===expected;
    },enabled);
    await page.reload();
    await page.waitForSelector('.welcome');
    assert.equal(await page.evaluate(()=>matchMedia('(prefers-reduced-motion: reduce)').matches),motion.reduced);
    assert.equal(await page.locator('.nav-highlight').evaluate(el=>parseFloat(getComputedStyle(el).transitionDuration)>0),enabled);
  }
  console.log('Both motion settings persisted after reload independent of Windows.');
  await page.evaluate(()=>{
    window.observedMotion=new Set();
    document.addEventListener('transitionrun',e=>{
      if(e.propertyName==='clip-path')window.observedMotion.add(e.target.className);
    });
  });
  await nav('Settings');
  // Exercise native icon changes on the same live WebView, including a return to a previous color.
  const options=page.locator('.app-icon-option');
  for (const [index,name] of [[3,'Ivory'],[0,'Ruby'],[5,'Sapphire'],[3,'Ivory'],[4,'Onyx']]) {
    await options.nth(index).click();
    await page.waitForFunction(async choice=>{
      const state=JSON.parse(await window.chumaInvoke(JSON.stringify({Poll:{revision:0}})));
      return state.State.snapshot.settings.app_icon===choice && document.querySelector('#app-icon').getAttribute('href')==='img/app-icons/'+choice.toLowerCase()+'.png';
    },name);
  }
  await btn('Connection',page.locator('.page-tabs')).click();
  await page.waitForFunction(()=>window.observedMotion.has('nav-highlight') && window.observedMotion.has('tab-highlight'));
  console.log('WebView2 played both navigation and settings transitions.');
  await btn('Check TUN').click();
  await page.locator('.tun-result').filter({hasText:'The core accepted the TUN configuration.'}).waitFor();
  await page.locator('#ui-language').selectOption('ru');
  await page.waitForSelector('html[lang="ru"] .settings');
  assert.equal(await nativeLanguage(),'ru');
  await nav('Подключение');
  await shot('welcome');
  assert.equal(await page.locator('.dock .nav').count(),5);
  assert.equal(await page.locator('.mode-select').count(),0);
  assert.equal(await page.locator('#quick-url').getAttribute('type'),'text');
  await nav('Маршруты');
  await btn('Приложения').click();
  // Check real enumeration and selection without exporting application names.
  const programs=page.locator('.app-choices .app-choice');
  await programs.first().waitFor();
  assert(await programs.evaluateAll(els=>els.every(el=>/^([^\\/]+)\.exe$/i.test(el.innerText.trim()))));
  await page.waitForFunction(()=>[...document.querySelectorAll('.app-choice .program-icon')].some(img=>img.naturalWidth===32));
  const telegram=btn('Telegram.exe');
  if(await telegram.count()){
    const search=page.getByLabel('Поиск приложений',{exact:true});
    await search.fill('Telegram.exe');
    await telegram.locator('.program-icon').waitFor();
    // A snapshot may show this one known example, never the user's app list.
    if(await programs.count()===1 && await telegram.isVisible()){
      await page.getByRole('dialog').screenshot({path:'qa/artifacts/telegram-picker.png',animations:'disabled'});
    }
    await search.press('Enter');
    await btn('Убрать Telegram.exe').locator('.program-icon').waitFor();
    console.log('Telegram.exe selected by name with its actual Windows icon.');
  }else{
    await programs.first().click();
  }
  await page.locator('.app-chips .filter-chip').waitFor();
  await page.keyboard.press('Escape');
  await nav('Настройки');
  await btn('Подключение',page.locator('.page-tabs')).click();
  await page.getByLabel('Локальный порт',{exact:true}).fill(String(clientPort));
  await page.getByLabel('Локальный порт',{exact:true}).press('Enter');
  await btn('Проверить TUN').click();
  await page.locator('.tun-result').filter({hasText:'Ядро приняло конфигурацию TUN'}).waitFor();
  await shot('tun-check');
  await btn('Дополнительно',page.locator('.page-tabs')).click();
  await page.getByLabel('Адрес проверки',{exact:true}).fill('http://192.0.2.1/check');
  await page.getByLabel('Адрес проверки',{exact:true}).blur();
  await page.waitForFunction(async port=>{
    const {settings}=JSON.parse(await window.chumaInvoke(JSON.stringify({Poll:{revision:0}}))).State.snapshot;
    return settings.port===port && settings.test_url==='http://192.0.2.1/check';
  },clientPort);
  await nav('Подключение');
  await page.locator('#quick-url').fill('http://127.0.0.1:'+sub+'/subscription');
  assert.equal(await page.locator('.welcome .mode-select').count(),0);
  await btn('Добавить').click();
  await page.locator('.preview-box').waitFor();
  assert.equal(updates,1);
  await btn('Сохранить',page.locator('dialog')).click();
  await page.getByText('Loopback QA').first().waitFor();
  await btn('Источники').click();
  await page.locator('.quota').waitFor();
  await btn('Обновить все').click();
  await page.getByText(/Обновлено подписок/).waitFor();
  assert.equal(updates,2);
  await shot('subscription');
  await page.keyboard.press('Escape');
  await nav('Подключение');
  assert.deepEqual(await page.locator('.hero .mode-select option').allTextContents(),['Системный прокси','VPN · TUN']);
  // This fixture must never touch Windows proxy settings or create a tunnel.
  // Local remains available only through the internal API and CLI.
  const isolated=await page.evaluate(async()=>{
    const send=async request=>JSON.parse(await window.chumaInvoke(JSON.stringify(request)));
    const state=async()=> (await send({Poll:{revision:0}})).State.snapshot;
    const {settings}=await state();
    await send({Configure:{...settings,mode:'Local'}});
    return (await state()).settings.mode;
  });
  assert.equal(isolated,'Local');
  await page.locator('.hero .mode-select').waitFor({state:'hidden'});
  await btn('Подключить').click();
  await page.locator('.status.verified').waitFor();
  assert(+(await page.locator('.hero-info').innerText()).includes(clientPort));
  assert(serveCount()>0);
  await shot('connected');
  await nav('Трафик');
  await page.waitForTimeout(1350);
  await shot('traffic');
  await nav('Настройки');
  await page.locator('#ui-language').selectOption('en');
  await page.waitForSelector('html[lang="en"] .settings');
  await nav('Traffic');
  await page.getByText('Session time',{exact:true}).waitFor();
  assert.equal(await nativeLanguage(),'en');
  await shot('traffic-en');
  await nav('Settings');
  await page.locator('#ui-language').selectOption('ru');
  await page.waitForSelector('html[lang="ru"] .settings');
  assert.equal(await nativeLanguage(),'ru');
  await nav('Подключение');
  await btn('Отключить').click();
  await page.locator('.status').filter({hasText:'Не подключено'}).waitFor();
  const proof=tcp();proof.listen(clientPort,'127.0.0.1');await once(proof,'listening');proof.close();
  assert.deepEqual(errors,[]);
  console.log('English and Russian switching, Windows app picker, TUN preflight, native import, refresh, settings, SOCKS peer, URL, traffic and clean disconnect passed.');
  await btn('Закрыть').click({noWaitAfter:true}).catch(()=>{});
}catch(e){
  if(page && !(await page.locator('.app-picker').count().catch(()=>1))){console.error((await page.locator('body').innerText().catch(()=>'' )).slice(-600));await page.screenshot({path:'qa/artifacts/native-failed.png'}).catch(()=>{})}
  throw e;
}finally{
  await browser?.close().catch(()=>{});
  peer.close();
  subscription.close();
  subscription.closeAllConnections();
}
function serveCount(){return served}

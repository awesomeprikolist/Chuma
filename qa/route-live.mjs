// Real Rust connection lifecycle and a local-only VLESS endpoint. The fixture
// sends no Internet traffic. The loopback protocol test checks actual data flow.
import {setup} from './harness.mjs';
import {createServer} from 'node:net';
import {once} from 'node:events';
import assert from 'node:assert/strict';
const {page,ipc,nav,shot,finish}=await setup();
const peer=createServer(socket=>socket.destroy());
const button=(name,root=page)=>root.getByRole('button',{name,exact:true});
const state=async()=> (await ipc({Poll:{revision:0}})).State;
const local=async s=>{s.listen(0,'127.0.0.1');await once(s,'listening');return s.address().port};
try{
  const serverPort=await local(peer);
  const reservation=createServer(), localPort=await local(reservation);
  reservation.close();await once(reservation,'close');
  await page.waitForSelector('.welcome');
  const {settings}= (await state()).snapshot;
  await ipc({Configure:{...settings,mode:'Local',port:localPort,verify_connection:false,dns:'System',test_url:'http://127.0.0.1:'+serverPort+'/test'}});
  await page.locator('#quick-url').fill('vless://00000000-0000-4000-8000-000000000022@127.0.0.1:'+serverPort+'?security=none&type=tcp#Local');
  await button('Добавить').click();
  await button('Подключить').click();
  await button('Отключить').waitFor();
  const original=await state();
  const id=original.live.server;
  assert.equal(original.live.phase,'Ready');
  assert.equal(original.snapshot.servers[0].protocol,'VLESS');
  await nav('Маршруты');
  const choices=page.locator('.route-profile');
  const switchMode=async(label,mode,count)=>{
    await choices.selectOption({label});
    await page.waitForFunction(mode=>document.querySelector('.route-profile:enabled')?.value===mode+':default',mode.toLowerCase());
    assert.equal(await page.getByRole('dialog').count(),0);
    assert.equal(await page.locator('.page-head .button,.dock .changed').count(),0);
    const s=await state();
    assert.equal(s.live.phase,'Ready');
    assert.equal(s.live.server,id);
    assert.equal(s.snapshot.routing.profiles[0].fallback,mode);
    assert.equal(s.snapshot.routing.profiles[0].rules.length,count);
    assert.equal(s.snapshot.events.filter(e=>e.text.includes('Запуск подключения')).length,
      original.snapshot.events.filter(e=>e.text.includes('Запуск подключения')).length,
      'switching started another VPN session');
  };
  await switchMode('Напрямую','Direct',0);
  await button('IP-адреса').click();
  const dialog=page.getByRole('dialog');
  await dialog.locator('textarea').fill('192.0.2.0/24');
  await button('Добавить',dialog).click();
  await dialog.waitFor({state:'hidden'});
  const apply=button('Применить и переподключить');
  await apply.waitFor();
  await shot('routing-live');
  await shot('routing-live-small',740,560);
  await shot('routing-live-phone',390,844);
  await page.setViewportSize({width:1180,height:780});
  assert.equal((await state()).snapshot.routing.profiles[0].rules.length,0,'a draft must not break an existing session');
  const verify=async(mode,count)=>{
    await apply.click();
    await page.getByText('Маршруты применены. Подключение возобновлено.',{exact:true}).waitFor({timeout:18000});
    const s=await state();
    assert.equal(s.live.phase,'Ready');
    assert.equal(s.live.server,id);
    assert.equal(s.snapshot.routing.profiles[0].fallback,mode);
    assert.equal(s.snapshot.routing.profiles[0].rules.length,count);
    await button('Скрыть').click();
    await apply.waitFor({state:'hidden'});
  };
  await verify('Direct',1);
  original.snapshot.events=(await state()).snapshot.events;
  await switchMode('Через прокси','Proxy',0);
  await switchMode('Напрямую','Direct',1);
  await shot('routing-live-switch');
  // A different profile requires consent to reconnect. Its bundled rule sets
  // must load offline without losing either list from the original profile.
  await choices.selectOption({label:'Bypass Russia'});
  await apply.waitFor();
  assert.equal((await state()).snapshot.routing.selected,'default');
  await verify('Direct',1);
  assert.equal((await state()).snapshot.routing.selected,'chuma:bypass-russia');
  await choices.selectOption({label:'Напрямую'});
  await verify('Direct',1);
  assert.equal((await state()).snapshot.routing.selected,'default');
  // The download is a test double. The VLESS connection is real and local.
  await page.evaluate(()=>{
    const api=window.__TAURI__.core, invoke=api.invoke;
    window.__requestedInstalls=[];
    api.Channel=class {onmessage=null;};
    api.invoke=(op,args)=>{
      if(op==='check_app_update')return Promise.resolve('1.2.3');
      if(op==='install_app_update'){
        window.__requestedInstalls.push([args.version,args.disconnectServer]);
        return Promise.reject('Не удалось загрузить обновление или подтвердить его подпись. Установка отменена.');
      }
      return invoke(op,args);
    };
  });
  await nav('Настройки');
  await button('Проверить обновления').click();
  await dialog.getByText('Доступна Chuma Connect 1.2.3').waitFor();
  await dialog.getByText(/После проверки подписи/).waitFor();
  await button('Позже',dialog).click();
  assert.deepEqual(await page.evaluate(()=>window.__requestedInstalls),[]);
  assert.equal((await state()).live.server,id);
  await page.locator('#ui-language').selectOption('en');
  await button('Update',page.locator('.app-release')).click();
  await dialog.getByText(/Once the signature is verified/).waitFor();
  await shot('update-connected-en');
  await shot('update-connected-en-small',320,640);
  await page.setViewportSize({width:1180,height:780});
  await button('Disconnect and update',dialog).click();
  await dialog.getByRole('alert').getByText(/verify its signature/).waitFor();
  assert.deepEqual(await page.evaluate(()=>window.__requestedInstalls),[['1.2.3',id]]);
  assert.equal((await state()).live.server,id,'failed verification must preserve the VPN');
  await button('Later',dialog).click();
  await page.locator('#ui-language').selectOption('ru');
  await nav('Подключение');
  await button('Отключить').click();
  await button('Подключить').waitFor();
  const check=createServer();
  check.listen(localPort,'127.0.0.1');await once(check,'listening');check.close();
  console.log('Live VLESS route changes verified with the same server and independent rule lists');
}finally{
  peer.close();
  await finish();
}

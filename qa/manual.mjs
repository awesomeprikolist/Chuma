// Typed editor round-trip. No requests to the synthetic remote host.
import {setup} from './harness.mjs';
import assert from 'node:assert/strict';
const {page,ipc,shot,finish}=await setup();
const dialog=page.getByRole('dialog');
const btn=name=>dialog.getByRole('button',{name,exact:true});
const field=name=>dialog.getByLabel(name,{exact:true});
try{
  await page.waitForSelector('.welcome');
  for(const [index,transport] of ['tcp','ws','grpc'].entries()){
    await page.keyboard.press('Control+i');
    await dialog.waitFor();
    assert.equal(await field('Ссылка на подписку').getAttribute('type'),'text');
    await btn('Вручную').click();
    await field('Протокол').selectOption('vless');
    await field('Сервер').fill('server.example.org');
    await field('UUID').fill('590342f1-50e1-48f6-8a33-62bed77240b6');
    await field('Транспорт').selectOption(transport);
    await field('Имя сервера TLS (SNI)').fill('example.org');
    if(transport==='tcp'){
      await field('Защита соединения').selectOption('reality');
      await field('Публичный ключ REALITY').fill(Buffer.alloc(32,34).toString('base64url'));
      await field('Short ID').fill('aa32');
      await dialog.getByRole('switch',{name:'XTLS Vision'}).click();
      await shot('manual');
    }else if(transport==='ws'){
      await field('Путь').fill('/endpoint');
      await field('Заголовок Host').fill('cdn.example.org');
    }else{
      await field('Имя службы gRPC').fill('/service');
    }
    await btn('Проверить').click();
    await dialog.locator('.preview-box').waitFor();
    await field('Название группы').fill('Testing '+transport);
    await btn('Сохранить').click();
    await page.locator('.server-row').nth(index).waitFor();
    const snapshot=(await ipc({Poll:{revision:0}})).State.snapshot;
    const id=snapshot.servers[index].id;
    const raw=JSON.parse((await ipc({Export:{id,kind:'Json'}})).Text);
    assert.equal(raw.type,'vless');
    assert.equal(raw.tls.server_name,'example.org');
    if(transport==='tcp'){
      assert.equal(raw.tls.reality.short_id,'aa32');
      assert.equal(raw.flow,'xtls-rprx-vision');
    }else if(transport==='ws'){
      assert.equal(raw.transport.path,'/endpoint');
      assert.equal(raw.transport.headers.Host,'cdn.example.org');
    }else{
      assert.equal(raw.transport.service_name,'service');
    }
  }
  console.log('VLESS typed setup, REALITY, SNI, Vision, WebSocket and gRPC export passed');
}catch(e){
  console.error((await page.locator('body').innerText()).slice(-660));
  throw e;
}finally{await finish();}

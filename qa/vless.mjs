// Real WASM and Rust parsing, with synthetic clipboard data and no machine clipboard access.
import {setup} from './harness.mjs';
import assert from 'node:assert/strict';
const {page,ipc,finish}=await setup();
const dialog=page.getByRole('dialog');
const btn=(name,root=page)=>root.getByRole('button',{name,exact:true});
const state=async()=> (await ipc({Poll:{revision:0}})).State.snapshot;
const share=(n,city)=>'vless://00000000-0000-4000-8000-00000000000'+n+'@vpn'+n+'.example.org:443?security=tls&type=ws&path=%2Fedge#'+encodeURIComponent(city);
const first=share(1,'Москва');
const second=share(2,'Прага');
const third=share(3,'Париж');
const fourth=share(4,'Киото');
const clipboard=async value=>page.evaluate(value=>Object.defineProperty(navigator,'clipboard',{value:{readText:async()=>value},configurable:true}),value);
const paste=async value=>page.evaluate(value=>{
  const clipboardData=new DataTransfer();
  clipboardData.setData('text/plain',value);
  return window.dispatchEvent(new ClipboardEvent('paste',{bubbles:true,cancelable:true,clipboardData}));
},value);
try{
  const url=page.locator('#quick-url');
  await url.waitFor();
  await url.fill(first);
  assert.equal(await page.locator('.frontispiece select').count(),0);
  assert.equal(await page.locator('.frontispiece').getByText('Режим',{exact:true}).count(),0);
  assert.equal((await state()).servers.length,0);
  await url.focus();
  assert.equal(await paste(first+'\r\n'+second),false);
  await dialog.locator('textarea').waitFor();
  assert.equal(await dialog.locator('textarea').inputValue(),first+'\n'+second);
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  await clipboard('\uFEFF<'+first+'>\u00a0');
  await btn('Из буфера обмена').click();
  await page.locator('.server-row').first().waitFor();
  assert.equal(await dialog.count(),0);
  let snapshot=await state();
  assert.equal(snapshot.servers.length,1);
  assert.equal(snapshot.servers[0].name,'Москва');
  assert.equal(snapshot.servers[0].protocol,'VLESS');
  assert.equal(snapshot.sources[0].host,null);
  assert.equal(snapshot.selected,snapshot.servers[0].id);
  assert.deepEqual(await page.locator('.hero .mode-select option').allTextContents(),['Системный прокси','VPN · TUN']);
  assert.equal(await page.locator('.hero .connect-btn').innerText(),'Подключить');
  await clipboard(second+'\n'+third);
  await btn('Вставить',page.locator('.tools')).click();
  await page.locator('.server-row').nth(2).waitFor();
  assert.equal(await dialog.count(),0);
  assert.equal((await state()).servers.length,3);
  await page.evaluate(()=>document.activeElement?.blur());
  assert.equal(await paste(fourth),false);
  await page.locator('.server-row').nth(3).waitFor();
  assert.equal(await dialog.count(),0);
  await page.keyboard.press('Control+i');
  await dialog.locator('#subscription-url').fill(share(5,'Вена'));
  await btn('Проверить',dialog).click();
  await dialog.locator('.preview-box').filter({hasText:'VLESS'}).waitFor();
  await btn('Сохранить',dialog).click();
  await page.locator('.server-row').nth(4).waitFor();
  await clipboard(share(6,'Мадрид')+'\nvless://invalid@bad.example.org');
  await btn('Вставить',page.locator('.tools')).click();
  await dialog.locator('.preview-box').filter({hasText:'Пропущено'}).waitFor();
  assert.equal((await state()).servers.length,5,'incomplete subscription was saved without review');
  await page.keyboard.press('Escape');
  await dialog.waitFor({state:'hidden'});
  console.log('VLESS links, local import in URL field, multiple lines, clipboard and partial preview passed');
}finally{await finish()}

const direct=await setup();
try{
  await direct.page.locator('#quick-url').fill(first);
  await direct.page.getByRole('button',{name:'Добавить',exact:true}).click();
  await direct.page.locator('.server-row').first().waitFor();
  assert.equal(await direct.page.getByRole('dialog').count(),0);
  assert.equal((await direct.ipc({Poll:{revision:0}})).State.snapshot.servers[0].protocol,'VLESS');
  console.log('First-run Add imported a raw VLESS link directly');
}finally{await direct.finish()}

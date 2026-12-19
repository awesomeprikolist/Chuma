// No network, update download or process launch. Native signature checks have a separate test.
import assert from 'node:assert/strict';
import {setup} from './harness.mjs';
const {page,nav,shot,finish}=await setup();
const btn=(name,parent=page)=>parent.getByRole('button',{name,exact:true});
const modal=page.getByRole('dialog');
try {
  await page.waitForSelector('.welcome');
  await page.evaluate(()=>{
    const api=window.__TAURI__.core;
    const invoke=api.invoke;
    window.__checks=0;
    window.__installs=0;
    api.Channel=class {onmessage=null;};
    api.invoke=async(op,args)=>{
      if(op==='check_app_update'){
        window.__checks++;
        if(window.__checks===1)return null;
        if(window.__checks===2)throw 'Недоступен GitHub';
        return '1.2.3';
      }
      if(op==='install_app_update'){
        if(args.version!=='1.2.3')throw new Error('version mismatch');
        window.__installs++;
        args.progress.onmessage(43);
        await new Promise(resolve=>window.__releaseDownload=resolve);
        throw 'Подпись не подтверждена.';
      }
      return invoke(op,args);
    };
  });
  await nav('Настройки');
  await btn('Проверить обновления').click();
  await page.getByText('Установлена последняя версия.').waitFor();
  await btn('Проверить обновления').click();
  await page.getByText('Недоступен GitHub').waitFor();
  await btn('Проверить обновления').click();
  await page.getByText('Доступна версия 1.2.3.').waitFor();
  await btn('Обновить').click();
  await btn('Позже',modal).click();
  assert.equal(await page.evaluate(()=>window.__installs),0);
  await page.getByRole('switch',{name:'Скрывать адреса'}).click();
  await btn('Обновить').click();
  assert(await btn('Установить и перезапустить',modal).isDisabled());
  await page.keyboard.press('Escape');
  await btn('Отменить',page.locator('.page-head')).click();
  await btn('Обновить').click();
  await shot('update-preview');
  await shot('update-small',320,640);
  await page.setViewportSize({width:1180,height:780});
  await btn('Установить и перезапустить',modal).click();
  await page.getByText('Загрузка · 43%').waitFor();
  await shot('update-progress');
  assert(await btn('Установить и перезапустить',modal).isDisabled());
  await page.evaluate(()=>window.__releaseDownload());
  await modal.getByRole('alert').getByText('Подпись не подтверждена.').waitFor();
  await btn('Позже',modal).click();
  assert.equal(await page.evaluate(()=>window.__installs),1);
  // A fresh start checks automatically without forcing a dialog or installation.
  await page.addInitScript(()=>{
    window.__autoCheck=0;
    window.addEventListener('load',()=>{
      const api=window.__TAURI__.core, invoke=api.invoke;
      api.invoke=async(op,args)=>{
        if(op==='check_app_update'){window.__autoCheck++;return '1.2.4'}
        return invoke(op,args);
      };
    });
  });
  await page.reload();
  await page.waitForFunction(()=>window.__autoCheck===1,null,{timeout:16000});
  await page.locator('.dock [title="Доступно обновление"]').waitFor();
  assert.equal(await modal.count(),0);
  await nav('Настройки');
  await page.getByText('Доступна версия 1.2.4.').waitFor();
  console.log('Update check, retries, confirmation, progress, failure, draft guard and automatic discovery passed.');
}finally{await finish();}

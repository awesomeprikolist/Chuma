// No network, update download or process launch. Native signature checks have a separate test.
import assert from 'node:assert/strict';
import {setup} from './harness.mjs';
const {page,nav,shot,finish}=await setup();
const btn=(name,parent=page)=>parent.getByRole('button',{name,exact:true});
const modal=page.getByRole('dialog');
const row=page.locator('.app-release');
async function bottomPosition(){
  return row.evaluate(el=>{
    const view=document.querySelector('#workspace');
    const rect=el.getBoundingClientRect(),bounds=view.getBoundingClientRect();
    return {top:Math.round(rect.top),scroll:view.scrollTop,visible:rect.top>=bounds.top-1&&rect.bottom<=bounds.bottom+1};
  });
}
async function checkAtBottom(label){
  await page.locator('#workspace').evaluate(view=>view.scrollTop=view.scrollHeight);
  const before=await bottomPosition();
  assert(before.visible && before.scroll>0,'the check must start at the bottom of a scrolled page');
  await btn(label,row).click();
  return before;
}
async function checkReturnPosition(before,label){
  await modal.waitFor({state:'hidden'});
  const after=await bottomPosition();
  assert(after.visible,'the available update must remain in view after dismissal');
  assert(Math.abs(before.scroll-after.scroll)<=1 && Math.abs(before.top-after.top)<=1,'update row moved');
  assert(await btn(label,row).evaluate(el=>el===document.activeElement),'return focus to the update button');
  assert.equal(await row.count(),1);
}
try {
  await page.waitForSelector('.welcome');
  // Let the startup request finish before scripting the manual checks.
  await nav('Настройки');
  await page.getByText('Установлена последняя версия.').waitFor();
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
        if(args.version!=='1.2.3'||args.disconnectServer!=null)throw new Error('version mismatch');
        window.__installs++;
        args.progress.onmessage(43);
        await new Promise(resolve=>window.__releaseDownload=resolve);
        throw 'Подпись не подтверждена.';
      }
      return invoke(op,args);
    };
  });
  await btn('Проверить обновления').click();
  await page.getByText('Установлена последняя версия.').waitFor();
  await btn('Проверить обновления').click();
  await page.getByText('Недоступен GitHub').waitFor();
  const before=await checkAtBottom('Проверить обновления');
  await modal.getByText('Доступна Chuma 1.2.3').waitFor();
  assert(await btn('Обновить сейчас',modal).isEnabled());
  await shot('update-manual');
  await btn('Позже',modal).click();
  await checkReturnPosition(before,'Обновить');
  await shot('update-later');
  assert.equal(await page.evaluate(()=>window.__installs),0);
  await page.getByRole('switch',{name:'Скрывать адреса'}).click();
  await btn('Обновить').click();
  assert(await btn('Обновить сейчас',modal).isDisabled());
  await page.keyboard.press('Escape');
  await btn('Отменить',page.locator('.page-head')).click();
  await btn('Обновить').click();
  await shot('update-preview');
  await shot('update-small',320,640);
  await page.setViewportSize({width:1180,height:780});
  await btn('Обновить сейчас',modal).click();
  await page.getByText('Загрузка · 43%').waitFor();
  await shot('update-progress');
  assert(await btn('Обновить сейчас',modal).isDisabled());
  await page.evaluate(()=>window.__releaseDownload());
  await modal.getByRole('alert').getByText('Подпись не подтверждена.').waitFor();
  await btn('Позже',modal).click();
  assert.equal(await page.evaluate(()=>window.__installs),1);
  // A manual check must show the result even when a draft prevents installation.
  await page.reload();
  await nav('Настройки');
  await page.getByText('Установлена последняя версия.').waitFor();
  await page.locator('#ui-language').selectOption('en');
  await page.locator('html[lang="en"]').waitFor();
  const mask=page.getByRole('switch',{name:'Hide addresses'});
  await mask.click();
  const draft=await mask.getAttribute('aria-checked');
  await page.evaluate(()=>{
    window.__installs=0;
    window.chumaCheckUpdate=async()=>'1.2.4';
    window.chumaInstallUpdate=async()=>{window.__installs++;throw 'Unexpected download'};
  });
  const draftPosition=await checkAtBottom('Check for updates');
  await modal.getByRole('heading',{name:'Chuma 1.2.4 is available'}).waitFor();
  await modal.getByText('Save or discard your changes before installing.').waitFor();
  assert(await btn('Update now',modal).isDisabled());
  await shot('update-manual-draft-en');
  await page.keyboard.press('Escape');
  await checkReturnPosition(draftPosition,'Update');
  assert.equal(await mask.getAttribute('aria-checked'),draft);
  await btn('Cancel',page.locator('.page-head')).click();
  await btn('Update',row).click();
  assert(await btn('Update now',modal).isEnabled());
  await btn('Later',modal).click();
  assert.equal(await page.evaluate(()=>window.__installs),0);
  await page.locator('#ui-language').selectOption('ru');
  await page.locator('html[lang="ru"]').waitFor();
  // Drive the periodic check without advancing the clock for other timers.
  // Never reach a real updater, even if a bug attempted an unsolicited install.
  await page.addInitScript(()=>{
    window.__autoCheck=0;
    window.__version='1.2.4';
    window.__installs=0;
    const interval=window.setInterval.bind(window);
    window.setInterval=(callback,ms,...rest)=>{
      if(ms===30*60*1000)window.__periodic=()=>callback(...rest);
      return interval(callback,ms,...rest);
    };
    window.addEventListener('load',()=>{
      const api=window.__TAURI__.core, invoke=api.invoke;
      api.Channel=class {onmessage=null;};
      api.invoke=async(op,args)=>{
        if(op==='check_app_update'){window.__autoCheck++;return window.__version}
        if(op==='install_app_update'){window.__installs++;throw 'Unexpected installation'}
        return invoke(op,args);
      };
    });
  });
  await page.reload();
  await page.waitForSelector('.welcome');
  const offer=async title=>{
    await modal.getByRole('heading',{name:title,exact:true}).waitFor();
    assert.equal(await page.evaluate(()=>window.__installs),0);
  };
  await offer('Доступна Chuma 1.2.4');
  assert(await btn('Обновить сейчас',modal).isEnabled(),'must work without opening Settings first');
  assert(await btn('Позже',modal).evaluate(el=>document.activeElement===el),'safe initial focus');
  await shot('update-startup');
  await btn('Позже',modal).click();
  await page.locator('.dock [title="Доступно обновление"]').waitFor();
  await page.evaluate(()=>window.__periodic());
  await page.waitForFunction(()=>window.__autoCheck===2);
  await page.waitForTimeout(1150);
  assert.equal(await modal.count(),0,'Later must silence this version for the rest of the session');
  await nav('Настройки');
  await page.getByText('Доступна версия 1.2.4.').waitFor();
  await page.locator('#ui-language').selectOption('en');
  await page.locator('html[lang="en"]').waitFor();
  await nav('Connection');
  await page.keyboard.press('Control+i');
  await modal.getByText('New source',{exact:true}).waitFor();
  await page.evaluate(()=>{window.__version='1.2.5';window.__periodic()});
  await page.waitForFunction(()=>window.__autoCheck===3);
  await page.waitForTimeout(1100);
  assert(await modal.getByText('New source',{exact:true}).isVisible(),'import still open');
  await page.keyboard.press('Escape');
  await offer('Chuma 1.2.5 is available');
  assert(await btn('Update now',modal).isEnabled());
  await shot('update-en');
  await shot('update-en-small',320,640);
  await page.setViewportSize({width:1180,height:780});
  await page.keyboard.press('Escape');
  const field=page.locator('#quick-url');
  await field.fill('https://example.org/draft');
  await page.evaluate(()=>{window.__version='1.2.6';window.__periodic()});
  await page.waitForFunction(()=>window.__autoCheck===4);
  await page.waitForTimeout(1150);
  assert.equal(await modal.count(),0,'never interrupt an import draft');
  assert.equal(await field.inputValue(),'https://example.org/draft');
  await field.fill('');
  await offer('Chuma 1.2.6 is available');
  await btn('Later',modal).click();
  await nav('Settings');
  await page.getByRole('switch',{name:'Hide addresses'}).click();
  await page.evaluate(()=>{window.__version='1.2.7';window.__periodic()});
  await page.getByText('Version 1.2.7 is available.').waitFor();
  await page.waitForTimeout(1150);
  assert.equal(await modal.count(),0,'never restart over a draft');
  await btn('Cancel',page.locator('.page-head')).click();
  await offer('Chuma 1.2.7 is available');
  await btn('Later',modal).click();
  assert.equal(await page.evaluate(()=>window.__installs),0);
  console.log('Manual and background prompts in RU/EN, scroll position, focus, repeat suppression, drafts, retries, progress and explicit consent passed.');
}finally{await finish();}

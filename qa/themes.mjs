// Real WASM + isolated Rust store. Change themes without clicking Save.
import assert from 'node:assert/strict';
import {setup} from './harness.mjs';
const {page,nav,ipc,shot,seed,finish}=await setup();
const btn=(name,parent=page)=>parent.getByRole('button',{name,exact:true});
const state=async()=> (await ipc({Poll:{revision:0}})).State.snapshot;
const expectTheme=async(kind,light=false)=>{
  await page.locator('.shell.'+kind).waitFor();
  const actual=await page.evaluate(()=>{
    const css=node=>getComputedStyle(node);
    const root=css(document.querySelector('.shell'));
    const selectors='.titlebar,.welcome,.frontispiece,.hero,.dock,.body,dialog[open],.surface,.mode-select,select,option,.toast';
    return [...document.querySelectorAll(selectors)].map(el=>{
      const style=css(el);
      return [el.nodeName,style.colorScheme,style.getPropertyValue('--bg')===root.getPropertyValue('--bg'),style.getPropertyValue('--surface')===root.getPropertyValue('--surface')];
    });
  });
  assert(actual.length>2);
  assert(actual.every(([,scheme,bg,surface])=>scheme===(light?'light':'dark')&&bg&&surface),JSON.stringify(actual.slice(0,14)));
};
const choose=async(title,className,mode)=>{
  await nav('Настройки');
  await btn(title).click();
  await expectTheme(className,className==='light');
  assert.equal((await state()).settings.theme,mode);
  assert.equal(await btn('Отменить',page.locator('.page-head')).count(),0);
  assert.equal(await btn('Сохранить',page.locator('.page-head')).count(),0);
  await nav('Подключение');
  await expectTheme(className,className==='light');
};
try{
  await page.waitForSelector('.welcome');
  await choose('Светлая','light','Light');
  await shot('welcome-light');
  await shot('welcome-light-small',740,560);
  await page.setViewportSize({width:1180,height:780});
  await choose('Бордовая','wine','Wine');
  await shot('welcome-wine');
  await seed();
  for(const [title,slug,saved] of [['Светлая','light','Light'],['Бордовая','wine','Wine'],['Тёмная','dark','Dark']]){
    await choose(title,slug,saved);
    await page.locator('.hero .mode-select select').click();
    await expectTheme(slug,slug==='light');
    await shot('mode-'+slug);
    await page.keyboard.press('Escape');
    await btn('Источники').click();
    await expectTheme(slug,slug==='light');
    await page.keyboard.press('Escape');
    for(const section of ['Маршруты','Трафик','Журнал','Настройки']){
      await nav(section);
      await expectTheme(slug,slug==='light');
      if(section==='Маршруты'){
        await btn('Приложения').click();
        await expectTheme(slug,slug==='light');
        if(slug==='light')await shot('apps-light');
        await page.keyboard.press('Escape');
      }
    }
  }
  await page.emulateMedia({colorScheme:'dark'});
  await choose('Системная','auto','Auto');
  await page.emulateMedia({colorScheme:'light'});
  await expectTheme('auto',true);
  await page.emulateMedia({colorScheme:'dark'});
  await expectTheme('auto');
  await nav('Настройки');
  const flag=page.getByRole('switch',{name:'Скрывать адреса'});
  await flag.click();
  await btn('Светлая').click();
  await expectTheme('light',true);
  assert.equal((await state()).settings.mask_hosts,true,'theme change overwrote a saved switch');
  assert.equal(await flag.getAttribute('aria-checked'),'true');
  await flag.click();
  await page.locator('.settings .switch[aria-label="Скрывать адреса"][aria-checked="false"]').waitFor();
  await expectTheme('light',true);
  await page.reload();
  await page.waitForSelector('.hero');
  await expectTheme('light',true);
  await shot('light-small',740,560);
  console.log('All themes and system appearance cover the entire app, persist independently, and survive reload.');
}finally{await finish();}

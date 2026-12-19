// Real preferences, including delayed writes and Windows reduced motion.
import assert from 'node:assert/strict';
import {setup} from './harness.mjs';

const {page, nav, ipc, shot, finish}=await setup();
const prefs=async()=> (await ipc({Poll:{revision:0}})).State.snapshot.settings;
const saved=async expected=>{
  for(let n=0;n<80;n++){
    const data=await prefs();
    if(Object.entries(expected).every(([k,v])=>data[k]===v))return;
    await page.waitForTimeout(35);
  }
  assert.fail('Settings did not persist: '+Object.keys(expected).join(', '));
};
const toggle=name=>page.getByRole('switch',{name,exact:true});
const motion=toggle('Плавные переходы');
const mask=toggle('Скрывать адреса');
const tab=name=>page.locator('.page-tabs').getByRole('button',{name,exact:true}).click();
const noButtons=async()=>assert.equal(await page.locator('.settings').getByRole('button',{name:/^(Сохранить|Отменить)$/}).count(),0);
try {
  await page.waitForSelector('.welcome');
  await nav('Настройки');
  await noButtons();
  // Wait for the startup update check to finish replacing its spinner.
  await page.getByText('Установлена последняя версия.').waitFor();
  const duration=()=>page.locator('.nav-highlight').evaluate(el=>parseFloat(getComputedStyle(el).transitionDuration));
  assert(await page.evaluate(()=>matchMedia('(prefers-reduced-motion: reduce)').matches));
  await saved({motion:true});
  assert.equal(await motion.getAttribute('aria-checked'),'true');
  assert(await duration()>0);
  assert(await page.locator('.app-icons + .motion-setting').evaluate(row=>
    row.getBoundingClientRect().top>=row.previousElementSibling.getBoundingClientRect().bottom));
  await shot('settings-animations-on');

  await motion.click();
  await saved({motion:false});
  await page.waitForSelector('.shell.no-motion');
  await page.reload();
  await nav('Настройки');
  assert.equal(await motion.getAttribute('aria-checked'),'false');
  await page.emulateMedia({reducedMotion:'no-preference'});
  assert.equal(await duration(),0);
  await motion.click();
  await saved({motion:true});
  await page.emulateMedia({reducedMotion:'reduce'});
  assert(await duration()>0);
  await page.reload();
  await nav('Настройки');
  assert.equal(await motion.getAttribute('aria-checked'),'true');
  assert(await duration()>0);

  // Hold a write in progress while another toggle and the theme change.
  await page.evaluate(()=>{
    const api=window.__TAURI__.core, invoke=api.invoke;
    const gate=new Promise(resolve=>window.releaseWrite=resolve);
    api.invoke=async(op,args)=>{
      if(op==='exchange' && JSON.parse(args.payload).Configure){
        if(window.failWrite){window.failWrite=false;throw 'Тестовая ошибка записи.'}
        await gate;
      }
      return invoke(op,args);
    };
  });
  await mask.click();
  assert.equal(await mask.getAttribute('aria-checked'),'true');
  await page.locator('.sample-wine').click();
  await toggle('Подключаться при запуске').click();
  await saved({mask_hosts:false,auto_connect:false,theme:'Dark'});
  await nav('Маршруты');
  await page.evaluate(()=>window.releaseWrite());
  await saved({mask_hosts:true,auto_connect:true,theme:'Wine'});
  await nav('Настройки');
  await page.evaluate(()=>window.failWrite=true);
  await mask.click();
  await page.locator('.toast.bad').waitFor();
  assert.equal(await mask.getAttribute('aria-checked'),'true');
  await saved({mask_hosts:true});
  await tab('Подключение');
  await noButtons();
  const mtu=page.getByLabel('MTU',{exact:true});
  await mtu.fill('1450');
  await mtu.press('Enter');
  await saved({mtu:1450});
  await page.getByLabel('DNS',{exact:true}).selectOption('2');
  const dns=page.getByLabel('Сервер DNS',{exact:true});
  await dns.fill('192.0.2.1');
  await tab('Дополнительно');
  await noButtons();
  await saved({dns:'Custom',dns_server:'192.0.2.1'});
  await page.getByLabel('Адрес проверки',{exact:true}).fill('https://example.net/status');
  await nav('Подключение');
  await saved({test_url:'https://example.net/status'});
  await page.reload();
  await page.waitForSelector('.welcome');
  await saved({mtu:1450,mask_hosts:true,auto_connect:true,theme:'Wine',dns_server:'192.0.2.1'});
  console.log('Per-app motion, automatic settings, queued updates, rollback, network fields and reload passed.');
} finally { await finish() }

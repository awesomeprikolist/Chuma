// Exercise the real WASM settings page and an isolated Rust profile.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {setup} from './harness.mjs';

const {page, nav, ipc, shot, finish} = await setup();
const settings = async () => (await ipc({Poll:{revision:0}})).State.snapshot.settings;
const previews = page.locator('.app-icon-option');
const current = page.locator('.app-icon-option[aria-pressed=true]');
const variants = ['Ruby','Burgundy','Garnet','Ivory','Onyx','Sapphire','Malachite','Plum'];
async function check(name) {
  const src = 'img/app-icons/'+name.toLowerCase()+'.png';
  await current.locator('img[src="'+src+'"]').waitFor();
  assert.equal(await current.count(), 1);
  assert.equal(await page.locator('#app-icon').getAttribute('href'), src);
  assert.equal((await settings()).app_icon, name);
}
try {
  await page.waitForSelector('.welcome');
  await nav('Настройки');
  await check('Onyx');
  assert.deepEqual(readFileSync('crates/desktop/icons/icon.png'),
    readFileSync('crates/ui/static/img/app-icons/onyx.png'));
  assert.equal(await previews.count(), variants.length);
  await shot('app-icons');
  assert(await previews.locator('img').evaluateAll(imgs=>imgs.every(img=>img.naturalWidth===256)));
  const flag = page.getByRole('switch',{name:'Скрывать адреса'});
  await flag.click();
  const before = await settings();
  for (const [i,name] of variants.entries()) {
    const option = previews.nth(i);
    if (i===0) await option.press('Space');
    else await option.click();
    await check(name);
    assert.deepEqual(await settings(), {...before,app_icon:name});
    assert.equal(await flag.getAttribute('aria-checked'),'true');
  }
  await page.locator('.page-head').getByRole('button',{name:'Отменить'}).click();
  await check('Plum');
  await page.locator('.page-tabs').getByText('Подключение').click();
  await page.getByRole('button',{name:'По умолчанию',exact:true}).click();
  await page.locator('.page-tabs').getByText('Основные').click();
  await check('Plum');
  assert(await page.locator('.page-head').getByRole('button',{name:'Сохранить'}).isDisabled());
  await page.locator('.theme-option.sample-light').click();
  await page.waitForSelector('.shell.light');
  await page.locator('#ui-language').selectOption('en');
  await page.waitForSelector('html[lang=en] .app-icons');
  await check('Plum');
  await page.getByRole('button',{name:'App icon · Sapphire'}).click();
  await check('Sapphire');
  for (const width of [740,390]) {
    await shot('app-icons-'+width,width,width===740?560:844);
    assert(await previews.evaluateAll(list=>list.every(el=>el.scrollWidth<=el.clientWidth+1)));
  }
  await page.reload();
  await page.waitForSelector('.welcome');
  await nav('Settings');
  await check('Sapphire');
  console.log('Eight icons, keyboard input, independent settings, both languages and reload passed.');
} finally {
  await finish();
}

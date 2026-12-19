import assert from 'node:assert/strict';
import {setup} from './harness.mjs';

const {page, shot, nav, seed, finish} = await setup();
const trigger = page.locator('#import-trigger');
const menu = page.locator('#import-options:popover-open');
const openMenu = async () => {
  await trigger.click();
  await menu.waitFor();
  const {width, height} = page.viewportSize();
  const box = await menu.boundingBox();
  assert(box.x >= 0 && box.y >= 0 && box.x + box.width <= width && box.y + box.height <= height,
    JSON.stringify({width, height, box}));
};
const test = page.locator('.test-action');
const checkCount = async n => {
  assert.equal(await test.locator('.test-count').innerText(), String(n));
  assert.equal(await test.isEnabled(), n > 0);
};
try {
  await page.waitForSelector('.welcome');
  assert.equal(await page.locator('#quick-url').getAttribute('aria-describedby'), 'provider-link-hint');
  assert.match(await page.locator('#provider-link-hint').innerText(), /VPN-провайдера/);
  await seed();
  await checkCount(7);
  assert.equal(await page.locator('.server-row .untested[title="Ещё не проверяли"]').count(), 14);
  const tabs = page.locator('.tools .tab');
  await tabs.nth(1).click();
  await checkCount(2);
  await tabs.first().click();
  const search = page.locator('#search');
  await search.fill('Хельсинки');
  await checkCount(1);
  await search.fill('xyz');
  await checkCount(0);
  await search.fill('');
  const boxes = page.locator('.server-row input');
  await boxes.first().check();
  await checkCount(1);
  await boxes.nth(1).check();
  await checkCount(2);
  assert.equal(await test.getAttribute('title'), '2 сервера');
  await test.click();
  assert.match(await page.locator('dialog .lead').innerText(), /2 сервера/);
  await page.keyboard.press('Escape');
  await page.getByRole('button', {name:'Снять выделение'}).click();
  await checkCount(7);

  await page.setViewportSize({width:740, height:560});
  assert.equal(await page.locator('.tools .paste-action').innerText(), 'Вставить');
  assert.equal(await page.locator('.tools .source-button').innerText(), 'Источники');
  await openMenu();
  await shot('compact-menu', 740, 560);
  await page.keyboard.press('Escape');
  await menu.waitFor({state:'hidden'});
  const options = menu.locator('button');
  for (const index of [0, 1, 2]) {
    await openMenu();
    const label = await options.nth(index).innerText();
    await options.nth(index).click();
    await menu.waitFor({state:'hidden'});
    assert.equal(await page.locator('dialog[open] .dialog-tabs .current').innerText(), label);
    await page.keyboard.press('Escape');
    await page.locator('dialog[open]').waitFor({state:'hidden'});
    assert(await trigger.evaluate(el => el === document.activeElement));
  }
  for (const [index, id] of [[3, 'import-file'], [4, 'qr-file']]) {
    await openMenu();
    const [chooser] = await Promise.all([page.waitForEvent('filechooser'), options.nth(index).click()]);
    assert.equal(await chooser.element().getAttribute('id'), id);
    await chooser.setFiles([]);
    await menu.waitFor({state:'hidden'});
  }
  await page.setViewportSize({width:375, height:780});
  await openMenu();
  await shot('mobile-menu', 375, 780);
  await search.click();
  await menu.waitFor({state:'hidden'});
  await nav('Настройки');
  assert.equal(await page.locator('.appearance #auto-save').innerText(), 'Сохраняется автоматически');
  assert.equal(await page.locator('.page-head button').count(),0);
  await page.locator('.appearance #ui-language').selectOption('en');
  await page.waitForSelector('html[lang="en"]');
  assert.equal(await page.locator('#auto-save').innerText(), 'Saved automatically');
  await nav('Connection');
  await openMenu();
  assert.equal(await options.nth(2).innerText(), 'Manual');
  console.log('Welcome hint, test scope, compact imports, focus restoration and settings labels passed.');
} finally {
  await finish();
}

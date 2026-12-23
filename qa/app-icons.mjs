// Exercise the real WASM settings page and an isolated Rust profile.
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {setup} from './harness.mjs';

const {page, nav, ipc, shot, finish} = await setup();
const settings = async () => (await ipc({Poll:{revision:0}})).State.snapshot.settings;
const previews = page.locator('.app-icon-option');
const current = page.locator('.app-icon-option[aria-pressed=true]');
const variants = ['Ruby','Burgundy','Garnet','Ivory','Onyx','Sapphire','Malachite','Plum'];
async function checkWindowsAsset(name) {
  const file = name.toLowerCase();
  const ico = readFileSync('crates/desktop/icons/'+(name==='Onyx'?'icon':'variants/'+file)+'.ico');
  const sizes = [16,24,32,48,64,128,256];
  assert.equal(ico.readUInt32LE(0), 0x10000);
  assert.equal(ico.readUInt16LE(4), sizes.length);
  for (const [i,size] of sizes.entries()) {
    const entry = 6+i*16;
    assert.equal(ico[entry] || 256, size);
    assert.equal(ico[entry+1] || 256, size);
    const start = ico.readUInt32LE(entry+12);
    const frame = ico.subarray(start, start+ico.readUInt32LE(entry+8));
    assert.equal(frame.readUInt32BE(0), 0x89504e47);
    assert.equal(frame.readUInt32BE(16), size);
    assert.equal(frame.readUInt32BE(20), size);
    if (size <= 64) {
      // Below the swash, every compact frame must contain the signature.
      const ink = await page.evaluate(async data => {
        const bitmap = await createImageBitmap(new Blob([new Uint8Array(data)],{type:'image/png'}));
        const n = bitmap.width;
        const ctx = new OffscreenCanvas(n,n).getContext('2d');
        ctx.drawImage(bitmap,0,0);
        bitmap.close();
        const rgba = ctx.getImageData(0,0,n,n).data;
        const background = rgba[4*(n*Math.floor(n/5)+n/2)];
        let pixels = 0;
        for (let y=Math.ceil(n*0.66);y<n*0.76;y++) {
          for (let x=Math.ceil(n/8);x<n*0.875;x++) {
            if (Math.abs(rgba[4*(n*y+x)]-background)>24) pixels++;
          }
        }
        return pixels;
      }, Array.from(frame));
      assert(ink >= size/3, name+' is missing connect at '+size+'px');
    }
    if (size === 64) assert.deepEqual(frame, readFileSync('crates/ui/static/img/app-icons/'+file+'-small.png'));
    if (size === 256) assert.deepEqual(frame, readFileSync('crates/ui/static/img/app-icons/'+file+'.png'));
  }
}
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
    await checkWindowsAsset(name);
    const option = previews.nth(i);
    if (i===0) await option.press('Space');
    else await option.click();
    await check(name);
    assert.deepEqual(await settings(), {...before,app_icon:name});
    assert.equal(await flag.getAttribute('aria-checked'),'true');
  }
  assert.equal((await settings()).mask_hosts,true);
  await check('Plum');
  await page.locator('.page-tabs').getByText('Подключение').click();
  await page.getByRole('button',{name:'По умолчанию',exact:true}).click();
  await page.locator('.page-tabs').getByText('Основные').click();
  await check('Plum');
  assert.equal(await page.locator('.page-head button').count(),0);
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

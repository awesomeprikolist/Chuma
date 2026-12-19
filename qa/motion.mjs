// Exercise real CSS transitions with both system motion preferences.
import assert from 'node:assert/strict';
import {setup} from './harness.mjs';

const {page, nav, seed, ipc, shot, finish} = await setup();
const frame = () => page.evaluate(() => new Promise(resolve =>
  requestAnimationFrame(() => requestAnimationFrame(() => resolve()))));
const duration = selector => page.locator(selector).evaluate(el => getComputedStyle(el).transitionDuration);
const heroTop = () => page.locator('.servers').evaluate(el => el.offsetTop);

try {
  await page.waitForSelector('.welcome');
  await page.emulateMedia({reducedMotion:'no-preference'});
  await page.waitForSelector('.shell:not(.no-motion)');
  await page.evaluate(() => {
    window.transitions = [];
    document.addEventListener('transitionrun', event => {
      if (event.target.matches('.hero h2 span,.hero-meta,.server-highlight,.nav-highlight,.tab-highlight,.settings-pane,.modal,.content,.toast')) {
        window.transitions.push([event.target.className || 'name',event.propertyName]);
      }
    });
  });
  const saw = async (target, property) => {
    await page.waitForFunction(([t,p]) => window.transitions.some(([a,b]) => a===t && b===p), [target,property]);
  };
  await page.locator('#quick-url').fill('vless://invalid@example.org:443');
  await page.locator('.quick-url button').click();
  await saw('toast bad','transform');
  await page.locator('.toast button').click();
  await saw('toast bad leaving','opacity');
  await page.locator('.toast').waitFor({state:'detached'});
  await page.locator('#quick-url').fill('');
  await seed();
  await page.evaluate(() => window.transitions.length=0);
  await page.locator('.server-name').nth(1).click();
  await page.locator('.hero h2').getByText('Франкфурт').waitFor();
  await saw('name','transform');
  await saw('hero-meta','transform');
  await saw('server-highlight sliding','transform');
  await page.locator('.server-highlight').evaluate(el => Promise.all(el.getAnimations().map(a => a.finished)));
  const alignedRow = () => page.evaluate(() => {
    const box = selector => document.querySelector(selector).getBoundingClientRect();
    const band = box('.server-highlight'), selected = box('.server-row.selected');
    return Math.abs(band.y-selected.y)<1 && Math.abs(band.height-selected.height)<1;
  });
  assert(await alignedRow());
  await page.locator('#search').fill('Франк');
  await frame();
  assert(await alignedRow());
  assert.equal(await page.evaluate(() => window.transitions.filter(([t]) => t.startsWith('server-highlight')).length),1);
  assert.equal(await page.evaluate(() => window.transitions.filter(([t,p]) => t==='name' && p==='transform').length),1);
  await page.locator('#search').fill('');

  // Hold a real selection change mid-flight, then redirect it. The new
  // transition must start at the current clip, not at either endpoint.
  await page.evaluate(() => {
    const rail = document.querySelector('.nav-highlight');
    rail.addEventListener('transitionrun', () => {
      const animation = rail.getAnimations().find(a => a.transitionProperty==='clip-path');
      if (window.midClip) {
        window.retargetedFrom = animation.effect.getKeyframes()[0].clipPath;
        return;
      }
      animation.pause();
      animation.currentTime = animation.effect.getTiming().duration / 3;
      window.midClip = getComputedStyle(rail).clipPath;
    }, {signal: (window.probe = new AbortController()).signal});
  });
  await nav('Настройки');
  await saw('nav-highlight','clip-path');
  await saw('settings-pane','transform');
  const track = page.locator('.nav-highlight');
  const mid = await track.evaluate(el => getComputedStyle(el).clipPath);
  await nav('Маршруты');
  await saw('content','transform');
  assert(await page.locator('#workspace.back').isVisible());
  await page.waitForFunction(() => window.transitions.filter(([t]) => t==='nav-highlight').length===2);
  const start = await page.evaluate(() => {
    window.probe.abort();
    return window.retargetedFrom;
  });
  assert.equal(start,mid);
  assert.equal(await page.locator('.dock nav').getByRole('button').count(),5);
  assert.equal(await page.locator('.nav.active').getAttribute('aria-label'),'Маршруты');
  await track.evaluate(el => Promise.all(el.getAnimations().map(a => a.finished)));
  assert.notEqual(await track.evaluate(el => getComputedStyle(el).clipPath),mid);

  await nav('Подключение');
  await page.locator('.tools .bright').click();
  await saw('modal','transform');
  await page.keyboard.press('Escape');
  assert(await page.locator('.tools .bright').evaluate(el => el===document.activeElement));
  await page.keyboard.press('Control+i');
  assert.equal(await duration('dialog[open]'),'0s');
  await page.keyboard.press('Escape');
  await page.keyboard.press('Control+,');
  assert.equal(await duration('.nav-highlight'),'0s');
  assert.equal(await duration('.settings-pane'),'0s');
  await page.evaluate(() => window.transitions.length=0);
  await page.locator('.page-tabs .tab').nth(1).click();
  await saw('settings-pane','transform');
  await saw('tab-highlight','clip-path');
  await page.locator('.page-tabs .tab').first().click();
  await page.locator('.settings-pane[data-back="true"]').waitFor();
  await shot('motion-tabs',740,560);
  await page.setViewportSize({width:1180,height:780});

  // A verified connection is distinct from a merely running core. Supply
  // synthetic poll data only in the isolated page, without changing networking.
  await nav('Подключение');
  const before = await heroTop();
  const {State:{snapshot}} = await ipc({Poll:{revision:0}});
  await page.evaluate(id => {
    const api=window.__TAURI__.core, invoke=api.invoke;
    window.phase='Verified';
    api.invoke=async (op,args) => {
      const result=await invoke(op,args);
      if(op!=='exchange' || !JSON.parse(args.payload).Poll) return result;
      const data=JSON.parse(result);
      Object.assign(data.State.live,{server:id,phase:window.phase,elapsed:72,down_rate:8075200,up_rate:192000});
      return JSON.stringify(data);
    };
  }, snapshot.selected);
  await page.waitForSelector('.status.verified');
  assert.equal(await page.locator('.status>.icon use').getAttribute('href'),'img/icons.svg#circle-check');
  assert.equal(await heroTop(),before);
  await shot('motion-verified');
  assert.equal(await page.locator('.server-role').count(),0);
  await page.locator('.server-name').first().click();
  await page.locator('.server-row.selected .server-role').waitFor();
  assert.equal(await page.locator('.running .server-role').innerText(),'Сейчас');
  assert.equal(await page.locator('.selected .server-role').innerText(),'Следующий');
  assert.match(await page.locator('.hero h2').innerText(),/Франкфурт/);
  await shot('server-roles');
  for (const width of [375, 640, 740, 1024, 1180]) {
    await page.setViewportSize({width,height:width===640 ? 375 : 780});
    const aligned = await page.evaluate(() => {
      const buttons = [...document.querySelectorAll('.dock .nav')];
      const faces = document.querySelectorAll('.nav-highlight .nav-face');
      const hero = document.querySelector('.hero-summary');
      return hero.scrollWidth <= hero.clientWidth + 1 && buttons.every((button,i) => {
        const a = button.getBoundingClientRect(), b = faces[i].getBoundingClientRect();
        return ['x','y','width','height'].every(k => Math.abs(a[k]-b[k]) < 1);
      });
    });
    assert(aligned,'misaligned controls at '+width);
  }
  await page.locator('#search').fill('Франк');
  assert.deepEqual(await page.locator('.server-role').allTextContents(),['Сейчас']);
  await page.locator('#search').fill('');
  await page.locator('.info-line button').click();
  await page.locator('.running.selected .active-dot').waitFor();
  assert.equal(await page.locator('.server-role').count(),0);
  await page.evaluate(() => window.phase='Ready');
  await page.waitForSelector('.status .dot');
  assert.equal(await page.locator('.status.verified').count(),0);
  await page.emulateMedia({reducedMotion:'reduce'});
  await nav('Настройки');
  assert(parseFloat(await duration('.nav-highlight'))>0);
  await page.getByRole('switch',{name:'Плавные переходы'}).click();
  await page.waitForSelector('.shell.no-motion');
  assert.equal(await duration('.nav-highlight'),'0s');
  assert.equal(await duration('.settings-pane'),'0s');
  assert.equal(await duration('.tab-highlight'),'0s');
  console.log('Motion, server feedback, interrupted navigation, keyboard, stable connection layout and reduced motion passed.');
} finally {
  await finish();
}

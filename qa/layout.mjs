// Guard against collisions at breakpoints, including OS fractional scaling.
import {setup} from './harness.mjs';
import assert from 'node:assert/strict';
const {page,seed,nav,finish,errors}=await setup();
const english=process.argv.includes('--english');
const label=(ru,en)=>english?en:ru;
const widths=[320,360,390,519,521,580,630,699,701,740,768,780,781,800,860,898,899,920,960,1030,1031,1060,1100,1101,1120,1140,1141,1178,1179,1180,1240,1400,1536,1920];
let tested=0;
try{
  const examine=async (label, sizes=widths)=>{
    // Page entry briefly translates content beyond the clipped workspace.
    // Wait for that transition before measuring the settled layout.
    await page.evaluate(()=>Promise.allSettled(document.getAnimations()
      .filter(a=>a.transitionProperty==='transform' && a.effect.target.matches('.content,.page-head,.settings-bar,.settings-pane'))
      .map(a=>a.finished)));
    for(const width of sizes){
      await page.setViewportSize({width,height:width<701?844:width<=920?560:780});
      await page.evaluate(()=>document.fonts.ready);
      const issues=await page.evaluate(()=>{
        const rect=el=>el?.getBoundingClientRect();
        const q=s=>document.querySelector(s);
        const result=[];
        for(const [a,b] of [['.brand','.dock nav'],['.dock nav','.dock-info'],['.tools .tabs','.tools .actions'],['.page-title','.head-tools']]){
          let l=rect(q(a)),r=rect(q(b));
          if(l?.width&&r?.width&&l.right>r.left+1&&l.bottom>r.top+1)result.push([a,b,'overlap',Math.round(l.right-r.left)]);
        }
        for(const el of document.querySelectorAll('.dock,.dock nav,.nav,.settings-bar,.locale-picker,.locale-field,.tools,.tools .actions,#workspace,.server-grid,.modal-body,.tabs,.head-tools,.field-row,.field-control,.page-title,.group-card,.session-dial,.hero-actions,.body,.frontispiece,.app-choice,.app-picker,.rules-title,.route-base,.rule-row,.app-search')){
          if(el.scrollWidth>el.clientWidth+3)result.push([el.className,el.scrollWidth-el.clientWidth]);
        }
        const dock=rect(q('.dock')), brand=rect(q('.brand span')), hero=rect(q('.hero')), actions=rect(q('.hero-actions'));
        if(dock.bottom>window.innerHeight+1||dock.top<0) result.push('unpinned menu');
        if(brand?.height&&brand.bottom>window.innerHeight+1) result.push('clipped brand');
        if(actions&&actions.width>hero.width-10) result.push('clipped actions');
        if(q('.welcome')&&window.innerWidth>=740&&q('#workspace').scrollHeight>q('#workspace').clientHeight+1) result.push('unexpected welcome scroll');
        return result;
      });
      if(issues.length)errors.push([label,width,issues]);
      tested++;
    }
  };
  await page.waitForSelector('.welcome');
  if(english) {
    await page.getByRole('button',{name:'Switch to English'}).click();
    await page.waitForSelector('html[lang="en"]');
  }
  await examine('welcome');
  await page.locator('#quick-url').fill('https://example.org/subscription');
  await examine('welcome-link');
  await page.locator('#quick-url').fill('');
  await seed(english);
  await examine('main');
  // Some rows can initially be below the scrollport. The last row must
  // be reachable with keyboard focus and the mouse, above the sticky menu.
  for(const [width,height] of [[1440,900],[1180,780],[1024,768],[740,560],[390,844],[320,720]]){
    await page.setViewportSize({width,height});
    await page.locator('#workspace').evaluate(e=>e.scrollTop=0);
    const last=page.locator('.server-row input').last();
    await last.focus();
    await page.keyboard.press('Space');
    assert(await last.isChecked());
    await last.click();
    assert(!(await last.isChecked()));
    assert(await last.evaluate(el=>{
      const r=el.getBoundingClientRect();
      return document.elementFromPoint(r.x+r.width/2,r.y+r.height/2)===el
        && r.bottom<=document.querySelector('.dock').getBoundingClientRect().top;
    }),'last row unreachable at '+width);
    await page.locator('#workspace').evaluate(e=>e.scrollTop=0);
  }
  const subsets=[320,360,390,521,700,701,740,800,920,1180,1536];
  await page.locator('.source-button').click();
  await examine('sources',subsets);
  await page.keyboard.press('Escape');
  for(const name of english?['Routes','Settings','Traffic','Log']:['Маршруты','Настройки','Трафик','Журнал']){
    await nav(name);
    await examine(name,subsets);
    if(name===label('Маршруты','Routes')){
      await page.getByRole('button',{name:label('Приложения','Apps'),exact:true}).click();
      await page.locator('.app-choice').first().click();
      await examine('app-picker',subsets);
      await page.getByRole('dialog').getByRole('button',{name:label('Добавить','Add'),exact:true}).click();
      await page.locator('.rule-row').first().waitFor();
      await examine('routes-edited',subsets);
      await page.locator('.route-profile').selectOption({label:label('Напрямую','Direct')});
      await examine('routes-direct',subsets);
      await page.getByRole('button',{name:label('IP-адреса','IP addresses'),exact:true}).click();
      await page.getByRole('dialog').locator('textarea').fill('192.0.2.5, 2001:db8::/32');
      await examine('ip-editor',subsets);
      await page.getByRole('dialog').getByRole('button',{name:label('Добавить','Add'),exact:true}).click();
      await page.locator('.rule-row').first().waitFor();
      await examine('routes-both-lists',subsets);
    }
  }
  console.log(tested,english?'English':'Russian','layouts checked.');
  assert.equal(await page.locator('.dock nav button').count(),5);
} finally {await finish()}

// Make sure long lists stay bounded in the DOM and batch actions respect filters.
import {setup} from './harness.mjs';
import assert from 'node:assert/strict';
const {page,ipc,finish}=await setup();
try{
  await page.waitForSelector('.welcome');
  const content=Array.from({length:2000},(_,i)=>
    'socks5://127.0.0.1:'+(30000+i)+'#Test-'+String(i).padStart(4,'0')
  ).join('\n');
  const draft={name:'Local',remote:false,refresh_hours:0,content,agent:'',source:null};
  const {Preview}=await ipc({Preview:draft});
  assert.equal(Preview.count,2000);
  await ipc({Commit:{ticket:Preview.ticket,name:'Test source'}});
  const rows=page.locator('.server-row');
  await rows.first().waitFor();
  assert.equal(await rows.count(),125);
  const count=page.locator('.test-count');
  assert.equal(await count.innerText(),'2000');
  for(const width of [740, 1030, 1031, 1180]){
    await page.setViewportSize({width,height:780});
    assert(await page.locator('.tools').evaluate(el => el.scrollWidth <= el.clientWidth + 1),
      'Toolbar overflow with 2,000 servers at '+width);
  }
  await page.locator('.more').click();
  assert.equal(await rows.count(),250);
  assert.equal(await count.innerText(),'2000');
  const el=page.locator('#search');
  // Focus the search field and finish painting the expanded list before
  // timing the first keystroke. The More button scrolled to the bottom.
  await el.focus();
  const timings=await el.evaluate(async node=>{
    const paint=()=>new Promise(resolve=>requestAnimationFrame(()=>requestAnimationFrame(resolve)));
    await paint();
    const out=[];
    for(const text of ['test-19','test-198','1190','empty','TEST-','Test-1','Test-190','Test-1905']){
      const now=performance.now();
      node.value=text;
      node.dispatchEvent(new Event('input',{bubbles:true}));
      await paint();
      out.push([text,document.querySelectorAll('.server-row').length,Math.round(performance.now()-now),Number(document.querySelector('.test-count').textContent)]);
    }
    return out;
  });
  assert.deepEqual(timings.map(t=>t[1]),[100,10,1,0,125,125,10,1]);
  assert.deepEqual(timings.map(t=>t[3]),[100,10,1,0,2000,1000,10,1]);
  assert.equal(await count.innerText(),'1');
  await page.locator('.server-grid.columns input').click();
  assert.equal(await page.locator('.server-row.checked').count(),1);
  await page.locator('.star').click();
  await page.locator('.fav').waitFor();
  await page.getByRole('button',{name:'Удалить',exact:true}).click();
  await page.getByRole('dialog').getByRole('button',{name:'Удалить',exact:true}).click();
  await page.getByText('Серверы не найдены',{exact:true}).waitFor();
  await el.fill('');
  assert.equal(await rows.count(),125);
  assert.equal((await ipc({Poll:{revision:0}})).State.snapshot.servers.length,1999);
  await page.locator('.server-grid.columns input').click();
  assert.match(await page.locator('.selection').innerText(),/1999/);
  assert.equal(await count.innerText(),'1999');
  await page.getByRole('button',{name:'Снять выделение',exact:true}).click();
  assert.equal(await page.locator('.server-row.checked').count(),0);
  console.log('2,000 profiles, 125 visible rows. Filter to second animation frame in ms',timings.map(t=>t[2]));
}finally{await finish();}

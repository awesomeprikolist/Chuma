import { chromium } from 'playwright-core';
import { spawn } from 'node:child_process';
import { createInterface } from 'node:readline';
import { readFileSync, mkdirSync, existsSync } from 'node:fs';
import { basename, resolve, extname, sep } from 'node:path';
import assert from 'node:assert/strict';

export const dir = resolve('qa/artifacts');
mkdirSync(dir,{recursive:true});
const content = resolve('crates/ui/dist');
const bin = resolve('target/debug/examples/ui_bridge'+(process.platform==='win32'?'.exe':''));
const demo=readFileSync('qa/fixture.json','utf8');
const errors=[];
export async function setup() {
  // Cargo puts the GNU WebView2 loader next to the debug binaries, one level
  // above the test-only bridge. Keep this search path local to that process.
  const env={...process.env};
  if(process.platform==='win32'){
    const key=Object.keys(env).find(k=>k.toUpperCase()==='PATH')||'Path';
    env[key]=resolve('target/debug')+';'+(env[key]||'');
  }
  const app=spawn(bin,[],{env,windowsHide:true,stdio:['pipe','pipe','inherit']});
  app.on('exit',code=>{
    while(queue.length)queue.shift().reject(new Error('UI bridge stopped with exit code '+code));
  });
  const queue=[];
  const lines=createInterface({input:app.stdout});
  lines.on('line',line=>{
    const item=queue.shift();
    const res=JSON.parse(line);
    if(res.Err) item.reject(res.Err);
    else item.resolve(JSON.stringify(res.Ok));
  });
  const call=payload=>new Promise((resolve,reject)=>{
    queue.push({resolve,reject});
    app.stdin.write(payload+'\n');
  });
  const executablePath=process.env.CHUMA_BROWSER||'C:/Program Files (x86)/Microsoft/Edge/Application/msedge.exe';
  const args=['--disable-background-networking','--no-default-browser-check','--disable-sync','--disable-lcd-text'];
  // Headless Edge can leave a shell TabProxyWindow per test after browser.close().
  // OBS lists these as [explorer.exe]: Chuma Connect. Keep test tabs out of the shell.
  if(process.platform==='win32' && basename(executablePath).toLowerCase()==='msedge.exe'){
    args.push('--disable-features=msWindowTabManagerPublic');
  }
  const browser=await chromium.launch({executablePath,headless:true,args});
  const page=await browser.newPage({viewport:{width:1180,height:780},locale:'ru-RU',reducedMotion:'reduce'});
  page.setDefaultTimeout(7500);
  page.on('pageerror',e=>{errors.push(e.message);console.error(e.message)});
  page.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,400))});
  await page.route('**/*',async r=>{
    const url=new URL(r.request().url());
    if(url.origin!=='https://chuma.test') return r.abort();
    const file=resolve(content,'.'+(url.pathname==='/'?'/index.html':url.pathname));
    if(!file.startsWith(content+sep)||!existsSync(file)){errors.push('missing '+url.pathname);return r.fulfill({status:404})}
    const type={'.svg':'image/svg+xml','.html':'text/html; charset=utf-8','.css':'text/css','.js':'application/javascript','.wasm':'application/wasm','.woff2':'font/woff2','.png':'image/png'}[extname(file)];
    return r.fulfill({body:readFileSync(file),contentType:type});
  });
  await page.exposeFunction('__testRpc',call);
  await page.addInitScript(icon=>{
    window.__TAURI__={core:{invoke:async(op,args)=>{
       if(op==='check_app_update')return null;
       if(op==='read_clipboard')return navigator.clipboard.readText();
       if(op==='route_apps'){
         const apps=(args.browse?['Music.exe','My Game.exe']:['Browser.exe','Mail.exe','Photos.exe','Terminal.exe']).map(name=>({name}));
         if(!args.browse)apps.push({name:'Telegram.exe',label:'Telegram Desktop',icon});
         return apps;
       }
       if(op!=='exchange')throw new Error('test command rejected');
       try{return await window.__testRpc(args.payload)}catch(e){throw typeof e==='string'?e:e.message}
    }},window:{getCurrentWindow:()=>({})}};
  },'data:image/png;base64,'+readFileSync(resolve(content,'img/app-icons/sapphire.png')).toString('base64'));
  await page.goto('https://chuma.test/');
  const shot=async(name,w=1180,h=780)=>{
    await page.setViewportSize({width:w,height:h});
    await page.locator('.shell').waitFor();
    await page.evaluate(()=>document.fonts.ready);
    await page.waitForTimeout(140);
    const fonts=await page.evaluate(()=>{
      const exceptions='.brand,.frontispiece h1,.sample-caption,.boot strong';
      const faces=[...document.querySelectorAll('.shell *')].filter(el=>el.clientHeight>0&&
        !el.closest(exceptions)&&!el.closest('svg')&&
        (el.matches('button,input,textarea,select')||Array.from(el.childNodes).some(n=>n.nodeType===3&&n.data.trim())));
      const errors=new Set(faces.map(el=>getComputedStyle(el).fontFamily).filter(f=>!f.includes('Manrope Variable')));
      if(!document.fonts.check('500 14px "Manrope Variable"',document.documentElement.lang==='en'?'Settings':'Настройки'))errors.add('Manrope is not loaded');
      return [...errors];
    });
    if(fonts.length)errors.push([name,'Inconsistent typography',...fonts]);
    const missing=await page.evaluate(()=>[...document.querySelectorAll('svg.icon use')].filter(u=>u.getBBox().width===0&&u.getBBox().height===0&&u.closest('svg').getBoundingClientRect().width>0).map(u=>u.getAttribute('href')));
    if(missing.length)errors.push([name,'Missing icons',...new Set(missing)]);
    await page.screenshot({path:dir+'/'+name+'.png',animations:'disabled'});
    const overflow=await page.evaluate(()=>Array.from(document.querySelectorAll('.shell,.body,#workspace,.content,dialog[open],.modal-body,.server-table,.tools,.page-head,.field-row,.tabs,.nav,.quick-url,.hero-actions,.theme-option, .import-row')).filter(e=>e.scrollWidth>e.clientWidth+3).map(e=>[e.className,e.scrollWidth,e.clientWidth]));
    if(overflow.length){console.log(name,overflow); errors.push(name+' overflow')}
  };
  const nav=async name=>page.locator('.dock nav').getByRole('button',{name,exact:true}).click();
  const ipc=async req=>JSON.parse(await call(JSON.stringify(req)));
  const seed=async(english=false)=>{
    // Change only the sample names. Real provider titles must remain verbatim.
    const cities=['Amsterdam','Frankfurt','Helsinki','Stockholm','Paris','Warsaw','London'];
    const content=english?JSON.stringify(JSON.parse(demo).map((entry,i)=>({
      ...entry,tag:entry.tag.split(' ')[0]+' '+cities[i]
    }))):demo;
    const args={name:english?'My servers':'Мои серверы',remote:false,refresh_hours:0,content,agent:'',source:null};
    const res=await ipc({Preview:args});
    await ipc({Commit:{ticket:res.Preview.ticket,name:english?'Main':'Основная'}});
    const {State:{snapshot}}=await ipc({Poll:{revision:0}});
    for(const i of [0,2]) await ipc({Favorite:{id:snapshot.servers[i].id}});
    await page.waitForSelector('.server-row');
    await page.waitForTimeout(130);
  };
  const finish=async()=>{
    await browser.close();
    app.stdin.end();
    assert.deepEqual(errors,[]);
  };
  return {page,shot,nav,ipc,seed,finish,errors};
}

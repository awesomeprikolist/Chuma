// Static exports of the real WASM layout, for local visual inspection only.
import {setup} from './harness.mjs';
import {cpSync,writeFileSync,mkdirSync} from 'node:fs';
import {resolve} from 'node:path';
const {page,seed,finish}=await setup();
const dest=resolve('.tools/preview');
mkdirSync(dest,{recursive:true});
try{
  for(const name of ['app.css','panes.css','routes.css','glass.css','home.css','responsive.css','theme.css','fonts','flags','img']){
    cpSync(resolve('crates/ui/dist',name),resolve(dest,name),{recursive:true});
  }
  const exportPage=async file=>{
    await page.evaluate(()=>document.fonts.ready);
    const markup=(await page.content()).replace(/<script[^>]*>[\s\S]*?<\/script>/gi,'');
    writeFileSync(resolve(dest,file),markup);
  };
  await page.waitForSelector('.welcome');
  await exportPage('welcome.html');
  await seed();
  await exportPage('index.html');
}finally{await finish()}

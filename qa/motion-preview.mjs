// Capture the real UI, retaining WebView frame timing. Use the same isolated
// bridge and demo profiles as the tests. No user profile or clipboard access.
import {setup,dir} from './harness.mjs';
import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {join,resolve} from 'node:path';
import {existsSync} from 'node:fs';

const ffmpeg=process.env.FFMPEG || resolve('.tools/playwright/ffmpeg-1013/ffmpeg-win64.exe');
const output=join(dir,'Chuma-motion-default.webm');
const frames=[];
const {page,nav,seed,finish}=await setup();
const hold=ms=>page.waitForTimeout(ms);
const click=async locator=>{
  await locator.hover();
  await hold(135);
  await locator.click({delay:80});
  await hold(625);
};
try {
  await page.waitForSelector('.welcome');
  await page.evaluate(()=>document.fonts.ready);
  await nav('Настройки');
  await page.getByText('Установлена последняя версия.').waitFor();
  await page.waitForSelector('.shell:not(.no-motion)');
  const capture=await page.context().newCDPSession(page);
  capture.on('Page.screencastFrame',({data,metadata,sessionId})=>{
    void capture.send('Page.screencastFrameAck',{sessionId}).catch(()=>{});
    frames.push({time:metadata.timestamp,data:Buffer.from(data,'base64')});
  });
  await capture.send('Page.startScreencast',{format:'jpeg',quality:96,everyNthFrame:1});
  await hold(1100);
  await nav('Подключение');
  await hold(740);
  await seed();
  await hold(590);
  const servers=page.locator('.server-name');
  await click(servers.nth(1));
  await click(servers.nth(4));
  await click(servers.nth(2));
  await click(page.locator('.source-button'));
  await click(page.locator('.modal-head .icon-btn'));
  await click(page.locator('.dock .nav').nth(1));
  await click(page.locator('.dock .nav').last());
  await click(page.locator('.page-tabs .tab').nth(1));
  await click(page.locator('.page-tabs .tab').first());
  await click(page.locator('.theme-option.sample-wine'));
  await click(page.locator('.dock .nav').first());
  await page.mouse.move(0,0);
  await hold(230);
  await capture.send('Page.stopScreencast');
} finally {
  await finish();
}

if(frames.length<30)throw new Error('Insufficient recorded frames');
const fps=60;
const seconds=frames.at(-1).time-frames[0].time+0.65;
const encoder=spawn(existsSync(ffmpeg)?ffmpeg:'ffmpeg',[
  '-v','error','-y','-f','image2pipe','-framerate',String(fps),'-vcodec','mjpeg','-i','pipe:0',
  '-c:v','libvpx-vp9','-threads','6','-speed','4','-row-mt','1','-crf','20','-b:v','0',
  '-pix_fmt','yuv420p',output
],{windowsHide:true,stdio:['pipe','ignore','inherit']});
const done=once(encoder,'close');
for(let frame=0,i=0;frame<seconds*fps;frame++){
  while(i+1<frames.length && frames[i+1].time-frames[0].time <= frame/fps)i++;
  if(!encoder.stdin.write(frames[i].data))await once(encoder.stdin,'drain');
}
encoder.stdin.end();
if((await done)[0]!==0)throw new Error('Video encoding failed');
console.log(frames.length,'captured frames,',seconds.toFixed(2),'seconds.',output);

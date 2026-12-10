import puppeteer from 'puppeteer-core';
import { spawn } from 'node:child_process';
const [,, url, out, fpsArg='60'] = process.argv; const fps = +fpsArg;
const b = await puppeteer.launch({executablePath:'/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', headless:true, args:['--hide-scrollbars','--force-color-profile=srgb']});
const p = await b.newPage(); await p.setViewport({width:1920,height:1080,deviceScaleFactor:1});
await p.goto(url,{waitUntil:'networkidle0'}); await p.evaluate(()=>document.fonts.ready);
const dur = await p.evaluate(()=>window.DURATION); const n = Math.round(dur*fps);
const ff = spawn('ffmpeg', ['-loglevel','error','-y','-f','image2pipe','-framerate',String(fps),'-c:v','png','-i','-',
  '-c:v','libx264','-preset','slow','-crf','15','-pix_fmt','yuv420p','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709','-movflags','+faststart', out], {stdio:['pipe','inherit','inherit']});
const t0 = Date.now();
for (let i=0;i<n;i++) {
  await p.evaluate(t=>window.seek(t), i/fps);
  const buf = await p.screenshot({type:'png'});
  if (!ff.stdin.write(buf)) await new Promise(r=>ff.stdin.once('drain', r));
  if (i%120===0) console.log(i, n, ((Date.now()-t0)/1000).toFixed(0)+'s');
}
ff.stdin.end(); await new Promise(r=>ff.on('close', r)); await b.close(); console.log('done', n);

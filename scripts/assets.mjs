// Assets are generated at development time. Everything ships locally.
import { readFileSync as read, writeFileSync as write, copyFileSync as copy, mkdirSync as mkdir, readdirSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';
import './icons.mjs';

const ui='crates/ui/static/';
for(const dir of ['img','fonts','flags']) mkdir(ui+dir,{recursive:true});
mkdir('licenses',{recursive:true});
import './type.mjs';
copy('node_modules/flag-icons/LICENSE','licenses/flag-icons-MIT.txt');
copy('node_modules/lucide-static/LICENSE','licenses/lucide-ISC.txt');
const flagPath='node_modules/flag-icons/flags/4x3/';
for(const f of readdirSync(flagPath))if(/^[a-z]{2}\.svg$/.test(f)) {
  const img = new Resvg(read(flagPath+f), {font:{loadSystemFonts:false},fitTo:{mode:'width',value:64}}).render();
  write(ui+'flags/'+f.replace('.svg','.png'),img.asPng());
}
const names=`x activity arrow-down arrow-down-up arrow-left arrow-up braces check chevron-down chevron-right circle-check circle-stop clipboard-paste clock cloud-download copy download ellipsis eye eye-off file file-json file-up fingerprint folder folder-open gauge globe history info layers link-2 loader-circle lock-keyhole minimize minus monitor moon panels-top-left pencil plus power qr-code refresh-cw rotate-ccw route search server settings settings-2 shield shield-alert shield-check split square square-terminal star sun timer trash-2 triangle-alert upload wine zap`.split(/\s+/);
const svg=[];
const known=new Set(readdirSync('node_modules/lucide-static/icons'));
for(const name of new Set(names)){
  if(!known.has(name+'.svg')){throw new Error('Missing icon '+name);}
  const file=read('node_modules/lucide-static/icons/'+name+'.svg','utf8');
  svg.push('<symbol id="'+name+'" viewBox="0 0 24 24">'+file.split(/<svg[^>]*>/)[1].split('</svg>')[0].trim()+'</symbol>');
}
write(ui+'img/icons.svg','<svg xmlns="http://www.w3.org/2000/svg">'+svg.join('\n')+'</svg>');

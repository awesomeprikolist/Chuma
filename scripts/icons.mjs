// Build the Windows icon from our own vector source, independent of OS image tools.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';

const output = 'crates/desktop/icons';
mkdirSync(output, { recursive: true });
const svg = readFileSync('assets/chuma.svg','utf8');
const render = (source, width) => Buffer.from(new Resvg(source, {
  font: {loadSystemFonts:false}, fitTo: {mode:'width', value:width}
}).render().asPng());
const sizes = [16,24,32,48,64,128,256];
const parts = sizes.map(width => render(svg, width));
const head = Buffer.alloc(6 + sizes.length*16);
head.writeUInt16LE(1,2);
head.writeUInt16LE(sizes.length,4);
let offset=head.length;
for(const [i,w] of sizes.entries()){
  const start = 6 + i*16;
  head[start]=head[start+1]=w%256;
  head.writeUInt16LE(1, start+4);
  head.writeUInt16LE(32, start+6);
  head.writeUInt32LE(parts[i].length, start+8);
  head.writeUInt32LE(offset, start+12);
  offset+=parts[i].length;
}
writeFileSync(output+'/icon.ico',Buffer.concat([head,...parts]));
writeFileSync(output+'/icon.png',parts.at(-1));
// The settings previews and the native shell share these bundled PNGs.
const previews = 'crates/ui/static/img/app-icons';
mkdirSync(previews,{recursive:true});
copyFileSync('assets/chuma.svg','crates/ui/static/img/chuma.svg');
writeFileSync(previews+'/onyx.png', parts.at(-1));
const colors = {
  ruby:      ['#861d36', '#faf4e9'],
  burgundy:  ['#500e22', '#faf4e9'],
  garnet:    ['#300916', '#efc696'],
  ivory:     ['#f7eddc', '#62152b'],
  sapphire:  ['#152647', '#e1eaff'],
  malachite: ['#103b33', '#f5e3bc'],
  plum:      ['#3d1d39', '#ffdae2'],
};
for (const [name, [base, ink]] of Object.entries(colors)) {
  const variant = svg.replace('#0c080a', base).replace('#faf4e9', ink);
  writeFileSync(previews+'/'+name+'.png', render(variant, 256));
}

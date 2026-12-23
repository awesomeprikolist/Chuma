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
const previews = 'crates/ui/static/img/app-icons';
mkdirSync(previews,{recursive:true});
mkdirSync(output+'/variants',{recursive:true});
copyFileSync('assets/chuma.svg','crates/ui/static/img/chuma.svg');
// Use the same lettering as a color mask in the dock, welcome and theme previews.
const lettering = svg.match(/<g [^>]+>([\s\S]+?)<\/g>/)?.[1];
if (!lettering?.includes('id="connect"')) throw new Error('Missing Chuma Connect wordmark');
writeFileSync('crates/ui/static/img/wordmark.svg',
  '<svg xmlns="http://www.w3.org/2000/svg" viewBox="45 225 550 234">'+lettering+'</svg>\n');

// Generate the thumbnail, tray image and all Windows DPI sizes from the same
// drawing. Onyx doubles as the default application and installer resource.
function writeVariant(name, source) {
  // Enlarge the signature for the taskbar and tray. Use the same paths at
  // every size, including the 16–32 px frames Explorer uses for shortcuts.
  const compact = source
    .replace('translate(0 -25)', 'translate(0 -46)')
    .replace('translate(261 419)', 'translate(72 444) scale(1.62 1.83)')
    .replace('stroke-width="7.5"', 'stroke-width="10"');
  const parts = sizes.map(width => render(width <= 64 ? compact : source, width));
  writeFileSync(previews+'/'+name+'-small.png', parts[sizes.indexOf(64)]);
  const head = Buffer.alloc(6 + sizes.length*16);
  head.writeUInt16LE(1,2);
  head.writeUInt16LE(sizes.length,4);
  let offset = head.length;
  for (const [i,w] of sizes.entries()) {
    const start = 6 + i*16;
    head[start] = head[start+1] = w%256;
    head.writeUInt16LE(1, start+4);
    head.writeUInt16LE(32, start+6);
    head.writeUInt32LE(parts[i].length, start+8);
    head.writeUInt32LE(offset, start+12);
    offset += parts[i].length;
  }
  const ico = name === 'onyx' ? '/icon.ico' : '/variants/'+name+'.ico';
  writeFileSync(output+ico, Buffer.concat([head,...parts]));
  writeFileSync(previews+'/'+name+'.png', parts.at(-1));
  if (name === 'onyx') writeFileSync(output+'/icon.png', parts.at(-1));
}
writeVariant('onyx', svg);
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
  const variant = svg.replace('#0c080a', base).replaceAll('#faf4e9', ink);
  writeVariant(name, variant);
}

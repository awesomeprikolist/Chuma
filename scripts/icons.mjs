// Build the Windows icon from our own vector source, independent of OS image tools.
import { readFileSync, writeFileSync, mkdirSync, copyFileSync } from 'node:fs';
import { Resvg } from '@resvg/resvg-js';

const output = 'crates/desktop/icons';
mkdirSync(output, { recursive: true });
const logo = readFileSync('assets/chuma.svg','utf8');
const svg = '<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><rect x="1" y="1" width="62" height="62" rx="12" fill="#050404"/><g transform="translate(8 8)">'+logo+'</g></svg>';
const sizes = [16,24,32,48,64,128,256];
const parts = sizes.map(width => Buffer.from(new Resvg(svg, {font:{loadSystemFonts:false},fitTo:{mode:'width',value:width}}).render().asPng()));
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
mkdirSync('crates/ui/static/img',{recursive:true});
copyFileSync('assets/chuma.svg','crates/ui/static/img/chuma.svg');

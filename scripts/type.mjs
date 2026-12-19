// UI files are checked in. Rebuild them only when changing typography.
import { readFileSync as read, writeFileSync as write, copyFileSync as copy, mkdirSync } from 'node:fs';
const ui='crates/ui/static/fonts/';
mkdirSync(ui,{recursive:true});
mkdirSync('licenses',{recursive:true});
const families=[
 ['@fontsource-variable/manrope','index.css','Manrope-OFL.txt'],
 ['@fontsource/allison','latin-400.css','Allison-OFL.txt']
];
const css=families.flatMap(([directory,sheet,license])=>{
  const dir='node_modules/'+directory+'/';
  copy(dir+'LICENSE','licenses/'+license);
  return read(dir+sheet,'utf8').trim().split(/\n\s*\n/).filter(f=>/-(cyrillic|latin)/.test(f)).map(f=>{
    const file=f.match(/files\/([\w-]+.woff2)/)[1];
    copy(dir+'files/'+file,ui+file);
    return f.replace(/src: .*;/, "src: url('./"+file+"') format('woff2');");
  });
});
write(ui+'type.css',css.join('\n\n')+'\n');

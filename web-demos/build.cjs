const fs=require('node:fs'),path=require('node:path');
const sourceDir=path.resolve(__dirname,'../AI자동화실습');
const html=fs.readFileSync(path.join(sourceDir,'index.html'),'utf8');
const out=path.join(__dirname,'dist');
fs.mkdirSync(out,{recursive:true});
const css=[...html.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map(m=>m[1]).join('\n');
const logic=html.slice(html.indexOf('const populationData='),html.indexOf('const tutorialEffects='));
if(!logic.startsWith('const populationData=')||!logic.includes('function initComparison'))throw Error('Source extraction failed');
fs.writeFileSync(path.join(out,'original.css'),css);
fs.writeFileSync(path.join(out,'data.js'),logic);
for(const file of ['assets/gsap.min.js','assets/blueberry-before.png','assets/blueberry-after.png','assets/f1-viewer.html','assets/galton-viewer.html','assets/galton-physics.js','assets/vendor/img-comparison-slider-8.0.6.css','assets/vendor/img-comparison-slider-8.0.6.js','assets/vendor/img-comparison-slider-LICENSE.txt','assets/vendor/three-0.160.0.module.min.js','assets/vendor/three-LICENSE.txt','assets/vendor/matter-0.20.0.min.js','assets/vendor/matter-LICENSE.txt','kosis-source.txt']){
 fs.mkdirSync(path.dirname(path.join(out,file)),{recursive:true});fs.copyFileSync(path.join(sourceDir,file),path.join(out,file));
}
for(const file of ['index.html','app.js','site.css'])fs.copyFileSync(path.join(__dirname,file),path.join(out,file));
fs.copyFileSync(path.resolve(__dirname,'../population-addin/icon.png'),path.join(out,'icon.png'));
for(const name of ['population','comparison','f1','galton'])fs.copyFileSync(path.join(out,'index.html'),path.join(out,name+'.html'));
fs.writeFileSync(path.join(out,'_headers'),'/*\n  X-Content-Type-Options: nosniff\n  Referrer-Policy: strict-origin-when-cross-origin\n');
console.log('Built 4 public interactive demos in '+out);

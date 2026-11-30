const fs = require('node:fs');
const path = require('node:path');
const sourceDir = path.resolve(__dirname, '../AI자동화실습');
const source = fs.readFileSync(path.join(sourceDir, 'index.html'), 'utf8');
const out = path.join(__dirname, 'public');
fs.mkdirSync(out, { recursive: true });
fs.copyFileSync(path.join(__dirname, 'icon.png'), path.join(out, 'icon.png'));
const styles = [...source.matchAll(/<style[^>]*>([\s\S]*?)<\/style>/g)].map(m => m[1]).join('\n');
const begin = source.indexOf('const populationData=');
const end = source.indexOf('let comparisonPosition=', begin);
if (begin < 0 || end < 0) throw new Error('Population source boundaries not found');
fs.writeFileSync(path.join(out, 'population.js'), source.slice(begin, end) + `
document.querySelector('.content').innerHTML = populationBody();
initPopulation();
function fitPopulation() {
  const scale = Math.min(innerWidth / 1600, innerHeight / 900);
  document.querySelector('.stage').style.transform = 'translate(-50%, -50%) scale(' + scale + ')';
}
new ResizeObserver(fitPopulation).observe(document.body);
fitPopulation();
// Keep slider arrow keys inside the content control instead of changing slides.
document.addEventListener('keydown', event => {
  if (event.target.matches('input, select') && ['ArrowLeft','ArrowRight','ArrowUp','ArrowDown','Home','End',' '].includes(event.key)) event.stopPropagation();
});
`);
fs.writeFileSync(path.join(out, 'style.css'), styles + `
html, body { width:100%; height:100%; overflow:hidden; background:#090e1b; }
.stage { top:50%; left:50%; transform-origin:center; }
.population-range { touch-action:pan-y; }
`);
fs.copyFileSync(path.join(sourceDir, 'assets/gsap.min.js'), path.join(out, 'gsap.min.js'));
fs.copyFileSync(path.join(sourceDir, 'kosis-source.txt'), path.join(out, 'kosis-source.txt'));
fs.writeFileSync(path.join(out, 'index.html'), `<!doctype html>
<html lang="ko"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>인구 피라미드 실습</title><link rel="stylesheet" href="style.css">
<script src="https://appsforoffice.microsoft.com/lib/1/hosted/office.js"></script>
</head><body><div class="stage" data-theme="c"><section class="slide population"><div class="content"></div><div class="slide-bottom"><span>인구 피라미드 · 연도와 연령을 직접 조절하세요</span><span>KOSIS</span></div></section></div>
<script>if(window.Office){Office.onReady(function(){});}</script>
<script src="gsap.min.js"></script><script src="population.js"></script></body></html>`);
console.log('Built population-only content from original HTML (source unchanged).');

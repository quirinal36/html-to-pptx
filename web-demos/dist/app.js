const stage=document.querySelector('.stage'),slide=document.querySelector('.slide');
const demos=[
 {id:14,slug:'population',label:'인구 피라미드',kind:'population',title:'연도와 연령에 따라 달라지는 인구',note:'연도 슬라이더를 움직여 1960~2072년의 변화를 비교하세요. 시작·끝 연령을 선택하면 인구수와 비율이 다시 계산됩니다. 미래 수치는 전망치입니다.',body:populationBody},
 {id:15,slug:'comparison',label:'이미지 비교',kind:'comparison',title:'같은 사진, 다른 표현',note:'사진의 가운데 경계선을 좌우로 드래그하세요. 원본 보기·반반 비교·꾸민 사진 버튼으로도 비교할 수 있습니다.',body:comparisonBody},
 {id:16,slug:'f1',label:'3D 레이스카',kind:'three-demo',title:'돌려 보고 확대하는 3D 레이스카',note:'마우스로 드래그해 회전하고 휠로 확대·축소하세요. 시점 버튼으로 다양한 방향을 살펴볼 수 있습니다.',body:()=>'<iframe class="three-viewer" src="assets/f1-viewer.html" title="3D 레이스카 조작 실습"></iframe>'},
 {id:17,slug:'galton',label:'갈톤 보드',kind:'galton',title:'공의 움직임으로 관찰하는 분포',note:'공 개수를 정하고 떨어뜨리기를 누르세요. 도착 분포와 정규분포 근사 곡선을 비교합니다. 실제 물리 결과는 이론과 다를 수 있습니다.',body:()=>'<iframe class="galton-viewer" src="assets/galton-viewer.html" title="갈톤 보드 물리 실험"></iframe>'}
];
const pathSlug=location.pathname.split('/').pop().replace('.html','');
const embedded=new URLSearchParams(location.search).get('embed')==='1';
if(embedded){document.body.classList.add('embed');const officeScript=document.createElement('script');officeScript.src='https://appsforoffice.microsoft.com/lib/1/hosted/office.js';officeScript.onload=()=>Office.onReady(()=>{});document.head.append(officeScript);}
let scene=Math.max(0,demos.findIndex(d=>String(d.id)===location.hash.slice(1)||(!location.hash&&d.slug===pathSlug)));
const navigation=document.querySelector('.pages');
demos.forEach((demo,index)=>{const button=document.createElement('button');button.textContent=demo.id+' · '+demo.label;button.onclick=()=>go(index);navigation.append(button)});
function fit(){const box=document.querySelector('.viewport');const scale=Math.min(box.clientWidth/1600,box.clientHeight/900);stage.style.transform='scale('+scale+')';stage.style.setProperty('--scale',scale)}
function render(){
 if(populationTween)populationTween.kill();
 const demo=demos[scene];document.title=demo.label+' · AI 자동화 실습';
 slide.className='slide '+demo.kind;
 slide.innerHTML='<div class="content">'+demo.body()+'</div><div class="slide-bottom"><span>AI 자동화 실습</span><span>'+demo.id+'</span></div>';
 if(demo.kind==='population')initPopulation();if(demo.kind==='comparison')initComparison();
 document.querySelector('#direction-title').textContent=demo.title;document.querySelector('#description').textContent=demo.note;
 [...navigation.children].forEach((button,index)=>{if(index===scene)button.setAttribute('aria-current','page');else button.removeAttribute('aria-current')});
 document.querySelector('#counter').textContent=(scene+1)+' / 4';document.querySelector('#previous').disabled=scene===0;document.querySelector('#next').disabled=scene===3;
 fit();
}
function go(index){scene=Math.max(0,Math.min(index,3));history.replaceState(null,'','#'+demos[scene].id);render()}
function expand(force){const active=force===undefined?!document.body.classList.contains('fullscreen'):force;document.body.classList.toggle('fullscreen',active);document.querySelector('#expand').textContent=active?'작게 보기':'크게 보기';document.querySelector('#expand').setAttribute('aria-pressed',String(active));fit()}
document.querySelector('#previous').onclick=()=>go(scene-1);document.querySelector('#next').onclick=()=>go(scene+1);document.querySelector('#replay').onclick=()=>{populationYear=2026;populationAgeMin=65;populationAgeMax=null;comparisonPosition=50;render()};document.querySelector('#expand').onclick=()=>expand();
document.addEventListener('keydown',event=>{if(event.altKey||event.ctrlKey||event.metaKey||/INPUT|SELECT|TEXTAREA|IMG-COMPARISON-SLIDER/.test(event.target.tagName))return;if(event.key==='Escape')expand(false);if(event.key.toLowerCase()==='f')expand();if(!embedded&&event.key==='ArrowRight'){event.preventDefault();go(scene+1)}if(!embedded&&event.key==='ArrowLeft'){event.preventDefault();go(scene-1)}});
window.addEventListener('hashchange',()=>{const at=demos.findIndex(d=>String(d.id)===location.hash.slice(1));if(at>=0){scene=at;render()}});
new ResizeObserver(fit).observe(document.querySelector('.viewport'));render();

const path = require('node:path');
const { registerAddIn, getRegisteredAddIns } = require('office-addin-dev-settings');
(async()=>{
 for(const slug of ['population','comparison','f1','galton']) {
   await registerAddIn(path.join(__dirname,'online',slug+'.xml'));
   console.log('Registered: '+slug);
 }
 const registered=await getRegisteredAddIns();
 console.log('Online registrations: '+registered.filter(item=>item.manifestPath?.includes(path.join('population-addin','online'))).length);
})().catch(error=>{console.error(error);process.exitCode=1;});

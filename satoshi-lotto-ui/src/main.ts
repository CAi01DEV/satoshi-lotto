import { invoke } from '@tauri-apps/api/core';
import './styles.css';

document.querySelector<HTMLDivElement>('#app')!.innerHTML = `
<header><div class="brand"><div class="coin">₿</div><div><h1>SATOSHI LOTTO</h1><p>Real Bitcoin solo mining</p></div></div><span id="status" class="status">READY</span></header>
<section class="reward"><div><small>BITCOIN BLOCK SUBSIDY</small><strong>3.125 <em>BTC</em></strong></div><p>+ transaction fees<br><small>Pool fees may apply</small></p></section>
<section class="panel config"><label for="address">Bitcoin public address</label><input id="address" placeholder="bc1..." autocomplete="off" spellcheck="false" maxlength="90"/>
<label for="pool">Solo mining pool</label><select id="pool"><option value="stratum+tcp://stratum.sololuck.io:3335">SoloLuck · CPU / low difficulty</option><option value="custom">Custom pool</option></select><input id="custom" hidden placeholder="stratum+tcp://host:port" spellcheck="false"/><small id="endpoint"></small>
<label for="device">Mining device</label><select id="device" hidden aria-hidden="true" tabindex="-1"><option value="cpu">CPU</option><option value="gpu" disabled>GPU (OpenCL) — experimental</option></select><div class="device-picker" role="group" aria-label="Mining device"><button type="button" id="pickCpu" aria-pressed="true">CPU<small>Processor</small></button><button type="button" id="pickGpu" aria-pressed="false" disabled>GPU<small>Graphics card · Experimental</small></button></div><div id="deviceSession" class="device-session" role="status">Checking miner status…</div><div id="cpuThreadsRow" class="between"><label for="threads">CPU threads</label><strong id="threadCount">1</strong></div><input id="threads" type="range" min="1" max="2" value="1"/><small id="gpuWorkers" style="display:none">1 OpenCL mining worker · GPU intensity is controlled by the mode below.</small>
<label for="duty" id="dutyLabel">CPU mining intensity</label><select id="duty"><option value="25">ECO · 25%</option><option value="50">BALANCED · 50%</option><option value="100">PERFORMANCE · 100%</option></select><small id="loadInfo">Target load: 25% · Cooling control always enabled</small><label class="resume"><input type="checkbox" id="resume"/> Automatically resume below 65 °C after a cooling pause</label><section class="risk-notice" aria-label="Hardware and financial risk"><strong>⚠ USE AT YOUR OWN RISK</strong><p>Experimental software provided AS IS, without warranties. Mining may cause excessive heat, hardware wear, instability, damage, or fire if equipment overheats or cooling fails. Thermal protection is not a guarantee of safety. Monitor your hardware, use adequate cooling and stop immediately if you notice overheating, unusual smells, smoke or instability. Mining consumes electricity; rewards are not guaranteed. Third-party pools are independently operated. To the extent permitted by applicable law, the developer is not liable for damage, losses or costs arising from use of this software. Your statutory rights are unaffected.</p><label class="resume"><input type="checkbox" id="riskAccepted"/> I understand the risks and choose to start mining.</label></section><div class="actions"><button id="start" disabled>▶ START MINING</button><button id="stop" disabled>■ STOP</button></div><div id="error" role="alert"></div></section>
<section class="stats">${[['Local hashrate','hashrate'],['Share-based estimate','shareRate'],['Best submitted difficulty','best'],['Accepted shares (session)','accepted'],['Rejected shares','rejected'],['Hardware temperature','temp'],['Mining time','elapsed'],['Pool difficulty','diff'],['Verified blocks','blocks']].map(([label,id])=>`<div class="metric"><small id="${id}Label">${label}</small><strong id="${id}">—</strong></div>`).join('')}</section>
<p style="font-size:12px;opacity:.8">Local hashrate is reported by the selected miner. The share-based estimate uses acknowledged work and varies with luck and difficulty; CPU reports update periodically. Zero shares is not proof of zero hashing.</p><section class="panel console"><div class="between"><small>MINING LOG</small><button id="copy">Copy log</button></div><pre id="log">Waiting for you to start mining.</pre></section>
<section class="panel donations"><h2>Support the developer</h2><p>Optional donations only. These addresses are never used as your mining payout address. Click an address to open its blockchain explorer in your browser.</p><div class="donation-row"><small>BITCOIN (BTC) · Bitcoin mainnet</small><a id="donateBtc" href="https://mempool.space/address/bc1qy3vr54nqefjj2e5uj8sjmcnsne8hd87n90hus6">bc1qy3vr54nqefjj2e5uj8sjmcnsne8hd87n90hus6</a></div><div class="donation-row"><small>ETHEREUM (ETH) · Ethereum mainnet</small><a id="donateEth" href="https://etherscan.io/address/0xbd8a7a1A29CBcFc852d88032e1B1B90dE4fa1193">0xbd8a7a1A29CBcFc852d88032e1B1B90dE4fa1193</a></div></section><footer>Experimental, non-custodial software. Connects to an independent third-party pool. Electricity costs are real; finding a Bitcoin block with a CPU is extraordinarily unlikely. Shares are not payouts.<br><span id="thermal">Checking temperature sensor…</span><br><span>v0.3.1 · Private Alpha · SATOSHI LOTTO</span></footer>`;
const el = (id: string) => document.getElementById(id)!;
const address = el('address') as HTMLInputElement;
const pool = el('pool') as HTMLSelectElement;
const custom = el('custom') as HTMLInputElement;
const threads = el('threads') as HTMLInputElement;
const duty = el('duty') as HTMLSelectElement;
const resume = el('resume') as HTMLInputElement;
const riskAccepted = el('riskAccepted') as HTMLInputElement;
const device = el('device') as HTMLSelectElement;
const pickCpu=el('pickCpu') as HTMLButtonElement;
const pickGpu=el('pickGpu') as HTMLButtonElement;
let sessionDevice: 'cpu'|'gpu'|null=null;
let statusKnown=false;
const savedDuty:Record<'cpu'|'gpu',string>={cpu:localStorage.getItem('cpuDuty')==='100'?'100':localStorage.getItem('cpuDuty')==='50'?'50':'25',gpu:localStorage.getItem('gpuDuty')==='50'?'50':'25'};
let sessionDuty=25;
const modeName=(value:number|string)=>String(value)==='100'?'PERFORMANCE':String(value)==='50'?'BALANCED':'ECO';
let gpuAvailable=false, gpuTemp:number|null=null, cpuTemp:number|null=null;
const start = el('start') as HTMLButtonElement;
const stop = el('stop') as HTMLButtonElement;
const log = el('log');
let running = false, busy = false, ready = false, connected = false, generation = -1, lastId = 0, best = 0;
let cooling=false, thermalStopped=false, effectiveDuty=0, everStarted=false, sensorOk=false, tooHot=false;
let lineCache: string[] = [];
const selectedPool = () => pool.value === 'custom' ? custom.value.trim() : pool.value;
address.value = localStorage.getItem('btcAddress') || '';
const previousPool = localStorage.getItem('pool');
if (previousPool && Array.from(pool.options).some(o => o.value === previousPool)) pool.value = previousPool;
custom.value = localStorage.getItem('customPool') || '';
function updatePool() { custom.hidden = pool.value !== 'custom'; el('endpoint').textContent = selectedPool(); }
pool.onchange = updatePool; custom.oninput = updatePool; updatePool();
threads.oninput = () => el('threadCount').textContent = `${threads.value} / ${threads.max}`;
function controls() {
  const selected=device.value==='gpu'?'GPU':'CPU';
  const actual=sessionDevice?.toUpperCase();
  pickCpu.setAttribute('aria-pressed',String(selected==='CPU'));
  pickGpu.setAttribute('aria-pressed',String(selected==='GPU'));
  pickCpu.disabled=busy||running||!statusKnown;
  pickGpu.disabled=busy||running||!statusKnown||!gpuAvailable;
  start.textContent='▶ START '+selected+' MINING';
  stop.textContent='■ STOP'+(running&&actual?' '+actual:'');
  const activity=!statusKnown?'Status unavailable — checking miner':running?(actual?actual+' '+modeName(sessionDuty)+' · '+(cooling?'COOLING':connected?'MINING SESSION':'CONNECTING'):'Confirming active device…'):(actual?'No active miner · Last session: '+actual:'No active miner');
  show('deviceSession',activity);
  start.disabled = !ready || busy || running || !sensorOk || tooHot || !riskAccepted.checked; stop.disabled = busy || !running;
  for (const field of [address,pool,custom,threads,duty,resume,riskAccepted,device]) field.disabled = busy || running;
  const isGpu=device.value==='gpu';
  show('dutyLabel',isGpu?'GPU mining mode':'CPU mining intensity (per thread)');
  duty.options[0].textContent=isGpu?'ECO · OpenCL -2':'ECO · 25%';
  duty.options[1].textContent=isGpu?'BALANCED · OpenCL 0 (experimental)':'BALANCED · 50%';
  duty.options[2].hidden=isGpu;
  duty.options[2].disabled=isGpu;
  duty.value=running&&sessionDevice?String(sessionDuty):savedDuty[isGpu?'gpu':'cpu'];
  threads.disabled=busy||running||isGpu;
  el('cpuThreadsRow').style.display=isGpu?'none':'';
  threads.style.display=isGpu?'none':'';
  el('gpuWorkers').style.display=isGpu?'block':'none';
  resume.disabled=busy||running||isGpu;
  device.options[1].disabled=!gpuAvailable;
  if(device.value==='gpu' && (!gpuAvailable || gpuTemp===null || cpuTemp===null || (!running && Math.max(gpuTemp,cpuTemp)>=63))) start.disabled=true;
  el('status').textContent = thermalStopped ? 'THERMAL STOP' : running ? (cooling ? 'COOLING' : (connected ? 'MINING' : 'CONNECTING')) : (!sensorOk && ready ? 'NO SENSOR' : tooHot ? 'CPU TOO HOT' : everStarted ? 'STOPPED' : 'READY');
  el('status').classList.toggle('warn',cooling || tooHot || thermalStopped || (ready && !sensorOk));
  const mode=modeName(duty.value);
  show('loadInfo', isGpu ? (running ? (cooling?'GPU cooling · Resume below 65 °C':'GPU '+mode+' · Continuous work while below 72 °C') : 'GPU '+mode+' · Adaptive cooling · Start below 63 °C') : running ? `CPU ${mode} · Target load: ${effectiveDuty}% · ${cooling ? (resume.checked ? 'Waiting for 65 °C' : 'Paused; press STOP to end session') : 'Adaptive control active'}` : `CPU ${mode} · Selected load: ${duty.value}% per thread`);
  if(running && actual) el('status').textContent=actual+' '+modeName(sessionDuty)+' · '+el('status').textContent;
  if(!statusKnown) { el('status').textContent='STATUS UNKNOWN'; start.disabled=true; }
  el('status').classList.toggle('live',statusKnown && running && connected && !cooling && !thermalStopped);
}
function show(id:string,value:string) { el(id).textContent = value; }
function reset() {
  connected=false; lastId=0; best=0; lineCache=[];
  show('hashrateLabel','Local hashrate');
  for (const id of ['hashrate','shareRate','best','diff']) show(id,'—');
  for (const id of ['accepted','rejected']) show(id,'0'); show('blocks','Not verified');
}
function parse(line:string) {
  if (/Stratum connection established|Stratum authorisation success|Stratum connection to pool \d+ resumed/i.test(line)) connected=true;
  if (/retry after|Failed to get extranonce|connection interrupted|Stratum connection failed/i.test(line)) connected=false;
  let m = line.match(/TTF @\s*([\d.]+)\s*([kMGT]?h\/s)/i);
  if(m && sessionDevice==='cpu') {
    show('hashrateLabel','CPU · local reference rate');
    show('hashrate',`${m[1]} ${m[2].replace(/h\/s/i,'H/s')}`);
  }
  if(sessionDevice==='cpu') {
    const report=line.match(/^\s*Hash rate\s+[\d.]+\s*[kMGT]?h\/s\s+([\d.]+)\s*([kMGT]?h\/s)/i);
    if(report) show('shareRate',`${report[1]} ${report[2].replace(/h\/s/i,'H/s')} (session)`);
  }
  m=line.match(/Submitted Diff\s+([\d.eE+-]+)/);
  if(m) { const n=Number(m[1]); if(Number.isFinite(n)) { best=Math.max(best,n); show('best',best.toLocaleString('en-US',{maximumSignificantDigits:7})); } }
  m=line.match(/\b(?:Accepted|BLOCK SOLVED)\s+(\d+)\s+S(\d+)\s+R(\d+)\s+B(\d+)/i);
  if(m) { show('accepted',m[1]); show('rejected',m[3]); }
  m=line.match(/\bRejected\s+(\d+)\s+S(\d+)\s+R(\d+)\s+B(\d+)/i);
  if(m) { show('rejected',m[3]); }
  m=line.match(/New Stratum Diff\s+([\d.eE+-]+)/i); if(m) show('diff',m[1]);
}
type Snapshot={running:boolean; generation:number; elapsed:number; threads:number; temperature:number|null; cooling:boolean; thermal_stopped:boolean; effective_duty:number; gpu_available:boolean; gpu_temperature:number|null; cpu_temperature:number|null; session_duty:number; gpu_stats:Record<string,number>|null; session_device:"cpu"|"gpu"|null; lines:{id:number;text:string}[]};
let polling=false;
async function refresh() {
  if(polling||busy) return; polling=true;
  try {
    const s=await invoke<Snapshot>('miner_status');
    if(busy) return;
    statusKnown=true; sessionDevice=s.session_device; sessionDuty=s.session_duty;
    if(s.running && sessionDevice) device.value=sessionDevice;
    if(!ready) { threads.max=String(Math.min(2,s.threads)); threads.value='1'; threads.dispatchEvent(new Event('input')); }
    ready=true; running=s.running; cooling=s.cooling; thermalStopped=s.thermal_stopped; effectiveDuty=s.effective_duty; sensorOk=s.temperature!==null; tooHot=s.temperature!==null && s.temperature>=75; everStarted ||= s.generation>0;
    if(s.generation!==generation) { generation=s.generation; reset(); }
    let changed=false;
    for(const entry of s.lines) if(entry.id>lastId) { parse(entry.text); lineCache.push(entry.text); lastId=entry.id; changed=true; }
    if(changed) { lineCache=lineCache.slice(-350); log.textContent=lineCache.join('\n'); log.scrollTop=log.scrollHeight; }
    gpuAvailable=s.gpu_available; gpuTemp=s.gpu_temperature; cpuTemp=s.cpu_temperature;
    if(s.running && sessionDevice==='gpu' && s.gpu_stats) {
      const g=s.gpu_stats;
      show('hashrateLabel','GPU · local session average');
      const local=g['MHS av'];
      show('hashrate',typeof local==='number'&&Number.isFinite(local)?local.toFixed(3)+' MH/s':'—');
      const work=g['Difficulty Accepted'], seconds=g['Elapsed'];
      show('shareRate',typeof work==='number'&&typeof seconds==='number'&&Number.isFinite(work)&&Number.isFinite(seconds)&&seconds>0?(work*4294967296/seconds/1e6).toFixed(3)+' MH/s (estimate)':'—');
      show('accepted',String(g['Accepted']||0)); show('rejected',String(g['Rejected']||0));
      show('best',String(g['Best Share']||0));
    }
    if(!running) connected=false;
    show('elapsed',[Math.floor(s.elapsed/3600),Math.floor(s.elapsed/60)%60,s.elapsed%60].map(n=>String(n).padStart(2,'0')).join(':'));
    show('temp',device.value==='gpu'?`CPU ${cpuTemp?.toFixed(1)??'—'} °C · GPU ${gpuTemp?.toFixed(1)??'—'} °C`:cpuTemp===null?'Unavailable':`${cpuTemp.toFixed(1)} °C`);
    show('thermal',device.value==='gpu'?'GPU: pause at 72 °C · resume below 65 °C · hard stop at 78 °C · both sensors required.':s.temperature===null?'Temperature sensor unavailable — mining disabled.':'Adaptive load from 65 °C · Pause at 75 °C · Hard stop at 85 °C. Block rewards require independent pool and blockchain verification.');
    controls();
  } catch(e) { statusKnown=false; show('error',String(e)); controls(); } finally { polling=false; }
}
start.onclick=async()=>{
  if(busy||running||!riskAccepted.checked) return; busy=true; controls(); show('error','');
  try { await invoke('start_mining',{address:address.value.trim(),pool:selectedPool(),threads:device.value==='gpu'?1:Number(threads.value),duty:Number(duty.value),autoResume:resume.checked,riskAccepted:riskAccepted.checked,device:device.value}); running=true; sessionDevice=null; connected=false; thermalStopped=false; everStarted=true;
    localStorage.setItem('btcAddress',address.value.trim()); localStorage.setItem('pool',pool.value); localStorage.setItem('customPool',custom.value); }
  catch(e) { show('error',String(e)); } finally { busy=false; controls(); void refresh(); }
};
stop.onclick=async()=>{ if(busy) return; busy=true; controls(); show('error',''); try { await invoke('stop_mining'); running=false; } catch(e) { show('error',String(e)); } finally { busy=false; controls(); void refresh(); } };
duty.onchange=()=>{ const key=device.value==='gpu'?'gpu':'cpu'; if(!running&&!busy){savedDuty[key]=duty.value;localStorage.setItem(key+'Duty',duty.value);} controls(); }; riskAccepted.onchange=controls; device.onchange=()=>{controls();void refresh();};
function selectDevice(value:'cpu'|'gpu') {
  if(busy||running||!statusKnown||(value==='gpu'&&!gpuAvailable)) return;
  device.value=value; device.dispatchEvent(new Event('change'));
}
pickCpu.onclick=()=>selectDevice('cpu'); pickGpu.onclick=()=>selectDevice('gpu');
for(const [id,network] of [['donateBtc','btc'],['donateEth','eth']]) {
  el(id).onclick=async (event)=>{ event.preventDefault(); try { await invoke('open_donation_explorer',{network}); } catch(e) { show('error',String(e)); } };
}
el('copy').onclick=async()=>{ try { await navigator.clipboard.writeText(log.textContent||''); } catch { show('error','Clipboard unavailable. Select and copy the log manually.'); } };
void refresh(); window.setInterval(()=>void refresh(),1000);

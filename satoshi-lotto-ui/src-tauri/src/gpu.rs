use std::{fs, io::{Read, Write}, net::{TcpListener,TcpStream,SocketAddr}, path::PathBuf, process::Command, time::{Duration,Instant}};
use serde_json::{json,Value};

static INSTALLED: std::sync::OnceLock<(PathBuf,PathBuf)> = std::sync::OnceLock::new();
pub fn configure_installed(dir:PathBuf, cache:PathBuf) { let _ = INSTALLED.set((dir,cache)); }
fn development_directory() -> PathBuf { PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../bfgminer") }
fn use_development_directory()->bool { cfg!(debug_assertions) && development_directory().join("bfgminer").is_file() }
fn directory() -> PathBuf {
    if use_development_directory() { return development_directory(); }
    INSTALLED.get().map(|(dir,_)|dir.clone()).unwrap_or_default()
}
fn gpu_sensor() -> Option<f64> {
    let mut chips=Vec::new();
    for e in fs::read_dir("/sys/class/hwmon").ok()?.flatten() {
        let p=e.path();
        if fs::read_to_string(p.join("name")).ok().as_deref().map(str::trim)!=Some("amdgpu") {continue;}
        let mut values=Vec::new();
        for n in 1..=16 {
            if let Ok(raw)=fs::read_to_string(p.join(format!("temp{n}_input"))) {
                if let Ok(v)=raw.trim().parse::<f64>() {let t=v/1000.; if (1.0..=125.0).contains(&t){values.push(t);}}
            }
        }
        chips.push(values.into_iter().reduce(f64::max)?);
    }
    if chips.len()==1 {Some(chips[0])} else {None}
}
pub fn temperatures()->Option<(f64,f64)>{Some((super::cpu_temp()?,gpu_sensor()?))}
pub fn available()->bool { (use_development_directory() || INSTALLED.get().is_some_and(|(dir,_)| {
    dir.join("bfgminer").is_file() && dir.join("kernels/poclbm.cl").is_file() &&
    ["libbase58.so.0","libblkmaker_jansson-0.1.so.8","libblkmaker-0.1.so.8"].iter().all(|n|dir.join("lib").join(n).is_file())
})) && directory().join("bfgminer").is_file() && temperatures().is_some() && single_display() }
fn single_display()->bool {
    let Ok(entries)=fs::read_dir("/sys/bus/pci/devices") else{return false;};
    let devices:Vec<_>=entries.flatten().filter(|e|fs::read_to_string(e.path().join("class")).is_ok_and(|s|s.trim().starts_with("0x03"))).collect();
    devices.len()==1 && fs::read_to_string(devices[0].path().join("vendor")).is_ok_and(|s|s.trim()=="0x1002")
}
pub fn check()->Result<(),String>{
    if !available(){return Err("GPU requires packaged OpenCL miner, a single AMD GPU and readable CPU/GPU sensors".into());}
    for name in ["xmrig","cpuminer","bfgminer"] {
        match Command::new("pgrep").args(["-x",name]).output().map_err(|e|e.to_string())?.status.code() {
            Some(0)=>return Err(format!("Another miner is running: {name}")), Some(1)=>(),
            _=>return Err("Unable to verify other mining processes".into()),
        }
    }
    Ok(())
}
pub struct Control { addr:SocketAddr, began:Instant, phase:Instant, initialized:bool, pub cooling:bool, pub temp:Option<f64>, pub stats:Option<Value>, last:Instant }
pub fn command(address:&str,pool:&str,duty:u8)->Result<(Command,Control),String>{
    let intensity = match duty {25 => "OCL0:intensity=-2", 50 => "OCL0:intensity=0", _ => return Err("Invalid GPU mode".into())};
    let listener=TcpListener::bind("127.0.0.1:0").map_err(|e|e.to_string())?;
    let addr=listener.local_addr().map_err(|e|e.to_string())?;
    drop(listener);
    let dir=directory(); let mut cmd=Command::new(dir.join("bfgminer"));
    if use_development_directory() {
        cmd.current_dir(&dir);
    } else {
        let (_,cache)=INSTALLED.get().ok_or("GPU resources not configured")?;
        let work=cache.join("bfgminer");
        fs::create_dir_all(&work).map_err(|e|e.to_string())?;
        let kernels=dir.join("kernels");
        cmd.current_dir(work).arg("--kernel-path").arg(format!("{}/",kernels.display()));
    }
    cmd.env("RUSTICL_ENABLE","radeonsi").args(["--no-default-config","--no-local-bitcoin","-S","opencl:auto","--set-device",intensity,"--set-device","OCL0:threads=1","--api-listen","--api-allow","W:127.0.0.1","--api-port",&addr.port().to_string(),"-o",pool,"-u",address,"-p","x","--log","5"]);
    let now=Instant::now(); Ok((cmd,Control{addr,began:now,phase:now,initialized:false,cooling:true,temp:None,stats:None,last:now}))
}
impl Control {
    fn api(&self,command:&str,param:Option<&str>)->Result<Value,String>{
        let timeout=Duration::from_millis(250);
        let mut sock=TcpStream::connect_timeout(&self.addr,timeout).map_err(|e|e.to_string())?;
        sock.set_read_timeout(Some(timeout)).map_err(|e|e.to_string())?; sock.set_write_timeout(Some(timeout)).map_err(|e|e.to_string())?;
        let req=match param{Some(p)=>json!({"command":command,"parameter":p}),None=>json!({"command":command})};
        sock.write_all(req.to_string().as_bytes()).map_err(|e|e.to_string())?;
        let mut data=Vec::new();let mut buf=[0u8;4096];let start=Instant::now();
        loop { if start.elapsed()>timeout || data.len()>131072{return Err("GPU API response timeout/size".into());} let n=sock.read(&mut buf).map_err(|e|e.to_string())?;if n==0{break;}if let Some(i)=buf[..n].iter().position(|b|*b==0){data.extend_from_slice(&buf[..i]);break;}data.extend_from_slice(&buf[..n]); }
        let v:Value=serde_json::from_slice(&data).map_err(|e|e.to_string())?;
        if !matches!(v["STATUS"][0]["STATUS"].as_str(),Some("S"|"I")){return Err("GPU API rejected command".into());} Ok(v)
    }
    fn device(&self)->Result<Value,String>{let v=self.api("devs",None)?;let ds=v["DEVS"].as_array().ok_or("No GPU devices")?;if ds.len()!=1||ds[0]["Name"]!="OCL"||ds[0]["PGA"].as_u64()!=Some(0){return Err("Expected exactly one OpenCL GPU".into());}Ok(ds[0].clone())}
    fn set(&mut self,enable:bool)->Result<(),String>{
        self.api(if enable{"pgaenable"}else{"pgadisable"},Some("0"))?;
        let expected=if enable{"Y"}else{"N"};
        if self.device()?["Enabled"].as_str()!=Some(expected){return Err("GPU state verification failed".into());}
        self.cooling=!enable;self.phase=Instant::now();Ok(())
    }
    pub fn tick(&mut self)->Result<(),String>{
        let (cpu,gpu)=temperatures().ok_or("Sensor unavailable")?;let t=cpu.max(gpu);self.temp=Some(t);
        if t>=78.0{return Err(format!("Temperature {t:.1} C >= 78 C"));}
        if !self.initialized {
            if self.began.elapsed()>Duration::from_secs(45){return Err("GPU API startup timeout".into());}
            if self.last.elapsed()<Duration::from_millis(250){return Ok(());}self.last=Instant::now();
            // Until the API is ready, the thermal cutoff is still checked.
            if self.api("devs",None).is_err(){return Ok(());}
            self.device()?;self.set(false)?;self.initialized=true;return Ok(());
        }
        if !self.cooling && t>=72.0 {self.set(false)?;}
        else if self.cooling && t<65.0 && self.phase.elapsed()>=Duration::from_secs(4) {self.set(true)?;}
        if self.last.elapsed()>=Duration::from_secs(1){
            self.last=Instant::now(); let d=self.device()?;
            if d["Enabled"].as_str()!=Some(if self.cooling{"N"}else{"Y"}){return Err("Unexpected GPU state".into());}
            let v=self.api("summary",None)?; self.stats=Some(v["SUMMARY"][0].clone());
        }
        Ok(())
    }
}

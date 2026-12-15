//! Portable Windows updater. Only the executable is replaced; the user profile is never touched.
use serde::Deserialize;
use sha2::{Digest,Sha256};
use std::{fs,io::{Read,Write,Cursor},path::{Path,PathBuf},process::Command,time::{Duration,Instant},os::windows::fs::OpenOptionsExt};
const REPO:&str="https://github.com/ztdqe/ZBrowser/releases/download";
const API:&str="https://api.github.com/repos/ztdqe/ZBrowser/releases?per_page=100";
const MAX_ZIP:usize=160*1024*1024;
const MAX_EXE:u64=100*1024*1024;
const EXE:&str="Z Browser.exe";
const PREFIX:&str=".z-update-";
const PUBLIC_KEY:&str=include_str!("../assets/update-public-key.hex");
#[derive(Debug,Clone)]
pub struct Release{pub version:String,pub notes:String,pub size:u64,digest:Option<String>,signed:bool}
#[derive(Debug)]
pub struct Staged{pub version:String,dir:PathBuf,digest:String,pub signed:bool,handed_off:bool}
#[derive(Deserialize)]
struct ApiRelease{tag_name:String, draft:bool, #[serde(default)] body:Option<String>, assets:Vec<Asset>}
#[derive(Deserialize)]
struct Asset{name:String,size:u64,#[serde(default)] digest:Option<String>}
fn version(s:&str)->Option<[u32;3]>{let mut p=s.split('.');let v=[p.next()?.parse().ok()?,p.next()?.parse().ok()?,p.next()?.parse().ok()?];if p.next().is_some()||format!("{}.{}.{}",v[0],v[1],v[2])!=s{return None}Some(v)}
fn zip_name(v:&str)->String{format!("ZBrowser-{v}-windows-x64.zip")}
fn hex(b:&[u8])->String{b.iter().map(|x|format!("{x:02x}")).collect::<Vec<_>>().join("")}
fn unhex(s:&str)->Option<Vec<u8>>{if !s.is_ascii()||s.len()%2!=0{return None}(0..s.len()).step_by(2).map(|i|u8::from_str_radix(&s[i..i+2],16).ok()).collect()}
fn digest(b:&[u8])->String{hex(&Sha256::digest(b))}
fn valid_digest(s:&str)->bool{s.len()==64&&s.bytes().all(|b|b.is_ascii_hexdigit())}
fn allowed(u:&url::Url)->bool{u.scheme()=="https"&&u.port_or_known_default()==Some(443)&&u.username().is_empty()&&u.password().is_none()&&matches!(u.host_str(),Some("api.github.com"|"github.com"|"release-assets.githubusercontent.com"|"objects.githubusercontent.com"|"github-releases.githubusercontent.com"))}
fn fetch(address:&str,limit:usize,mut progress:impl FnMut(u64))->Result<Vec<u8>,String>{
    let mut u=url::Url::parse(address).map_err(|_|"Некорректный адрес обновления")?;
    for _ in 0..6{
        if !allowed(&u){return Err("Недоверенный адрес обновления".into())}
        match crate::update_http::get(&u,limit,&mut progress)?{
            crate::update_http::Response::Data(data)=>return Ok(data),
            crate::update_http::Response::Redirect(location)=>{u=u.join(&location).map_err(|_|"Некорректное перенаправление")?;}
        }
    }Err("Слишком много перенаправлений".into())
}
pub fn key_ready()->bool{unhex(PUBLIC_KEY.trim()).map_or(false,|k|k.len()==32&&k.iter().any(|b|*b!=0))}
fn public_key()->Result<Vec<u8>,String>{if !key_ready(){return Err("Ключ Ed25519 не настроен. Установка обновлений заблокирована".into())}unhex(PUBLIC_KEY.trim()).ok_or("Некорректный ключ Ed25519".into())}
fn select(releases:Vec<ApiRelease>)->Option<Release>{
    let current=version(env!("CARGO_PKG_VERSION"))?;
    releases.into_iter().filter_map(|r|{if r.draft{return None}let v=r.tag_name.strip_prefix('v')?;let parsed=version(v)?;if parsed<=current{return None}let a=r.assets.iter().find(|a|a.name==zip_name(v)&&a.size>0&&a.size<=MAX_ZIP as u64)?;if !r.assets.iter().any(|a|a.name=="SHA256SUMS.txt"){return None}let signed=r.assets.iter().any(|a|a.name=="SHA256SUMS.sig");Some((parsed,Release{version:v.into(),notes:r.body.unwrap_or_default().chars().take(4000).collect(),size:a.size,digest:a.digest.clone(),signed}))}).max_by_key(|(v,_)|*v).map(|(_,r)|r)
}
pub fn check()->Result<Option<Release>,String>{let data=fetch(API,8*1024*1024,|_|{})?;let list=serde_json::from_slice(&data).map_err(|_|"Некорректный ответ GitHub")?;let selected=select(list);if let Some(r)=&selected{public_key()?;if !r.signed{return Err(format!("Версия {} опубликована без подписи Ed25519. Обновление заблокировано",r.version))}}Ok(selected)}
fn checksum(manifest:&[u8],name:&str)->Result<String,String>{let text=std::str::from_utf8(manifest).map_err(|_|"Некорректный SHA256SUMS")?;let mut matches=text.lines().filter_map(|l|{let mut p=l.split_whitespace();let hash=p.next()?;let file=p.next()?.trim_start_matches('*');if p.next().is_none()&&file==name&&valid_digest(hash){Some(hash.to_ascii_lowercase())}else{None}});let first=matches.next().ok_or("Нет SHA-256 для нужной сборки")?;if matches.next().is_some(){return Err("Дублирующаяся контрольная сумма".into())}Ok(first)}
fn is_x64_gui(bytes:&[u8])->bool{if bytes.get(..2)!=Some(b"MZ"){return false}let Some(offset)=bytes.get(0x3c..0x40).and_then(|b|b.try_into().ok()).map(u32::from_le_bytes).map(|v|v as usize)else{return false};if offset>bytes.len().saturating_sub(96){return false}bytes.get(offset..offset+6)==Some(b"PE\0\0\x64\x86")&&bytes.get(offset+24..offset+26)==Some(b"\x0b\x02")&&bytes.get(offset+92..offset+94)==Some(b"\x02\x00")}
fn target()->Result<PathBuf,String>{let exe=std::env::current_exe().map_err(|e|e.to_string())?;if exe.file_name().and_then(|n|n.to_str())!=Some(EXE){return Err("Обновление доступно только для переносимой сборки Z Browser.exe".into())}Ok(exe)}
pub fn download(r:Release,mut progress:impl FnMut(u8))->Result<Staged,String>{
    let key=public_key()?;if !r.signed{return Err("У релиза отсутствует подпись Ed25519".into())}
    let target=target()?;let dir=target.parent().ok_or("Нет папки установки")?;let stage=dir.join(format!("{PREFIX}{:032x}",rand::random::<u128>()));fs::create_dir(&stage).map_err(|_|"Нет прав записи в папку браузера")?;
    let result=(||{let base=format!("{REPO}/v{}",r.version);let name=zip_name(&r.version);let manifest=fetch(&format!("{base}/SHA256SUMS.txt"),65536,|_|{})?;
        let signature=fetch(&format!("{base}/SHA256SUMS.sig"),64,|_|{})?;
        if signature.len()!=64{return Err("Некорректная длина подписи Ed25519".into())}
        ring::signature::UnparsedPublicKey::new(&ring::signature::ED25519,&key).verify(&manifest,&signature).map_err(|_|"Подпись разработчика не совпадает. Обновление отменено")?;let signed=true;
        let expected=checksum(&manifest,&name)?;if let Some(api)=r.digest.as_deref(){if let Some(h)=api.strip_prefix("sha256:"){if !h.eq_ignore_ascii_case(&expected){return Err("Контрольные суммы GitHub не совпадают".into())}}}
        let mut last=0;let data=fetch(&format!("{base}/{name}"),MAX_ZIP,|n|{let p=((n.saturating_mul(100)/r.size).min(99)) as u8;if p>=last+5{last=p;progress(p)}})?;if data.len() as u64!=r.size||digest(&data)!=expected{return Err("SHA-256 не совпадает. Обновление отменено".into())}
        let mut archive=zip::ZipArchive::new(Cursor::new(data)).map_err(|_|"Повреждённый архив")?;if archive.file_names().filter(|n|*n==EXE).count()!=1{return Err("В архиве должен быть ровно один Z Browser.exe".into())}let mut entry=archive.by_name(EXE).map_err(|_|"В архиве отсутствует Z Browser.exe")?;if entry.size()>MAX_EXE||entry.is_dir(){return Err("Некорректный размер EXE".into())}let mut exe=Vec::new();(&mut entry).take(MAX_EXE+1).read_to_end(&mut exe).map_err(|_|"Не удалось извлечь EXE")?;if exe.len() as u64!=entry.size()||!is_x64_gui(&exe){return Err("Ожидался Windows x64 GUI EXE".into())}
        let hash=digest(&exe);let mut f=fs::OpenOptions::new().create_new(true).write(true).open(stage.join("next.exe")).map_err(|e|e.to_string())?;f.write_all(&exe).and_then(|_|f.sync_all()).map_err(|e|e.to_string())?;progress(100);Ok(Staged{version:r.version,dir:stage.clone(),digest:hash,signed,handed_off:false})})();if result.is_err(){let _=fs::remove_dir_all(&stage);}result
}
impl Drop for Staged{fn drop(&mut self){if !self.handed_off{let _=fs::remove_dir_all(&self.dir);}}}
/// All ordinary windows hold this read handle without FILE_SHARE_DELETE. Replacement cannot occur until they exit.
pub fn instance_guard()->Option<fs::File>{target().ok().and_then(|p|fs::OpenOptions::new().read(true).share_mode(1).open(p).ok())}
pub fn launch(staged:&mut Staged)->Result<(),String>{if !key_ready()||!staged.signed{return Err("Неподписанное обновление заблокировано".into())}let target=target()?;let helper=staged.dir.join("ZUpdater.exe");fs::copy(&target,&helper).map_err(|e|e.to_string())?;Command::new(&helper).arg("--z-apply-update").arg(&staged.digest).current_dir(target.parent().ok_or("Нет папки установки")?).spawn().map_err(|e|e.to_string())?;staged.handed_off=true;Ok(())}
fn move_replace(src:&Path,dst:&Path)->std::io::Result<()>{use std::os::windows::ffi::OsStrExt;#[link(name="kernel32")]extern "system"{fn MoveFileExW(a:*const u16,b:*const u16,flags:u32)->i32;}let a:Vec<_>=src.as_os_str().encode_wide().chain(Some(0)).collect();let b:Vec<_>=dst.as_os_str().encode_wide().chain(Some(0)).collect();if unsafe{MoveFileExW(a.as_ptr(),b.as_ptr(),1|8)}==0{Err(std::io::Error::last_os_error())}else{Ok(())}}
fn stage_name(s:&str)->bool{s.strip_prefix(PREFIX).map_or(false,|v|v.len()==32&&v.bytes().all(|b|b.is_ascii_hexdigit()))}
fn helper_apply(expected:&str)->Result<(),String>{
    let helper=std::env::current_exe().map_err(|e|e.to_string())?;let stage=helper.parent().ok_or("Нет папки обновления")?;if helper.file_name().and_then(|n|n.to_str())!=Some("ZUpdater.exe")||!stage.file_name().and_then(|n|n.to_str()).map_or(false,stage_name)||!valid_digest(expected){return Err("Неверный запуск модуля обновления".into())}
    let parent=stage.parent().ok_or("Нет папки браузера")?;let target=parent.join(EXE);let next=stage.join("next.exe");let backup=stage.join("previous.exe");let bytes=fs::read(&next).map_err(|e|e.to_string())?;if !is_x64_gui(&bytes)||digest(&bytes)!=expected{return Err("Подготовленный EXE повреждён".into())}drop(bytes);
    // Avoid overwriting a backup from an already attempted update.
    if backup.exists(){return Err("Обновление уже запускалось".into())}fs::copy(&target,&backup).map_err(|e|e.to_string())?;
    let start=Instant::now();loop{match move_replace(&next,&target){Ok(())=>break,Err(e)=>{if start.elapsed()>Duration::from_secs(35){let _=fs::remove_file(&backup);let _=Command::new(&target).current_dir(parent).spawn();return Err(format!("Закрой все окна Z Browser и повтори обновление. {e}"))}std::thread::sleep(Duration::from_millis(300));}}}
    let launched=Command::new(&target).current_dir(parent).spawn();let problem=match launched{Ok(mut child)=>{let start=Instant::now();loop{match child.try_wait(){Ok(Some(status))=>break Some(format!("Новая версия завершилась при запуске: {status}")),Ok(None) if start.elapsed()<Duration::from_secs(8)=>std::thread::sleep(Duration::from_millis(250)),Ok(None)=>break None,Err(e)=>break Some(e.to_string())}}},Err(e)=>Some(e.to_string())};
    if let Some(problem)=problem{move_replace(&backup,&target).map_err(|e|format!("Не удалось вернуть предыдущий EXE. Резервная копия: {}. {e}",backup.display()))?;let _=Command::new(&target).current_dir(parent).spawn();return Err(problem)}
    Ok(())
}
pub fn helper_entry()->bool{let mut args=std::env::args().skip(1);if args.next().as_deref()!=Some("--z-apply-update"){return false}if let Err(e)=helper_apply(&args.next().unwrap_or_default()){use std::os::windows::ffi::OsStrExt;#[link(name="user32")]extern "system"{fn MessageBoxW(hwnd:isize,text:*const u16,title:*const u16,flags:u32)->i32;}let wide=|s:&str|std::ffi::OsStr::new(s).encode_wide().chain(Some(0)).collect::<Vec<_>>();unsafe{MessageBoxW(0,wide(&e).as_ptr(),wide("Z Browser — обновление").as_ptr(),0x10);}}true}
#[cfg(test)]mod tests{use super::*;#[test]fn versions(){assert!(version("0.3.100")>version("0.3.99"));assert_eq!(version("0.3.013"),None);assert_eq!(version("0.3.13-beta"),None)}#[test]fn sums(){let h="a".repeat(64);let m=format!("{h}  ZBrowser-0.3.14-windows-x64.zip\n");assert_eq!(checksum(m.as_bytes(),"ZBrowser-0.3.14-windows-x64.zip").unwrap(),h);assert!(checksum(m.as_bytes(),"other.zip").is_err());assert!(checksum(format!("{m}{m}").as_bytes(),"ZBrowser-0.3.14-windows-x64.zip").is_err())}#[test]fn hosts(){assert!(allowed(&url::Url::parse(API).unwrap()));assert!(!allowed(&url::Url::parse("https://github.com.evil.example/a").unwrap()));assert!(!allowed(&url::Url::parse("http://github.com/a").unwrap()))}#[test]
fn releases(){
    let current=env!("CARGO_PKG_VERSION");
    let [major,minor,patch]=version(current).unwrap();
    let next=format!("{major}.{minor}.{}",patch.checked_add(1).unwrap());
    let higher=format!("{major}.{minor}.{}",patch.checked_add(2).unwrap());
    let release=|v:&str,draft:bool|{
        serde_json::json!({"tag_name":format!("v{v}"),"draft":draft,"assets":[
            {"name":zip_name(v),"size":10},
            {"name":"SHA256SUMS.txt","size":100},
            {"name":"SHA256SUMS.sig","size":64}
        ]})
    };
    let list=serde_json::json!([release(&higher,true),release(current,false),release(&next,false)]);
    assert_eq!(select(serde_json::from_value(list).unwrap()).unwrap().version,next);
    let list=serde_json::json!([release(current,false),release(&higher,true)]);
    assert!(select(serde_json::from_value(list).unwrap()).is_none());
}
}

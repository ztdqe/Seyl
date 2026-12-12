//! Synchronous WinHTTP transport for the update worker (never the UI thread).
//! Use Windows system proxy / TLS trust; redirects are checked by updater.rs.
use std::{ffi::c_void,ptr::{null,null_mut},sync::Mutex,time::{Duration,Instant,SystemTime,UNIX_EPOCH}};
type H=*mut c_void;
#[link(name="winhttp")]
extern "system" {
    fn WinHttpOpen(agent:*const u16,access:u32,proxy:*const u16,bypass:*const u16,flags:u32)->H;
    fn WinHttpConnect(session:H,server:*const u16,port:u16,reserved:u32)->H;
    fn WinHttpOpenRequest(connect:H,verb:*const u16,object:*const u16,version:*const u16,referer:*const u16,accept:*const *const u16,flags:u32)->H;
    fn WinHttpSetTimeouts(h:H,resolve:i32,connect:i32,send:i32,receive:i32)->i32;
    fn WinHttpSetOption(h:H,option:u32,value:*const c_void,len:u32)->i32;
    fn WinHttpSendRequest(h:H,headers:*const u16,headers_len:u32,optional:*mut c_void,optional_len:u32,total_len:u32,context:usize)->i32;
    fn WinHttpReceiveResponse(h:H,reserved:*mut c_void)->i32;
    fn WinHttpQueryHeaders(h:H,level:u32,name:*const u16,buffer:*mut c_void,len:*mut u32,index:*mut u32)->i32;
    fn WinHttpReadData(h:H,buffer:*mut c_void,len:u32,read:*mut u32)->i32;
    fn WinHttpCloseHandle(h:H)->i32;
}
const AUTOMATIC_PROXY:u32=4;
const SECURE:u32=0x00800000;
const ESCAPE_DISABLE:u32=0x00000040;
const REDIRECT_POLICY:u32=88;
const DISABLE_FEATURE:u32=63;
const DISABLE_COOKIES:u32=1;
const QUERY_STATUS_CODE:u32=19|0x20000000;
const QUERY_LOCATION:u32=33;
const QUERY_CONTENT_LENGTH:u32=5;
const QUERY_CUSTOM:u32=65535;
// One release-list check per minute, with longer server-requested backoff.
static NEXT_CHECK:Mutex<Option<Instant>>=Mutex::new(None);
pub fn begin_check()->Result<(),u64>{
    let now=Instant::now();let mut next=NEXT_CHECK.lock().unwrap_or_else(|e|e.into_inner());
    if let Some(deadline)=*next{if deadline>now{return Err(deadline.duration_since(now).as_secs().saturating_add(1))}}
    *next=now.checked_add(Duration::from_secs(60));Ok(())
}
fn extend_check_delay(seconds:u64){
    let now=Instant::now();let mut next=NEXT_CHECK.lock().unwrap_or_else(|e|e.into_inner());
    if let Some(deadline)=now.checked_add(Duration::from_secs(seconds.min(86400*30))){
        if next.map_or(true,|old|deadline>old){*next=Some(deadline);}
    }
}

struct Handle(H);
impl Drop for Handle {fn drop(&mut self){unsafe{WinHttpCloseHandle(self.0);}}}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
fn error(step:&str,host:&str)->String{
    let code=std::io::Error::last_os_error().raw_os_error().unwrap_or(0);
    let hint=match code{12002=>"тайм-аут",12007=>"DNS: имя не найдено",12029=>"не удалось подключиться",12030=>"соединение прервано",12175|12037|12038|12045=>"ошибка TLS/сертификата",12166|12167|12180=>"ошибка системного прокси/PAC",_=>"сетевая ошибка"};
    format!("GitHub ({host}): {hint}; {step}, WinHTTP {code}")
}
fn handle(h:H,step:&str,host:&str)->Result<Handle,String>{if h.is_null(){Err(error(step,host))}else{Ok(Handle(h))}}
fn ok(v:i32,step:&str,host:&str)->Result<(),String>{if v==0{Err(error(step,host))}else{Ok(())}}
fn header_with_name(h:H,level:u32,name:*const u16)->Option<String>{unsafe{
    let mut len=0u32;
    WinHttpQueryHeaders(h,level,name,null_mut(),&mut len,null_mut());
    if len==0||len>65536{return None}
    let mut buf=vec![0u16;(len as usize+1)/2];
    if WinHttpQueryHeaders(h,level,name,buf.as_mut_ptr().cast(),&mut len,null_mut())==0{return None}
    let n=buf.iter().position(|&x|x==0).unwrap_or(buf.len());String::from_utf16(&buf[..n]).ok()
}}
fn header(h:H,level:u32)->Option<String>{header_with_name(h,level,null())}
fn named_header(h:H,name:&str)->Option<String>{header_with_name(h,QUERY_CUSTOM,wide(name).as_ptr())}
fn rate_error(h:H,host:&str,status:u32)->String{
    let remaining=named_header(h,"X-RateLimit-Remaining").and_then(|v|v.trim().parse::<u64>().ok());
    let retry=named_header(h,"Retry-After").and_then(|v|v.trim().parse::<u64>().ok());
    let reset=named_header(h,"X-RateLimit-Reset").and_then(|v|v.trim().parse::<u64>().ok());
    let now=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    let reset_wait=if remaining==Some(0){reset.map(|t|t.saturating_sub(now).saturating_add(1)).unwrap_or(3600)}else{0};
    let wait=300u64.max(retry.unwrap_or(0)).max(reset_wait);
    if host=="api.github.com"{extend_check_delay(wait);}
    let reason=if remaining==Some(0){"основной лимит исчерпан"}else if retry.is_some()||status==429{"ограничение частоты запросов"}else{"доступ отклонён; причина не подтверждена"};
    let mut result=format!("GitHub ({host}): HTTP {status}, {reason}");
    if let Some(n)=remaining{result.push_str(&format!("; осталось запросов: {n}"));}else{result.push_str("; X-RateLimit-Remaining отсутствует");}
    if let Some(n)=retry{result.push_str(&format!("; Retry-After: {n} с"));}
    if host=="api.github.com"{result.push_str(&format!("; пауза перед новой проверкой: {wait} с"));}
    result
}
pub enum Response {Redirect(String),Data(Vec<u8>)}
pub fn get(url:&url::Url,limit:usize,progress:&mut impl FnMut(u64))->Result<Response,String>{
    let host=url.host_str().ok_or("Нет адреса GitHub")?;
    let user_agent=wide(concat!("ZBrowser/",env!("CARGO_PKG_VERSION")));
    let mut object=url.path().to_string();if let Some(q)=url.query(){object.push('?');object.push_str(q);}
    let accept=if host=="api.github.com"{"Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28\r\n"}else{"Accept: application/octet-stream\r\n"};
    let headers=wide(accept);
    unsafe{
        let session=handle(WinHttpOpen(user_agent.as_ptr(),AUTOMATIC_PROXY,null(),null(),0),"открытие сессии",host)?;
        ok(WinHttpSetTimeouts(session.0,12000,12000,25000,25000),"настройка тайм-аутов",host)?;
        let connect=handle(WinHttpConnect(session.0,wide(host).as_ptr(),443,0),"подключение",host)?;
        let request=handle(WinHttpOpenRequest(connect.0,wide("GET").as_ptr(),wide(&object).as_ptr(),null(),null(),null(),SECURE|ESCAPE_DISABLE),"создание запроса",host)?;
        let never=0u32;let cookies=DISABLE_COOKIES;
        ok(WinHttpSetOption(request.0,REDIRECT_POLICY,(&never as *const u32).cast(),4),"защита перенаправлений",host)?;
        ok(WinHttpSetOption(request.0,DISABLE_FEATURE,(&cookies as *const u32).cast(),4),"отключение cookies",host)?;
        let start=Instant::now();
        ok(WinHttpSendRequest(request.0,headers.as_ptr(),(headers.len()-1) as u32,null_mut(),0,0,0),"отправка запроса",host)?;
        ok(WinHttpReceiveResponse(request.0,null_mut()),"получение ответа",host)?;
        let mut status=0u32;let mut len=4u32;
        ok(WinHttpQueryHeaders(request.0,QUERY_STATUS_CODE,null(),(&mut status as *mut u32).cast(),&mut len,null_mut()),"HTTP-статус",host)?;
        if matches!(status,301|302|303|307|308){return Ok(Response::Redirect(header(request.0,QUERY_LOCATION).ok_or("GitHub: нет адреса перенаправления")?))}
        if status!=200{return Err(match status{403|429=>rate_error(request.0,host,status),404=>format!("GitHub ({host}): HTTP 404, релиз/файл не найден"),407=>"GitHub: HTTP 407, системный прокси требует авторизацию".into(),_=>format!("GitHub ({host}): HTTP {status}")})}
        if header(request.0,QUERY_CONTENT_LENGTH).and_then(|s|s.parse::<usize>().ok()).map_or(false,|n|n>limit){return Err("Файл обновления слишком большой".into())}
        let mut data=Vec::new();let mut buf=[0u8;65536];
        loop{
            if start.elapsed()>Duration::from_secs(180){return Err("GitHub: превышено время загрузки".into())}
            let mut n=0u32;ok(WinHttpReadData(request.0,buf.as_mut_ptr().cast(),buf.len() as u32,&mut n),"чтение ответа",host)?;
            if n==0{break}if n as usize>buf.len()||data.len()+n as usize>limit{return Err("Файл обновления слишком большой".into())}
            data.extend_from_slice(&buf[..n as usize]);progress(data.len() as u64);
        }
        Ok(Response::Data(data))
    }
}

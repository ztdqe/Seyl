use serde::{Deserialize, Serialize};
use crate::{opera, vault, oauth, default_browser, local_file};
use base64::{Engine,engine::general_purpose::STANDARD};
use std::{collections::HashSet, cell::{Cell, RefCell}, rc::Rc};
use webview2_com::{WebResourceRequestedEventHandler, take_pwstr, Microsoft::Web::WebView2::Win32::*};
use windows::{core::{PCWSTR,PWSTR,w,Interface},Win32::System::Com::IStream};
use zeroize::Zeroizing;
use std::{fs, path::PathBuf, time::{Duration, Instant}};
use tao::{dpi::LogicalSize, event::{Event, WindowEvent}, event_loop::{ControlFlow, EventLoopBuilder, EventLoopProxy}, window::{Fullscreen, Icon, Theme, Window, WindowBuilder, ResizeDirection}};
use url::Url;
use wry::dpi::{PhysicalPosition, PhysicalSize};
use wry::{MemoryUsageLevel, NewWindowResponse, PageLoadEvent, Rect, WebContext, WebView, WebViewBuilder, WebViewExtWindows, WebViewBuilderExtWindows};

const WALLPAPER_INPUT_LIMIT:u64=12*1024*1024;
const WALLPAPER_STORED_LIMIT:u64=1024*1024;
fn read_wallpaper_bytes(path:&std::path::Path,limit:u64)->Result<Vec<u8>,String>{
    use std::io::Read;
    let file=fs::File::open(path).map_err(|_|"Не удалось открыть изображение")?;
    let meta=file.metadata().map_err(|_|"Не удалось прочитать изображение")?;
    if !meta.is_file()||meta.len()==0||meta.len()>limit{return Err("Выбери растровое изображение до 12 МБ".into())}
    let mut bytes=Vec::new();
    file.take(limit+1).read_to_end(&mut bytes).map_err(|_|"Не удалось прочитать изображение")?;
    if bytes.is_empty()||bytes.len() as u64>limit{return Err("Выбери растровое изображение до 12 МБ".into())}
    Ok(bytes)
}
fn normalize_wallpaper(bytes:&[u8])->Result<Vec<u8>,String>{
    use image::{ImageFormat,ImageReader,imageops::FilterType};
    use std::io::Cursor;
    let reader=||ImageReader::new(Cursor::new(bytes)).with_guessed_format()
        .map_err(|_|"Не удалось определить формат файла".to_owned());
    let probe=reader()?;
    if !matches!(probe.format(),Some(ImageFormat::Png|ImageFormat::Jpeg|ImageFormat::WebP)){
        return Err("Поддерживаются только PNG, JPEG и WebP".into());
    }
    let (width,height)=probe.into_dimensions().map_err(|_|"Не удалось прочитать размеры изображения")?;
    if width>8192||height>8192||u64::from(width)*u64::from(height)>20_000_000{
        return Err("Максимум 20 мегапикселей и 8192 пикселя по каждой стороне".into());
    }
    let mut image=reader()?;
    let mut limits=::image::Limits::default();
    limits.max_image_width=Some(8192);limits.max_image_height=Some(8192);limits.max_alloc=Some(96*1024*1024);
    image.limits(limits);
    let decoded=image.decode().map_err(|_|"Не удалось декодировать изображение")?;
    let resized=if width>1920||height>1080{decoded.resize(1920,1080,FilterType::Triangle)}else{decoded}.into_rgb8();
    for quality in [84,70,55]{
        let mut jpeg=Vec::new();
        ::image::codecs::jpeg::JpegEncoder::new_with_quality(&mut jpeg,quality)
            .encode_image(&resized).map_err(|_|"Не удалось подготовить обои")?;
        if jpeg.len() as u64<=WALLPAPER_STORED_LIMIT{return Ok(jpeg)}
    }
    Err("Не удалось уменьшить изображение".into())
}
const TOP: f64 = 108.0;
const TRANSLATOR_HEADER: f64 = 40.0;
const SIDE: f64 = 54.0;
const DRAWER: f64 = 340.0;
const LINK_ROUTING: &str = include_str!("../assets/link-routing.js");
const SEARCH_THEME: &str = include_str!("../assets/search-theme.js");
const MEMORY_GUARD: &str = include_str!("../assets/memory-guard.js");
const VIDEO_PIP: &str = include_str!("../assets/video-pip.js");
const TELEGRAM: &str = "https://t.me/SeylWeb";
const DONATE: &str = "https://pay.cloudtips.ru/p/2ae9578e";
const HOME: &str = "z://newtab";
const UI: &str = include_str!("../assets/shell.html");
const MAX_TABS: usize = 100;
const MAX_HISTORY: usize = 10000;

#[derive(Clone, Serialize, Deserialize)]
pub(crate) struct Entry { pub title: String, pub url: String, #[serde(default)] pub folder: String, #[serde(default)] pub visited: u64, #[serde(default)] pub pinned: bool }
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
struct AdSettings { enabled: bool, exceptions: Vec<String>, custom:std::collections::HashMap<String,Vec<String>> }
impl Default for AdSettings { fn default()->Self { Self{enabled:true,exceptions:Vec::new(),custom:Default::default()} } }
fn default_shortcuts()->Vec<Entry>{[("YouTube","https://www.youtube.com/"),("Roblox","https://www.roblox.com/"),("GitHub","https://github.com/"),("Google","https://www.google.com/")].iter().map(|(title,url)|Entry{title:title.to_string(),url:url.to_string(),folder:String::new(),visited:0,pinned:false}).collect()}
fn default_sidebar()->Vec<String>{["quick","bookmarks","history","ads","chat","private","lock_browser","telegram","donate","settings"].iter().map(|s|s.to_string()).collect()}
#[derive(Clone, Serialize, Deserialize)]
struct SessionTab { title:String, url:String, #[serde(default)] pinned:bool, #[serde(default)] muted:bool, #[serde(default)] favicon:String }
impl SessionTab {
    fn restored_icon(&self)->String { if self.favicon.len()<=16384 && self.favicon.starts_with("data:image/png;base64,"){self.favicon.clone()}else{String::new()} }
}
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Profile { bookmarks: Vec<Entry>, history: Vec<Entry>, auto_sleep: bool, memory_mode: String, last_active_index: Option<usize>, open_tabs: Vec<SessionTab>, shortcuts: Vec<Entry>, sidebar: Vec<String>, sidebar_hidden: bool, ad: AdSettings, tab_sounds: bool, auto_translate_sites: Vec<String>, theme: String, startup_animation: bool, new_tab_logo: bool, password_save: bool, closed: Vec<Entry>, site_theme: String, #[serde(default)] theme_revision: u8, startup_minimized: bool, restore_session: bool, site_exceptions: Vec<String>, #[serde(default)] site_forced: Vec<String>, animations: String, display_name: String, avatar: String, provider: String, sound_pack: String, sound_volume: u8, #[serde(default)] sound_revision: u8, zoom: std::collections::HashMap<String,f64>, #[serde(default)] download_dir: String, ask_download: bool, #[serde(default)] download_revision:u8, downloads: Vec<DownloadRecord>, #[serde(default)] google_email: String, #[serde(default)] sidebar_revision: u8, update_auto: bool, update_download: bool }
impl Default for Profile {fn default()->Self{Self{bookmarks:Vec::new(),history:Vec::new(),auto_sleep:false,memory_mode:String::new(),last_active_index:None,open_tabs:Vec::new(),shortcuts:default_shortcuts(),sidebar:default_sidebar(),sidebar_hidden:false,ad:AdSettings::default(),tab_sounds:true,auto_translate_sites:Vec::new(),theme:"dark".into(),startup_animation:true,new_tab_logo:true,password_save:true,closed:Vec::new(),site_theme:"dark".into(),theme_revision:2,startup_minimized:false,restore_session:true,site_exceptions:Vec::new(),site_forced:Vec::new(),animations:"full".into(),display_name:String::new(),avatar:String::new(),provider:String::new(),sound_pack:"ceramic".into(),sound_volume:65,sound_revision:1,zoom:Default::default(),download_dir:String::new(),ask_download:true,download_revision:1,downloads:Vec::new(),google_email:String::new(),sidebar_revision:0,update_auto:true,update_download:true}}}
// Limit the native PNG before decoding and store only a small local thumbnail.
fn favicon_png(stream:&IStream)->Option<String>{
    let mut bytes=Vec::new();let mut chunk=[0u8;4096];
    loop {let mut read=0u32;let hr=unsafe{stream.Read(chunk.as_mut_ptr().cast(),chunk.len() as u32,Some(&mut read))};
        if hr.is_err()||read as usize>chunk.len(){return None;}
        bytes.extend_from_slice(&chunk[..read as usize]);if bytes.len()>256*1024{return None;}if read==0||hr.0==1{break;}
    }
    let mut reader=image::ImageReader::with_format(std::io::Cursor::new(bytes),image::ImageFormat::Png);
    let mut limits=image::Limits::default();limits.max_image_width=Some(1024);limits.max_image_height=Some(1024);limits.max_alloc=Some(8*1024*1024);reader.limits(limits);
    let img=reader.decode().ok()?.thumbnail(32,32);let mut out=std::io::Cursor::new(Vec::new());img.write_to(&mut out,image::ImageFormat::Png).ok()?;
    Some(format!("data:image/png;base64,{}",STANDARD.encode(out.into_inner())))
}
fn now_ms()->u64{std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64}
// Native WebView2 preference is independent of Chromium's optional auto-dark paint mode.
#[derive(Clone,PartialEq,Eq)]
struct ThemePolicy { theme:String, force:String, exceptions:Vec<String>, forced:Vec<String> }
impl ThemePolicy {
    fn from_profile(p:&Profile)->Self{Self{theme:p.theme.clone(),force:p.site_theme.clone(),exceptions:p.site_exceptions.clone(),forced:p.site_forced.clone()}}
    fn dark(&self)->bool{theme_is_dark(&self.theme)}
    fn force_for(&self,url:&str)->bool{let h=host(url);self.dark()&&web_url(url)&&!self.exceptions.contains(&h)&&(self.forced.contains(&h)||(self.force=="dark"&&!native_theme_site(url)))}
}
// These sites already have a dark UI; forcing Chromium paint inversion on top
// of it can make dark text/icons or transparent regions unreadable.
fn native_theme_site(url:&str)->bool{
    let h=host(url);let within=|d:&str|h==d||h.ends_with(&format!(".{d}"));
    (h=="www.roblox.com"||h=="roblox.com")||within("youtube.com")||within("chatgpt.com")||within("cloudtips.ru")||
    (h.starts_with("www.google.")&&Url::parse(url).map(|u|u.path()=="/search").unwrap_or(false))
}
fn theme_is_dark(theme:&str)->bool{
    if matches!(theme,"light"|"soft-light") {return false} if theme!="system" {return true}
    // Windows AppsUseLightTheme (not the taskbar/system theme). Default to light if absent.
    #[link(name="advapi32")]extern "system"{fn RegGetValueW(hkey:isize,subkey:*const u16,value:*const u16,flags:u32,kind:*mut u32,data:*mut std::ffi::c_void,size:*mut u32)->i32;}
    let key=wide(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");let name=wide("AppsUseLightTheme");let mut value=1u32;let mut size=4u32;
    unsafe{let result=RegGetValueW(0x80000001u32 as i32 as isize,key.as_ptr(),name.as_ptr(),0x10,std::ptr::null_mut(),(&mut value as *mut u32).cast(),&mut size);result==0&&value==0}
}
fn theme_background(theme:&str)->(u8,u8,u8,u8){if theme_is_dark(theme){(16,16,16,255)}else{(255,255,255,255)}}
fn configure_view(v:&WebView, theme:&str, passwords:bool){
    let mode=match theme{"light"|"soft-light"=>COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT,"system"=>COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO,_=>COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK};
    let _=v.set_background_color(theme_background(theme));
    unsafe{if let Ok(w)=v.webview().cast::<ICoreWebView2_13>(){if let Ok(p)=w.Profile(){if let Err(e)=p.SetPreferredColorScheme(mode){eprintln!("WebView2 preferred theme: {e}");}}}
    if let Ok(settings)=v.webview().Settings(){if let Ok(p)=settings.cast::<ICoreWebView2Settings4>(){let _=p.SetIsPasswordAutosaveEnabled(passwords);}}}
}
fn cdp_theme(web:&ICoreWebView2, method:&str, params:&str){
    let method_w=wide(method);let params_w=wide(params);let name=method.to_string();
    let handler=webview2_com::CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|result,_|{if let Err(e)=result{eprintln!("Chromium theme {name}: {e}");}Ok(())}));
    if let Err(e)=unsafe{web.CallDevToolsProtocolMethod(PCWSTR(method_w.as_ptr()),PCWSTR(params_w.as_ptr()),&handler)}{eprintln!("Chromium theme {method}: {e}");}
}
fn apply_page_theme(web:&ICoreWebView2,p:&ThemePolicy,url:&str){
    // The paint mode is explicit and optional. Native CSS media preference remains independent.
    cdp_theme(web,"Emulation.setAutoDarkModeOverride",if p.force_for(url){r#"{"enabled":true}"#}else{r#"{"enabled":false}"#});
    let media=if p.dark(){r#"{"features":[{"name":"prefers-color-scheme","value":"dark"}]}"#}else{r#"{"features":[{"name":"prefers-color-scheme","value":"light"}]}"#};
    cdp_theme(web,"Emulation.setEmulatedMedia",media);
}
fn attach_page_theme(v:&WebView,policy:Rc<RefCell<ThemePolicy>>,url:&str){
    let web=v.webview();apply_page_theme(&web,&policy.borrow(),url);
    // Re-evaluate the per-site exception before the new document, including redirects.
    let handler=webview2_com::NavigationStartingEventHandler::create(Box::new(move|sender,args|{if let (Some(web),Some(args))=(sender,args){unsafe{let mut uri=PWSTR::null();if args.Uri(&mut uri).is_ok(){let u=take_pwstr(uri);apply_page_theme(&web,&policy.borrow(),&u);}}}Ok(())}));
    let mut token=0i64;let _=unsafe{web.add_NavigationStarting(&handler,&mut token)};
}
fn host(url:&str)->String{Url::parse(url).ok().and_then(|u|u.host_str().map(|h|h.to_ascii_lowercase())).unwrap_or_default()}
fn protected_media_host(url:&str)->bool {
    let h=host(url);
    let domains=["youtube.com","youtu.be","music.yandex.ru","music.yandex.com","music.yandex.by","music.yandex.kz","spotify.com","soundcloud.com","vk.com","vkvideo.ru","twitch.tv","discord.com","discordapp.com","telegram.org","web.telegram.org","chatgpt.com","openai.com","meet.google.com","teams.microsoft.com","zoom.us","drive.google.com","docs.google.com","mail.google.com","outlook.live.com","notion.so","figma.com","cloudtips.ru"];
    domains.iter().any(|d|h==*d||h.ends_with(&format!(".{d}")))
}
fn realtime_host(url:&str)->bool {
    let h=host(url);
    let domains=["youtube.com","youtu.be","music.yandex.ru","music.yandex.com","music.yandex.by","music.yandex.kz","spotify.com","soundcloud.com","vk.com","vkvideo.ru","twitch.tv","discord.com","discordapp.com","telegram.org","meet.google.com","teams.microsoft.com","zoom.us"];
    domains.iter().any(|d|h==*d||h.ends_with(&format!(".{d}")))
}
fn allow_native_drop(view:&WebView,allow:bool){
    // Do not install Wry's custom file-drop handler: it replaces the native HTML drop target.
    if let Ok(c)=view.controller().cast::<ICoreWebView2Controller4>(){let _=unsafe{c.SetAllowExternalDrop(allow)};}
}
fn allowed_ad(a:&AdSettings,h:&str)->bool{a.enabled&&!a.exceptions.iter().any(|e|h==e||h.ends_with(&format!(".{e}")))}
type AdEngine=Rc<RefCell<adblock::Engine>>;
fn attach_ad_filter(view:&WebView, settings:Rc<RefCell<AdSettings>>, site:Rc<RefCell<String>>, blocked:Rc<Cell<u64>>, engine:AdEngine)->windows::core::Result<()> {
    let web=view.webview();let env=view.environment();
    unsafe {
        web.AddWebResourceRequestedFilter(w!("*"),COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL)?;
        let handler=WebResourceRequestedEventHandler::create(Box::new(move |_,args| {
            let Some(args)=args else{return Ok(())};let source=site.borrow();
            if !allowed_ad(&settings.borrow(),&host(&source)){return Ok(())}
            let mut context=COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL;args.ResourceContext(&mut context)?;
            if context==COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT{return Ok(())}
            let kind=match context{COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE=>"image",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT=>"script",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET=>"stylesheet",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT=>"font",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA=>"media",COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST|COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH=>"xmlhttprequest",_=>"other"};
            let req=args.Request()?;let mut uri=PWSTR::null();req.Uri(&mut uri)?;let url=take_pwstr(uri);if !web_url(&url){return Ok(())}let mut m=PWSTR::null();req.Method(&mut m)?;let method=take_pwstr(m);
            if !crate::adfilter::blocked(&engine.borrow(),&url,&source,kind,&method){return Ok(())}
            let response=env.CreateWebResourceResponse(None::<&IStream>,204,w!("No Content"),w!("Cache-Control: no-store\r\n"))?;
            args.SetResponse(&response)?;blocked.set(blocked.get().saturating_add(1));Ok(())
        }));
        let mut token=0i64;web.add_WebResourceRequested(&handler,&mut token)?;
    }Ok(())
}


#[derive(Clone,Serialize,Deserialize)]
struct DownloadRecord { id:u64, path:String, received:i64, total:i64, state:String, speed:f64, #[serde(default)] detail:String, #[serde(skip)] source:String }
struct ActiveDownload { record:DownloadRecord, op:ICoreWebView2DownloadOperation, updated:Instant, owner:u64, finalizing_since:Option<Instant> }
// The file may be present while reputation checks are pending, or left over from an earlier attempt.
// This is information only, never an authorization to launch or mark the download complete.
fn download_disk_note(record:&mut DownloadRecord){
    if let Ok(m)=fs::metadata(&record.path){if m.is_file(){record.detail.push_str(&format!(" Файл на диске: {:.1} МБ (не подтверждён).",m.len() as f64/1048576.0));}}
}
fn download_resume_allowed(reason:COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON)->bool{
    matches!(reason,COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED|COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_FAILED|COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_TIMEOUT|COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_DISCONNECTED|COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NETWORK_SERVER_DOWN|COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_TRANSIENT_ERROR)
}
fn wide(s:&str)->Vec<u16>{s.encode_utf16().chain(Some(0)).collect()}
type DownloadDialogs=Rc<RefCell<std::collections::VecDeque<Box<dyn FnOnce(&Window)>>>>;
// Each native download dialog belongs to a particular WebView, not the browser shell.
fn configure_download_dialog(view:&WebView){
    if let Ok(w)=view.webview().cast::<ICoreWebView2_9>(){unsafe{
        let _=w.SetDefaultDownloadDialogCornerAlignment(COREWEBVIEW2_DEFAULT_DOWNLOAD_DIALOG_CORNER_ALIGNMENT_TOP_RIGHT);
        let _=w.SetDefaultDownloadDialogMargin(windows::Win32::Foundation::POINT{x:12,y:12});
        let _=view.controller().NotifyParentWindowPositionChanged();
    }}
}
// Replace the runtime's file-type warning only for a specific user-approved save.
// This is not a SmartScreen override. Real malware/policy/security failures are still terminal.
struct DownloadTypeReview {
    token:String, message:String, args:ICoreWebView2SaveFileSecurityCheckStartingEventArgs,
    deferral:Option<ICoreWebView2Deferral>,
}
impl DownloadTypeReview {
    fn finish(mut self, allow:bool) {
        unsafe {
            // Cancel was set before the deferral was queued. Only the exact affirmative
            // answer to this review may replace the default file-type decision.
            if allow && self.args.SetSuppressDefaultPolicy(true).is_ok() {
                if self.args.SetCancelSave(false).is_err(){let _=self.args.SetCancelSave(true);}
            }
            if let Some(def)=self.deferral.take(){let _=def.Complete();}
        }
    }
}
impl Drop for DownloadTypeReview {
    fn drop(&mut self) {
        // Closing the window, locking the browser or abandoning a review is a denial.
        if let Some(def)=self.deferral.take(){unsafe{let _=self.args.SetCancelSave(true);let _=def.Complete();}}
    }
}
type DownloadTypeReviews=Rc<RefCell<std::collections::VecDeque<DownloadTypeReview>>>;
fn attach_file_type_review(view:&WebView, reviews:DownloadTypeReviews, proxy:EventLoopProxy<Msg>){
    // Older runtimes and other security mechanisms retain their default protection.
    let Ok(web)=view.webview().cast::<ICoreWebView2_26>() else{return};
    let handler=webview2_com::SaveFileSecurityCheckStartingEventHandler::create(Box::new(move|_,args|{
        let Some(args)=args else{return Ok(())};
        unsafe {
            let mut raw=PWSTR::null();args.FilePath(&mut raw)?;
            if raw.is_null(){return Ok(())}
            let path=PathBuf::from(take_pwstr(raw));
            // Restrict replacement to conventional Windows installers. Leave other
            // file types and unknown/insecure origins to the runtime's normal policy.
            let ext=path.extension().and_then(|x|x.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(),"exe"|"msi"|"msix"){return Ok(())}
            let mut raw=PWSTR::null();args.DocumentOriginUri(&mut raw)?;
            if raw.is_null(){return Ok(())}
            let origin=take_pwstr(raw);
            let Ok(url)=Url::parse(&origin)else{return Ok(())};
            if url.scheme()!="https"||url.host_str().is_none(){return Ok(())}
            let origin=url.origin().ascii_serialization();
            let name:String=path.file_name().unwrap_or_default().to_string_lossy().chars()
                .filter(|c|!c.is_control()&&!matches!(*c,'\u{202a}'..='\u{202e}'|'\u{2066}'..='\u{2069}')).take(240).collect();
            // Fail closed on abandoned reviews, and do not queue unlimited prompts.
            args.SetCancelSave(true)?;
            if reviews.borrow().len()>=8{return Ok(())}
            let deferral=args.GetDeferral()?;
            let token=format!("{:032x}",rand::random::<u128>());
            let message=format!("Файл: {name}\nСтраница-источник: {origin}\nТип: .{ext}\n\nУстановщик может запускать код и изменять систему. Скачивай только если доверяешь источнику. Это разрешение относится только к типу файла, а не к результату антивирусной проверки.\n\nПродолжить скачивание?");
            reviews.borrow_mut().push_back(DownloadTypeReview{token,message,args,deferral:Some(deferral)});
            if proxy.send_event(Msg::DownloadSecurity).is_err(){let abandoned=reviews.borrow_mut().pop_back();drop(abandoned);}
        }
        Ok(())
    }));
    let mut token=0i64;
    if let Err(e)=unsafe{web.add_SaveFileSecurityCheckStarting(&handler,&mut token)}{eprintln!("File type review: {e}");}
}
fn attach_downloads(view:&WebView, owner:u64, live:Rc<RefCell<Vec<ActiveDownload>>>, settings:Rc<RefCell<(String,bool)>>, dialogs:DownloadDialogs, reviews:DownloadTypeReviews, proxy:EventLoopProxy<Msg>)->windows::core::Result<()> {
    configure_download_dialog(view);
    attach_file_type_review(view,reviews,proxy.clone());
    let w=view.webview().cast::<ICoreWebView2_4>()?;
    let handler=webview2_com::DownloadStartingEventHandler::create(Box::new(move |_,args|{let Some(args)=args else{return Ok(())};unsafe{
        args.SetHandled(true)?; // Z owns the progress UI, including while the save picker is open.
        let op=args.DownloadOperation()?;let mut path=PWSTR::null();args.ResultFilePath(&mut path)?;let mut target=PathBuf::from(take_pwstr(path));let (dir,ask)=settings.borrow().clone();
        let mut uri=PWSTR::null();let source=if op.Uri(&mut uri).is_ok(){take_pwstr(uri)}else{String::new()};
        if target.extension().and_then(|v|v.to_str()).map(|v|v.eq_ignore_ascii_case("crx")).unwrap_or(false) || crate::extensions::store_download(&source){
            args.SetHandled(true)?;args.SetCancel(true)?;
            let id=crate::extensions::download_id(&source,&target).unwrap_or_default();let _=proxy.send_event(Msg::CrxRequest(id));return Ok(())
        }
        if !dir.is_empty(){if let Some(n)=target.file_name(){let folder=PathBuf::from(dir);if folder.is_dir(){target=folder.join(n);}}}
        if ask {
            // Return from WebView2's event callback before opening a modal file picker.
            let def=args.GetDeferral()?;let live=live.clone();let events=proxy.clone();
            dialogs.borrow_mut().push_back(Box::new(move|parent_window|{
                let name=target.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let mut dialog=rfd::FileDialog::new().set_parent(parent_window).set_file_name(&name);if let Some(parent)=target.parent(){dialog=dialog.set_directory(parent);}
                let result=if let Some(p)=dialog.save_file(){register_download(&args,op,p,source,owner,&live,&events)}else{args.SetCancel(true)};
                if result.is_err(){let _=args.SetCancel(true);}let _=def.Complete();
            }));let _=proxy.send_event(Msg::DownloadDialog);
        }else{
            let original=target.clone();let stem=original.file_stem().unwrap_or_default().to_string_lossy();let ext=original.extension().map(|x|format!(".{}",x.to_string_lossy())).unwrap_or_default();let mut n=1;
            while target.exists()||live.borrow().iter().any(|d|d.record.path==target.to_string_lossy().as_ref()){target=original.with_file_name(format!("{stem} ({n}){ext}"));n+=1;if n>10000{args.SetCancel(true)?;return Ok(())}}
            register_download(&args,op,target,source,owner,&live,&proxy)?;
        }
        Ok(())
    }}));let mut token=0;unsafe{w.add_DownloadStarting(&handler,&mut token)}
}
fn register_download(args:&ICoreWebView2DownloadStartingEventArgs,op:ICoreWebView2DownloadOperation,target:PathBuf,source:String,owner:u64,live:&Rc<RefCell<Vec<ActiveDownload>>>,proxy:&EventLoopProxy<Msg>)->windows::core::Result<()> {
    unsafe{
        // Preserve the runtime-selected destination unless the user actually changed it.
        let mut original=PWSTR::null();args.ResultFilePath(&mut original)?;
        if PathBuf::from(take_pwstr(original))!=target {
            args.SetResultFilePath(PCWSTR(wide(&target.to_string_lossy()).as_ptr()))?;
        }
        // Suppress the default progress UI without changing the runtime security policy.
        args.SetHandled(true)?;
        let id=now_ms().max(live.borrow().iter().map(|d|d.record.id.saturating_add(1)).max().unwrap_or(0));let mut total=0;let _=op.TotalBytesToReceive(&mut total);
        live.borrow_mut().push(ActiveDownload{record:DownloadRecord{id,path:target.to_string_lossy().into_owned(),received:0,total,state:"loading".into(),speed:0.0,detail:String::new(),source},op,updated:Instant::now(),owner,finalizing_since:None});let _=proxy.send_event(Msg::DownloadStarted(id));
        Ok(())
    }
}
fn attach_accelerators(view:&WebView,proxy:EventLoopProxy<Msg>){
    let controller=view.controller();let handler=webview2_com::AcceleratorKeyPressedEventHandler::create(Box::new(move|_,args|{let Some(a)=args else{return Ok(())};unsafe{
        let mut kind=COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN;let mut key=0u32;a.KeyEventKind(&mut kind)?;a.VirtualKey(&mut key)?;
        if kind!=COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN{return Ok(())}
        if key==0x7a{let mut status=COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();a.PhysicalKeyStatus(&mut status)?;a.SetHandled(true)?;if !status.WasKeyDown.as_bool(){let _=proxy.send_event(Msg::Ui(r#"{"action":"fullscreen"}"#.into()));}return Ok(())}
        #[link(name="user32")]extern "system"{fn GetAsyncKeyState(key:i32)->i16;}
        if GetAsyncKeyState(0x11)<0&&GetAsyncKeyState(0x12)>=0 {let shift=GetAsyncKeyState(0x10)<0;let action=match(key,shift){(0x54,true)=>"restore",(0x30,false)=>"zoom_reset",(0x4a,false)=>"open_downloads",(0x4f,false)=>"open_local_file",_=>""};if !action.is_empty(){a.SetHandled(true)?;let mut status=COREWEBVIEW2_PHYSICAL_KEY_STATUS::default();a.PhysicalKeyStatus(&mut status)?;if action!="open_local_file"||!status.WasKeyDown.as_bool(){let _=proxy.send_event(Msg::Ui(serde_json::json!({"action":action}).to_string()));}}}
        Ok(())
    }}));let mut token=0;let _=unsafe{controller.add_AcceleratorKeyPressed(&handler,&mut token)};
}

// Add a real native item only for non-editable selected text. Do not send text until clicked.
fn attach_translate_menu(view:&WebView,id:u64,generation:u64,proxy:EventLoopProxy<Msg>)->windows::core::Result<()> {
    let web=view.webview().cast::<ICoreWebView2_11>()?;
    let env=view.environment().cast::<ICoreWebView2Environment9>()?;
    let item=unsafe{env.CreateContextMenuItem(w!("Перевести в Google Translate"),None::<&IStream>,COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND)?};
    let selected=Rc::new(RefCell::new(String::new()));let current=selected.clone();
    let clicked=webview2_com::CustomItemSelectedEventHandler::create(Box::new(move|_,_|{let text=std::mem::take(&mut *current.borrow_mut());if !text.is_empty(){let _=proxy.send_event(Msg::TranslateSelection(id,generation,text));}Ok(())}));
    let mut click_token=0;unsafe{item.add_CustomItemSelected(&clicked,&mut click_token)?;}
    let handler=webview2_com::ContextMenuRequestedEventHandler::create(Box::new(move|_,args|{let Some(args)=args else{return Ok(())};selected.borrow_mut().clear();unsafe{
        let target=args.ContextMenuTarget()?;let mut has=Default::default();let mut editable=Default::default();target.HasSelection(&mut has)?;target.IsEditable(&mut editable)?;
        if !has.as_bool()||editable.as_bool(){return Ok(())}
        let mut raw=PWSTR::null();target.SelectionText(&mut raw)?;if raw.is_null(){return Ok(())}let text=take_pwstr(raw);let text:String=text.trim().chars().take(2000).collect();if text.is_empty(){return Ok(())}
        let items=args.MenuItems()?;let mut count=0;items.Count(&mut count)?;items.InsertValueAtIndex(count,&item)?;*selected.borrow_mut()=text;
    }Ok(())}));let mut token=0;unsafe{web.add_ContextMenuRequested(&handler,&mut token)}
}
// Auxiliary surfaces cannot initiate downloads: open a preview as a full tab for that.
fn deny_aux_downloads(view:&WebView)->windows::core::Result<()> {
    let web=view.webview().cast::<ICoreWebView2_4>()?;
    let handler=webview2_com::DownloadStartingEventHandler::create(Box::new(move|_,args|{if let Some(args)=args{unsafe{args.SetHandled(true)?;args.SetCancel(true)?;}}Ok(())}));let mut token=0;unsafe{web.add_DownloadStarting(&handler,&mut token)}
}
#[derive(Deserialize)]
struct Command { action: String, #[serde(default)] value: String, #[serde(default)] id: u64 }
#[derive(Debug)]
enum Msg { PipResult(u64,u64,String), UpdateChecked(Result<Option<crate::updater::Release>,String>), UpdateProgress(u8), UpdateReady(Result<crate::updater::Staged,String>), Favicon(u64,u64,String,String,String), PageFocus(u64,u64), FullscreenChanged(u64,u64), Ui(String), Loaded(u64, u64, String), Title(u64, u64, String), Popup(u64,u64,String), PreviewLink(u64,u64,String,String), PreviewLoaded, TranslateSelection(u64,u64,String), Link(u64,u64,String,bool,String), Language(u64,u64,String,String), OAuth(Result<(String,String,String,String),String>), ExtensionChanged(String), DownloadChanged, DownloadDialog, DownloadSecurity, DownloadStarted(u64), CrxRequest(String), CrxReady(Result<crate::extensions::Package,String>), FiltersReady(Vec<u8>,usize), Cosmetic(u64,u64,String,Vec<String>,Vec<String>), Pick(u64,u64,String,String,String) }
struct Tab { favicon:String, favicon_uri:String, opener: Option<u64>, id: u64, url: String, title: String, view: Option<WebView>, used: Instant, pinned: bool, generation: u64, muted: bool, audible: bool, guard: Rc<Cell<bool>>, media_guard: Rc<Cell<bool>>, visible: Cell<bool>, low: Cell<bool>, suspend_requested: Rc<Cell<bool>> }
#[derive(Serialize)]
struct TabUi { favicon:String, id: u64, title: String, url: String, sleeping: bool, pinned: bool, muted: bool, audible: bool }
struct LinkPreview { view:WebView, source:u64, original:String, rect:Cell<[i32;4]>, pinned:bool }
struct Browser {
    translator:Option<WebView>, preview:Option<LinkPreview>,
    update_phase:String, update_status:String, update_offer:Option<crate::updater::Release>, update_staged:Option<crate::updater::Staged>, update_busy:bool, update_percent:u8, update_exit:bool,
    tabs: Vec<Tab>, active: u64, next: u64, shell: WebView, context: WebContext, _shell_context: WebContext, extension_view: Option<WebView>, extensions: Rc<RefCell<Vec<ICoreWebView2BrowserExtension>>>, downloads_live: Rc<RefCell<Vec<ActiveDownload>>>, download_settings: Rc<RefCell<(String,bool)>>, download_dialogs:DownloadDialogs, download_reviews:DownloadTypeReviews, active_download_review:Option<DownloadTypeReview>, consent: Option<(u64,String,String,windows_future::IAsyncOperation<windows::Security::Credentials::UI::UserConsentVerificationResult>)>,
    profile: Profile, file: PathBuf, window: Window, proxy: EventLoopProxy<Msg>, panel: String, theme_policy:Rc<RefCell<ThemePolicy>>,
    autostart_registered: bool, status: String, focused: bool, dirty: bool, private: bool, chat: Option<WebView>, chat_open: bool, ad_settings: Rc<RefCell<AdSettings>>, blocked: Rc<Cell<u64>>, ad_errors: bool, ad_engine:AdEngine, ad_list_count:usize, ad_updating:bool, picker:Option<(u64,u64,String)>, last_private: Option<Instant>, translated: HashSet<(u64,String)>, last_restore: Option<Instant>, secondary: bool, oauth_busy: bool, locked: bool, lock_enabled: bool, last_unlock: Option<Instant>, download_notice: Option<(u64,Instant)>, overlay_rects: Vec<[i32;4]>, zoom_notice: Option<Instant>, pending_transfer: Option<(u64,PathBuf,Instant)>, installing: bool, exit_after_transfer: bool, modal_open: bool, chrome_edit: bool, browser_fullscreen: bool, video_fullscreen: Option<u64>, suppress_video_fullscreen: Option<u64>, shell_hidden: Cell<bool>,
}
// Permit registered-style external URI schemes to reach the runtime's own confirmation dialog.
// Local files have a separate explicit navigation policy; script and sensitive shell protocols remain disallowed.
fn external_uri(s:&str)->bool{
    if s.len()>16384||s.chars().any(|c|c.is_control()){return false}
    let Ok(u)=Url::parse(s)else{return false};let scheme=u.scheme();
    if matches!(scheme,"http"|"https"|"file"|"javascript"|"vbscript"|"data"|"blob"|"about"|"z"|"shell"|"search"|"search-ms"|"ms-msdt"|"ms-appinstaller"|"ms-officecmd"|"ms-settings"|"edge"|"microsoft-edge"|"chrome"|"devtools"){return false}
    let external=matches!(scheme,"mailto"|"tel"|"sms"|"roblox-player"|"roblox"|"steam"|"discord"|"tg"|"zoommtg"|"vscode"|"x-github-desktop-auth"|"x-github-client"|"slack"|"msteams"|"spotify")||s.split_once(':').map(|(_,tail)|tail.starts_with("//")).unwrap_or(false);
    external
}
pub(crate) fn web_url(s: &str) -> bool { Url::parse(s).map(|u| matches!(u.scheme(), "http" | "https") && u.host_str().is_some()).unwrap_or(false) }
fn address(s: &str) -> Option<String> {
    let s = s.trim(); if s.is_empty() || s.len() > 8192 { return None; }
    if s == HOME || s == "about:blank" { return Some(HOME.into()); }
    if web_url(s) { return Some(s.into()); }
    if let Some(result)=local_file::input(s,false){return result.ok();}
    if s.contains("://") { return None; }
    if !s.chars().any(char::is_whitespace) && (s.contains('.') || s.starts_with("localhost")) {
        let candidate = format!("{}://{s}", if s.starts_with("localhost") || s.starts_with("127.0.0.1") {"http"} else {"https"});
        if web_url(&candidate) { return Some(candidate); }
    }
    let mut u = Url::parse("https://www.google.com/search").ok()?; u.query_pairs_mut().append_pair("q", s).append_pair("udm","14"); Some(u.to_string())
}
fn safe_preview_url(s:&str)->bool{ s.len()<=8192 && web_url(s) && Url::parse(s).map(|u|u.username().is_empty()&&u.password().is_none()).unwrap_or(false) }
fn translation_url(s:&str,automatic:bool)->Option<String>{
    let source=Url::parse(s).ok()?;let h=source.host_str()?;
    if !web_url(s)||!source.username().is_empty()||source.password().is_some()||h=="translate.google.com"||h.ends_with(".translate.goog")||h=="translate.goog"||h=="localhost"||!h.contains('.')||h.parse::<std::net::IpAddr>().is_ok(){return None;}
    if automatic&&(source.query().is_some()||source.fragment().is_some()){return None;}
    let mut target=Url::parse("https://translate.google.com/translate").ok()?;target.query_pairs_mut().append_pair("sl","auto").append_pair("tl","ru").append_pair("u",s);Some(target.to_string())
}
fn bounds(window: &Window, chrome: bool, whole: bool) -> Rect {
    let size = window.inner_size(); let top = (TOP * window.scale_factor()).round() as u32;
    let (y, h) = if whole { (0, size.height) } else if chrome { (0, top.min(size.height)) } else { (top.min(size.height), size.height.saturating_sub(top)) };
    Rect { position: PhysicalPosition::new(0, y as i32).into(), size: PhysicalSize::new(size.width.max(1), h.max(1)).into() }
}
fn content_bounds(window:&Window,left:f64,right:f64)->Rect{
    let size=window.inner_size();let scale=window.scale_factor();let x=(left*scale).round() as u32;let r=(right*scale).round() as u32;let y=(TOP*scale).round() as u32;
    Rect{position:PhysicalPosition::new(x as i32,y as i32).into(),size:PhysicalSize::new(size.width.saturating_sub(x+r).max(1),size.height.saturating_sub(y).max(1)).into()}
}
fn chat_bounds(window:&Window)->Rect{
    let size=window.inner_size();let scale=window.scale_factor();let w=((size.width as f64/scale)*0.43).clamp(300.0,480.0);let left=(size.width as f64/scale-w).max(0.0);content_bounds(window,left,0.0)
}
fn translator_bounds(window:&Window)->Rect{
    let size=window.inner_size();let scale=window.scale_factor();let w=((size.width as f64/scale)*0.43).clamp(300.0,480.0);let x=((size.width as f64/scale-w).max(0.0)*scale).round() as u32;
    let y=((TOP+TRANSLATOR_HEADER)*scale).round() as u32;
    Rect{position:PhysicalPosition::new(x as i32,y as i32).into(),size:PhysicalSize::new(size.width.saturating_sub(x).max(1),size.height.saturating_sub(y).max(1)).into()}
}
impl Browser {


    fn request_vault_reveal(&mut self,id:u64){
        if self.private||self.panel!="passwords"||self.consent.is_some(){return}
        let entry=match vault::list(&self.vault_path()).ok().and_then(|v|v.into_iter().find(|e|e.id==id)){Some(e)=>e,None=>{self.status="Запись не найдена".into();return}};
        use windows::{core::HSTRING,Win32::{Foundation::HWND,System::WinRT::{RoGetActivationFactory,IUserConsentVerifierInterop}}};
        use windows::Security::Credentials::UI::UserConsentVerificationResult;
        #[link(name="user32")]extern "system"{fn GetAncestor(hwnd:isize,flags:u32)->isize;}
        let result=unsafe{RoGetActivationFactory::<IUserConsentVerifierInterop>(&HSTRING::from("Windows.Security.Credentials.UI.UserConsentVerifier")).and_then(|f|f.RequestVerificationForWindowAsync::<windows_future::IAsyncOperation<UserConsentVerificationResult>>(HWND(GetAncestor(self.shell.hwnd().0 as isize,2) as *mut std::ffi::c_void),&HSTRING::from("Подтверди просмотр пароля Seyl")))};
        match result{Ok(op)=>{self.consent=Some((id,entry.origin,entry.username,op));self.status="Подтверди действие в Windows Hello".into();},Err(_)=>self.status="Просмотр недоступен: нужен поддерживаемый Windows Hello (Windows 11)".into()}
    }
    fn poll_vault_consent(&mut self){
        use windows::Security::Credentials::UI::UserConsentVerificationResult;
        let ready=self.consent.as_ref().map(|(_,_,_,op)|op.Status().map(|s|s!=windows_future::AsyncStatus::Started).unwrap_or(true)).unwrap_or(false);if !ready{return}
        let Some((id,origin,user,op))=self.consent.take()else{return};
        if self.private||self.panel!="passwords"{return}
        if op.GetResults().ok()!=Some(UserConsentVerificationResult::Verified){self.status="Подтверждение не получено".into();self.sync();return}
        match vault::get_confirmed(&self.vault_path(),id,&origin,&user){Ok(login)=>{let value=Zeroizing::new(serde_json::to_string(&login.password).unwrap_or_default());let js=Zeroizing::new(format!("window.revealVault && window.revealVault({id},{});",value.as_str()));let _=self.shell.evaluate_script(js.as_str());},Err(e)=>{self.status=e;self.sync();}}
    }

    fn poll_zoom(&mut self){let t=&self.tabs[self.index()];if let Some(v)=&t.view{let mut z=1.0; if unsafe{v.controller().ZoomFactor(&mut z)}.is_ok()&&z.is_finite()&&(0.25..=5.0).contains(&z){let h=host(&t.url);if !h.is_empty()&&(self.profile.zoom.get(&h).copied().unwrap_or(1.0)-z).abs()>0.001{self.profile.zoom.insert(h,z);self.dirty=true;self.save();self.show_zoom(z);}}}}
    fn show_zoom(&mut self,z:f64){self.zoom_notice=Some(Instant::now());let _=self.shell.evaluate_script(&format!("window.showZoom && window.showZoom({});",(z*100.0).round() as i32));}
    fn download_list(&self)->Vec<DownloadRecord>{let mut a:Vec<_>=self.downloads_live.borrow().iter().map(|d|d.record.clone()).collect();a.extend(self.profile.downloads.iter().cloned());a.sort_by(|x,y|y.id.cmp(&x.id));a}
    fn poll_downloads(&mut self){
        let mut finished=Vec::new();let mut changed=false;let mut review_notice=None;
        {
            let mut live=self.downloads_live.borrow_mut();
            for d in live.iter_mut(){unsafe{
                let mut bytes=d.record.received;let mut total=d.record.total;let mut state=COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;
                if d.op.State(&mut state).is_err(){
                    // A failed COM read is not proof of completion or cancellation.
                    d.record.speed=0.0;d.record.detail="Состояние WebView2 недоступно. Обнови статус или отмени загрузку.".into();
                    if d.record.state!="verifying"{review_notice=Some(d.record.id);}
                    d.record.state="verifying".into();download_disk_note(&mut d.record);changed=true;continue
                }
                let _=d.op.BytesReceived(&mut bytes);let _=d.op.TotalBytesToReceive(&mut total);
                let mut path=PWSTR::null();if d.op.ResultFilePath(&mut path).is_ok()&&!path.is_null(){let p=take_pwstr(path);if !p.is_empty(){d.record.path=p;}}
                let secs=d.updated.elapsed().as_secs_f64().max(0.01);d.record.speed=((bytes-d.record.received).max(0) as f64)/secs;
                d.record.received=bytes.max(0);d.record.total=total;d.updated=Instant::now();
                if state==COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED{
                    d.record.speed=0.0;
                    if PathBuf::from(&d.record.path).is_file(){d.record.state="complete".into();d.record.detail.clear();}
                    else{d.record.state="missing".into();d.record.detail="WebView2 завершил загрузку, но файл недоступен по указанному пути.".into();}
                    finished.push(d.record.clone());
                }else if state==COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED{
                    let mut reason=COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE;
                    if d.op.InterruptReason(&mut reason).is_err(){
                        if d.record.state!="verifying"{review_notice=Some(d.record.id);}
                        d.record.state="verifying".into();d.record.speed=0.0;d.record.detail="Загрузка прервана, но причина пока недоступна. Обнови статус или отмени загрузку.".into();download_disk_note(&mut d.record);changed=true;continue
                    }
                    d.record.speed=0.0;d.finalizing_since=None;
                    if reason==COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED{
                        d.record.state="paused".into();d.record.detail.clear();
                    }else if download_resume_allowed(reason) && {let mut allowed=Default::default();d.op.CanResume(&mut allowed).is_ok()&&allowed.as_bool()} {
                        if d.record.state!="interrupted"{review_notice=Some(d.record.id);}
                        d.record.state="interrupted".into();d.record.detail=format!("Загрузка прервана (код {}). Можно продолжить.",reason.0);
                    }else{
                        let (status,detail)=match reason{
                            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED=>("cancelled",if total>0&&bytes>=total{"WebView2 отменил загрузку после получения данных. Файл не подтверждён.".into()}else{String::new()}),
                            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_MALICIOUS=>("blocked","SmartScreen сообщил об угрозе. Не открывай файл.".into()),
                            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_BLOCKED_BY_POLICY=>("blocked","Загрузка запрещена политикой безопасности.".into()),
                            COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_FILE_SECURITY_CHECK_FAILED=>("security_error","Проверка безопасности завершилась ошибкой. Файл не подтверждён.".into()),
                            _=>("failed",format!("WebView2: код прерывания {}",reason.0)),
                        };
                        d.record.state=status.into();d.record.detail=detail;download_disk_note(&mut d.record);finished.push(d.record.clone());
                    }
                }else{
                    if total>0&&bytes>=total{
                        if d.record.state!="verifying"{review_notice=Some(d.record.id);}
                        let since=d.finalizing_since.get_or_insert_with(Instant::now);
                        d.record.state="verifying".into();d.record.speed=0.0;
                        d.record.detail=if since.elapsed()>=Duration::from_secs(10){"Данные получены, но движок пока не подтвердил файл. Дождись проверки или отмени загрузку.".into()}else{"Данные получены. Проверка безопасности ещё не завершена.".into()};download_disk_note(&mut d.record);
                    }else{d.record.state="loading".into();d.finalizing_since=None;d.record.detail.clear();}
                }
                changed=true;
            }}
            live.retain(|d|!finished.iter().any(|r|r.id==d.record.id));
        }
        if !finished.is_empty(){let notice=finished.iter().max_by_key(|r|r.id).map(|r|r.id);self.profile.downloads.extend(finished);self.profile.downloads.sort_by(|x,y|y.id.cmp(&x.id));self.profile.downloads.truncate(500);self.dirty=true;self.save();if let Some(id)=notice{self.show_download_notice(id);}}
        else if let Some(id)=review_notice{if self.panel!="downloads"{self.show_download_notice(id);}}
        if changed{let n=self.downloads_live.borrow().iter().filter(|d|matches!(d.record.state.as_str(),"loading"|"verifying"|"interrupted")).count();if self.panel=="downloads"{let data=serde_json::json!({"records":self.download_list(),"count":n});let _=self.shell.evaluate_script(&format!("window.updateDownloads && window.updateDownloads({data})"));}else{let _=self.shell.evaluate_script(&format!("window.updateDownloadCount && window.updateDownloadCount({n})"));}}
    }
    fn poll_metadata(&mut self){
        let mut changed=false;
        for t in &mut self.tabs {
            let mut tab_changed=false;
            let Some(v)=&t.view else{continue};
            if t.suspend_requested.get()||t.low.get(){continue;}
            let Ok(url)=v.url()else{continue};if !web_url(&url)&&!local_file::native_url(&url){continue}
            let web=v.webview();let mut title=PWSTR::null();
            unsafe{let _=web.DocumentTitle(&mut title);}
            let title=if title.is_null(){String::new()}else{take_pwstr(title)};
            if t.url!=url {t.url=url.clone();t.title=local_file::title(&url).unwrap_or_else(||host(&url));t.favicon.clear();t.favicon_uri.clear();tab_changed=true;}
            if !title.trim().is_empty(){let title:String=title.chars().take(200).collect();if t.title!=title{t.title=title;tab_changed=true;}}
            if tab_changed {changed=true;if let Some(e)=self.profile.history.iter_mut().find(|e|e.url==t.url){e.title=t.title.clone();}}
            // No favicon network lookup or history for local files.
            if self.private||local_file::is_url(&url){continue;}
            if let Ok(w)=web.cast::<ICoreWebView2_15>(){
                let mut uri=PWSTR::null();if unsafe{w.FaviconUri(&mut uri)}.is_err(){continue;}
                let uri=if uri.is_null(){String::new()}else{take_pwstr(uri)};
                if uri.is_empty()||uri==t.favicon_uri||uri.len()>65536{continue;}
                t.favicon_uri=uri.clone();
                let p=self.proxy.clone();let id=t.id;let generation=t.generation;
                let event_uri=uri.clone();let event_url=url.clone();
                let handler=webview2_com::GetFaviconCompletedHandler::create(Box::new(move|result,stream|{
                    if result.is_ok(){if let Some(stream)=stream{if let Some(icon)=favicon_png(&stream){let _=p.send_event(Msg::Favicon(id,generation,event_url,event_uri,icon));}}}Ok(())
                }));
                if unsafe{w.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG,&handler)}.is_err(){t.favicon_uri.clear();}
            }
        }
        if changed{self.dirty=true;self.save();self.sync();}
    }
    fn accept_favicon(&mut self,id:u64,generation:u64,url:String,uri:String,icon:String){
        let Some(t)=self.tabs.iter_mut().find(|t|t.id==id&&t.generation==generation&&t.url==url&&t.favicon_uri==uri&&t.view.is_some())else{return};
        if t.view.as_ref().and_then(|v|v.url().ok()).as_deref()!=Some(url.as_str()){return;}
        if t.favicon!=icon{t.favicon=icon;self.dirty=true;self.save();self.sync();}
    }
    fn update_filters(&mut self){if self.private||self.secondary||self.ad_updating||!self.profile.ad.enabled{return}self.ad_updating=true;let root=self.root().to_path_buf();let proxy=self.proxy.clone();std::thread::spawn(move||{let old=crate::adfilter::cached(&root);let (text,count)=crate::adfilter::update(&root);let bytes=if text!=old&&!text.is_empty(){crate::adfilter::engine(&text).serialize()}else{Vec::new()};let _=proxy.send_event(Msg::FiltersReady(bytes,count));});}
    fn request_cosmetic(&self,id:u64){if self.locked{return}let Some(t)=self.tabs.iter().find(|t|t.id==id)else{return};if t.suspend_requested.get(){return}let Some(v)=&t.view else{return};let Ok(url)=v.url()else{return};if !web_url(&url){return}if !allowed_ad(&self.profile.ad,&host(&url)){let _=v.evaluate_script("document.getElementById('z-ad-rules')?.remove()");return}let generation=t.generation;let proxy=self.proxy.clone();let _=v.evaluate_script_with_callback("(()=>{if(document.readyState!=='complete'||document.hidden)return null;let c=new Set(),i=new Set(),count=0;const walker=document.createTreeWalker(document.documentElement,NodeFilter.SHOW_ELEMENT);for(let n=walker.currentNode;n&&count++<20000;n=walker.nextNode()){if(c.size+i.size>=12000)break;if(n.id)i.add(n.id);for(const x of n.classList){if(c.size+i.size>=12000)break;c.add(x)}}return [location.href,[...c],[...i]]})()",move|result|{if let Ok((actual,classes,ids))=serde_json::from_str::<(String,Vec<String>,Vec<String>)>(&result){if actual==url{let _=proxy.send_event(Msg::Cosmetic(id,generation,url.clone(),classes,ids));}}});}
    fn apply_cosmetic(&self,id:u64,generation:u64,url:&str,classes:Vec<String>,ids:Vec<String>){if self.locked{return}let Some(v)=self.tabs.iter().find(|t|t.id==id&&t.generation==generation&&!t.suspend_requested.get()).and_then(|t|t.view.as_ref())else{return};if v.url().ok().as_deref()!=Some(url)||!allowed_ad(&self.profile.ad,&host(url)){return}let mut rules=crate::adfilter::selectors(&self.ad_engine.borrow(),url,classes,ids);if let Some(custom)=self.profile.ad.custom.get(&host(url)){rules.extend(custom.iter().cloned());}let rules=serde_json::json!(rules);let _=v.evaluate_script(&format!("(()=>{{if(location.href!=={})return;const rules={rules};let el=document.getElementById('z-ad-rules');const input=JSON.stringify(rules);if(el&&el.__zRuleInput===input)return;const css=rules.filter(x=>typeof x==='string'&&!/[{{}}]/.test(x)).filter(x=>{{try{{return CSS.supports('selector('+x+')')}}catch{{return false}}}}).map(x=>x+'{{display:none!important}}').join('\\n');if(el&&el.textContent===css){{el.__zRuleInput=input;return;}}if(!el){{el=document.createElement('style');el.id='z-ad-rules';(document.head||document.documentElement).append(el)}}el.textContent=css;el.__zRuleInput=input;}})()",serde_json::json!(url)));}
    fn start_picker(&mut self){if self.private||self.secondary{return}let t=&self.tabs[self.index()];let Some(v)=&t.view else{return};if !allowed_ad(&self.profile.ad,&host(&t.url)){return}let token=format!("{:032x}",rand::random::<u128>());let id=t.id;let generation=t.generation;let js=include_str!("../assets/ad-picker.js").replace("__TOKEN__",&token);let _=v.evaluate_script(&js);self.picker=Some((id,generation,token));self.panel.clear();self.status="Выбери рекламный элемент на странице. Esc — отмена.".into();}
    fn accept_picker(&mut self,id:u64,generation:u64,url:&str,token:&str,selector:&str){if self.private||self.secondary||self.locked||id!=self.active||self.picker.as_ref().map(|(i,g,t)|(*i,*g,t.as_str()))!=Some((id,generation,token))||selector.is_empty()||selector.contains(['{','}']){return}let Some(v)=self.tabs.iter().find(|t|t.id==id&&t.generation==generation&&!t.suspend_requested.get()).and_then(|t|t.view.as_ref())else{return};if v.url().ok().as_deref()!=Some(url){return}self.picker=None;let list=self.profile.ad.custom.entry(host(url)).or_default();if list.len()<100&&!list.contains(&selector.to_string()){list.push(selector.to_string());self.update_ads();self.save();self.refresh();}}
    fn poll_external(&mut self){if self.private||self.secondary||self.locked{return}let room=MAX_TABS.saturating_sub(self.tabs.len());for url in crate::external_links::receive(self.root(),room){if self.tabs.len()==1&&self.tabs[0].url==HOME{self.navigate(&url);}else{self.add(url);}self.window.set_visible(true);self.window.set_minimized(false);crate::transfer::foreground(self.parent_hwnd());self.dirty=true;self.save();self.refresh();self.focus_page();}}
    fn cancel_download_type_reviews(&mut self){
        let pending=std::mem::take(&mut *self.download_reviews.borrow_mut());
        let active=self.active_download_review.take();
        drop(active);drop(pending);
    }
    fn poll_download_type_review(&mut self){
        if self.locked {self.cancel_download_type_reviews();return}
        if self.active_download_review.is_some()||self.modal_open||!self.is_foreground(){return}
        let review=self.download_reviews.borrow_mut().pop_front();
        if let Some(review)=review{
            self.leave_video_fullscreen();self.browser_fullscreen=false;self.set_native_fullscreen();self.layout();
            let script=format!("window.reviewDownloadType && window.reviewDownloadType({},{});",serde_json::json!(review.token),serde_json::json!(review.message));
            if self.shell.evaluate_script(&script).is_ok(){self.active_download_review=Some(review);}
        }
    }
    fn decide_download_type(&mut self,value:&str){
        let Some((token,choice))=value.split_once(':')else{return};
        if !matches!(choice,"allow"|"cancel"){return}
        if self.active_download_review.as_ref().map(|r|r.token.as_str())!=Some(token){return}
        if let Some(review)=self.active_download_review.take(){review.finish(choice=="allow"&&!self.locked);}
    }
    fn download_action(&mut self,id:u64,action:&str){
        if action=="review" {
            self.poll_downloads();
            if self.downloads_live.borrow().iter().any(|d|d.record.id==id&&d.record.state=="verifying"){
                self.status="WebView2 ещё не подтвердил файл. Дождись завершения проверки или отмени загрузку; открыть неподтверждённый файл нельзя.".into();
            }else{self.status="Состояние загрузки обновлено.".into();}
            self.notify();return
        }
        if action=="drag"{if let Some(rec)=self.download_list().into_iter().find(|x|x.id==id&&x.state=="complete"){if let Err(e)=crate::file_drag::start(self.parent_hwnd(),&PathBuf::from(rec.path)){self.status=e;}}return}
        if matches!(action,"pause"|"resume"|"cancel"){
            let error={let mut live=self.downloads_live.borrow_mut();if let Some(d)=live.iter_mut().find(|d|d.record.id==id){
                if (action=="pause"&&d.record.state!="loading")||(action=="resume"&&!matches!(d.record.state.as_str(),"paused"|"interrupted")){return}
                unsafe{if action=="resume"{let mut state=COREWEBVIEW2_DOWNLOAD_STATE_IN_PROGRESS;let mut reason=COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_NONE;let mut allowed=Default::default();
                    if d.op.State(&mut state).is_ok()&&state==COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED&&d.op.InterruptReason(&mut reason).is_ok()&&download_resume_allowed(reason)&&d.op.CanResume(&mut allowed).is_ok()&&allowed.as_bool(){d.op.Resume().err().map(|e|format!("Не удалось продолжить: {e}"))}else{Some("WebView2 больше не разрешает возобновить эту загрузку.".into())}
                }else{(if action=="pause"{d.op.Pause()}else{d.op.Cancel()}).err().map(|e|format!("Действие недоступно: {e}"))}}
            }else{None}};if let Some(e)=error{self.status=e;self.notify();}return
        }
        if action=="remove"{self.profile.downloads.retain(|d|d.id!=id);self.dirty=true;return}
        if action=="retry"{if let Some(rec)=self.profile.downloads.iter().find(|d|d.id==id&&matches!(d.state.as_str(),"failed"|"cancelled")){let url=rec.source.clone();if web_url(&url){self.add(url);}else{self.status="Повтори скачивание на исходном сайте".into();}}return}
        if action=="folder"||action=="open"{if let Some(rec)=self.download_list().into_iter().find(|x|x.id==id&&x.state=="complete"){let path=PathBuf::from(rec.path);let target=if action=="folder"{path.parent().map(PathBuf::from)}else{Some(path)};if let Some(p)=target.filter(|x|if action=="open"{x.is_file()}else{x.is_dir()}){
            if action=="open"&&crate::extensions::dangerous(&p)&&!self.confirm_native("Открытие потенциально опасного файла",&format!("Этот файл может запускать код. Открывать только если доверяешь источнику:\n{}",p.display())){return}
            if action=="open"{if let Ok(u)=local_file::from_path(&p){self.open_local_tab(u);return}}
            #[link(name="shell32")]extern "system"{fn ShellExecuteW(hwnd:isize,op:*const u16,file:*const u16,params:*const u16,dir:*const u16,show:i32)->isize;}unsafe{let r=ShellExecuteW(self.parent_hwnd(),wide("open").as_ptr(),wide(&p.to_string_lossy()).as_ptr(),std::ptr::null(),std::ptr::null(),1);if r<=32{self.status="Не удалось открыть файл".into();}}}else{self.status="Файл не найден или недоступен".into();if action=="open"{if let Some(r)=self.profile.downloads.iter_mut().find(|r|r.id==id){r.state="missing".into();r.detail="Файл перемещён, удалён или недоступен.".into();self.dirty=true;}}}}}
    }
    fn parent_hwnd(&self)->isize{#[link(name="user32")]extern "system"{fn GetAncestor(hwnd:isize,flags:u32)->isize;}unsafe{GetAncestor(self.shell.hwnd().0 as isize,2)}}
    fn confirm_native(&self,title:&str,text:&str)->bool{#[link(name="user32")]extern "system"{fn MessageBoxW(hwnd:isize,text:*const u16,caption:*const u16,flags:u32)->i32;}unsafe{MessageBoxW(self.parent_hwnd(),wide(text).as_ptr(),wide(title).as_ptr(),0x00000004|0x00000030|0x00000100|0x00010000)==6}}
    fn crx_request(&mut self,id:String){if self.private||self.locked{return}if !crate::extensions::valid_id(&id){self.status="CRX не установлен: открой страницу расширения в Chrome Web Store и нажми кнопку установки Z".into();self.notify();return}if self.installing{return}self.installing=true;self.status="Проверка расширения…".into();self.notify();let proxy=self.proxy.clone();let root=self.root().join("Extensions");std::thread::spawn(move||{let _=proxy.send_event(Msg::CrxReady(crate::extensions::fetch(&root,&id)));});}
    fn crx_ready(&mut self,result:Result<crate::extensions::Package,String>){self.installing=false;match result{Err(e)=>{self.status=e;self.notify();},Ok(package)=>{if self.locked||self.private||!self.confirm_native("Установить расширение?",&format!("{} — версия {}\n\nРазрешения и доступ к сайтам:\n{}\n\nУстанавливай только если доверяешь разработчику.",package.name,package.version,package.permissions)){let _=fs::remove_dir_all(&package.folder);self.status="Установка отменена".into();self.notify();return}self.install_folder(package.folder);}}}
    fn notify(&self){let _=self.shell.evaluate_script(&format!("window.zToast && window.zToast({});",serde_json::json!(self.status)));}
    fn extension_profile(&mut self)->Option<ICoreWebView2Profile7>{
        if self.private{return None}
        if let Some(v)=self.tabs.iter().find_map(|t|t.view.as_ref()).or(self.chat.as_ref()){
            if let Ok(p)=unsafe{v.webview().cast::<ICoreWebView2_13>().and_then(|w|w.Profile()).and_then(|p|p.cast::<ICoreWebView2Profile7>())}{return Some(p)}
        }
        if self.extension_view.is_none(){match WebViewBuilder::new_with_web_context(&mut self.context).with_browser_extensions_enabled(true).with_visible(false).with_focused(false).with_url("about:blank").with_bounds(bounds(&self.window,false,false)).build_as_child(&self.window){Ok(v)=>{allow_native_drop(&v,false);let _=v.set_memory_usage_level(MemoryUsageLevel::Low);self.extension_view=Some(v)},Err(e)=>{self.status=format!("Расширения: {e}");return None}}}
        let result=unsafe{self.extension_view.as_ref()?.webview().cast::<ICoreWebView2_13>().and_then(|w|w.Profile()).and_then(|p|p.cast::<ICoreWebView2Profile7>())};match result{Ok(p)=>Some(p),Err(e)=>{self.status=format!("Обнови WebView2: {e}");None}}
    }
    fn extension_list(&self)->Vec<serde_json::Value>{let mut result=Vec::new();for e in self.extensions.borrow().iter(){unsafe{let mut id=PWSTR::null();let mut name=PWSTR::null();let mut enabled=Default::default();if e.Id(&mut id).is_ok()&&e.Name(&mut name).is_ok()&&e.IsEnabled(&mut enabled).is_ok(){result.push(serde_json::json!({"id":take_pwstr(id),"name":take_pwstr(name),"enabled":enabled.as_bool()}));}}}result}
    fn refresh_extensions(&mut self){let Some(profile)=self.extension_profile()else{return};let entries=self.extensions.clone();let proxy=self.proxy.clone();let h=webview2_com::ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move|result,list|{let mut a=entries.borrow_mut();a.clear();if result.is_ok(){if let Some(list)=list{unsafe{let mut n=0;list.Count(&mut n)?;for i in 0..n{if let Ok(e)=list.GetValueAtIndex(i){a.push(e);}}}}}let _=proxy.send_event(Msg::DownloadChanged);Ok(())}));if let Err(e)=unsafe{profile.GetBrowserExtensions(&h)}{self.status=format!("Расширения: {e}");}}
    fn extension_install(&mut self){let Some(folder)=rfd::FileDialog::new().set_title("Папка доверенного распакованного расширения").pick_folder()else{return};if !folder.join("manifest.json").is_file(){self.status="В папке нет manifest.json".into();return}self.install_folder(folder);}
    fn install_folder(&mut self,folder:PathBuf){let Some(profile)=self.extension_profile()else{self.notify();return};let proxy=self.proxy.clone();let h=webview2_com::ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move|result,_|{let _=proxy.send_event(Msg::ExtensionChanged(if result.is_ok(){"Расширение установлено".into()}else{format!("Ошибка расширения: {result:?}")}));Ok(())}));if let Err(e)=unsafe{profile.AddBrowserExtension(PCWSTR(wide(&folder.to_string_lossy()).as_ptr()),&h)}{self.status=format!("Расширения: {e}");}}
    fn extension_action(&mut self,id:&str,remove:bool){let entries=self.extensions.borrow();let found=entries.iter().find(|e|unsafe{let mut value=PWSTR::null();e.Id(&mut value).is_ok()&&take_pwstr(value)==id});if let Some(e)=found{let p=self.proxy.clone();unsafe{let result=if remove{let h=webview2_com::BrowserExtensionRemoveCompletedHandler::create(Box::new(move|r|{let _=p.send_event(Msg::ExtensionChanged(if r.is_ok(){"Расширение удалено".into()}else{"Ошибка удаления".into()}));Ok(())}));e.Remove(&h)}else{let mut enabled=Default::default();let _=e.IsEnabled(&mut enabled);let h=webview2_com::BrowserExtensionEnableCompletedHandler::create(Box::new(move|r|{let _=p.send_event(Msg::ExtensionChanged(if r.is_ok(){"Состояние расширения изменено".into()}else{"Ошибка переключения".into()}));Ok(())}));e.Enable(!enabled.as_bool(),&h)};if let Err(e)=result{self.status=e.to_string();}}}}

    fn launch_private(&mut self){if self.last_private.map(|t|t.elapsed()<Duration::from_secs(1)).unwrap_or(false){return;}self.last_private=Some(Instant::now());match std::env::current_exe().and_then(|p|std::process::Command::new(p).arg("--incognito").spawn()){Ok(_)=>{},Err(e)=>self.status=format!("Не удалось открыть инкогнито: {e}")}}
    fn toggle_chat(&mut self){
        if self.chat_open{self.chat_open=false;return;}
        self.translator.take();
        if self.chat.is_none(){
            let b=WebViewBuilder::new_with_web_context(&mut self.context).with_browser_extensions_enabled(!self.private).with_incognito(self.private).with_bounds(chat_bounds(&self.window)).with_visible(false).with_focused(false).with_background_color(theme_background(&self.profile.theme)).with_url("about:blank").with_navigation_handler(|u|web_url(&u)||u=="about:blank"||external_uri(&u));
            match b.build_as_child(&self.window){Ok(v)=>{allow_native_drop(&v,true);configure_view(&v,&self.profile.theme,!self.private&&self.profile.password_save);attach_page_theme(&v,self.theme_policy.clone(),"https://chatgpt.com/");let _=v.load_url("https://chatgpt.com/");let _=attach_downloads(&v,0,self.downloads_live.clone(),self.download_settings.clone(),self.download_dialogs.clone(),self.download_reviews.clone(),self.proxy.clone());attach_accelerators(&v,self.proxy.clone());self.chat=Some(v)},Err(e)=>{self.status=format!("ChatGPT: {e}");return;}}
        }
        self.chat_open=true;
    }
    fn valid_aux_source(&self,id:u64,generation:u64)->bool {
        !self.locked&&!self.modal_open&&self.is_foreground()&&self.active==id&&self.tabs.iter().any(|t|t.id==id&&t.generation==generation&&t.view.is_some())
    }
    fn show_translator(&mut self,text:&str){
        let mut url=Url::parse("https://translate.google.com/").expect("constant URL");
        let selected:String=text.trim().chars().take(2000).collect();
        {let mut q=url.query_pairs_mut();q.append_pair("sl","auto").append_pair("tl","ru").append_pair("op","translate");if !selected.is_empty(){q.append_pair("text",&selected);}}
        let url=url.to_string();self.chat_open=false;self.panel.clear();self.chrome_edit=false;self.browser_fullscreen=false;self.leave_video_fullscreen();
        if self.translator.is_none(){
            let builder=WebViewBuilder::new_with_web_context(&mut self.context).with_browser_extensions_enabled(!self.private).with_incognito(self.private).with_bounds(translator_bounds(&self.window)).with_visible(false).with_focused(false).with_background_color(theme_background(&self.profile.theme)).with_url("about:blank")
                .with_navigation_handler(|u|u=="about:blank"||Url::parse(&u).map(|p|p.scheme()=="https"&&matches!(p.host_str(),Some("translate.google.com"|"consent.google.com"))&&p.username().is_empty()&&p.password().is_none()).unwrap_or(false))
                .with_new_window_req_handler(|_,_|NewWindowResponse::Deny);
            match builder.build_as_child(&self.window){Ok(v)=>{allow_native_drop(&v,false);configure_view(&v,&self.profile.theme,false);if deny_aux_downloads(&v).is_err(){self.status="Не удалось защитить окно перевода".into();return}attach_page_theme(&v,self.theme_policy.clone(),&url);self.translator=Some(v)},Err(e)=>{self.status=format!("Google Translate: {e}");return;}}
        }
        if let Some(v)=&self.translator{if let Err(e)=v.load_url(&url){self.status=format!("Google Translate: {e}");}}
    }
    fn preview_rect(&self)->Option<[i32;4]>{let p=self.preview.as_ref()?;let size=self.window.inner_size();let scale=self.window.scale_factor();let r=crate::patch_logic::clamp_preview(p.rect.get(),(size.width as f64/scale) as i32,(size.height as f64/scale) as i32,if self.profile.sidebar_hidden{0}else{SIDE as i32},TOP as i32);p.rect.set(r);Some(r)}
    fn preview_visible(&self)->bool{self.preview.as_ref().map(|p| (p.pinned||p.source==self.active)&&!self.locked&&!self.modal_open&&self.active_download_review.is_none()&&!self.browser_fullscreen&&self.video_fullscreen.is_none()&&self.panel.is_empty()&&self.tabs[self.index()].view.is_some()).unwrap_or(false)}
    fn preview_ui(&self)->serde_json::Value {if !self.preview_visible(){return serde_json::Value::Null}let Some(p)=&self.preview else{return serde_json::Value::Null};serde_json::json!({"rect":self.preview_rect(),"pinned":p.pinned,"host":host(&p.view.url().ok().filter(|u|safe_preview_url(u)).unwrap_or_else(||p.original.clone()))})}
    fn sync_preview(&self){let _=self.shell.evaluate_script(&format!("window.renderLinkPreview && window.renderLinkPreview({});",self.preview_ui()));}
    fn open_preview_link(&mut self,id:u64,generation:u64,url:String,request:String){
        if !self.valid_aux_source(id,generation)||!safe_preview_url(&url){return}
        if self.browser_fullscreen||self.video_fullscreen.is_some(){return}
        self.status.clear();self.acknowledge_link(id,generation,&request);self.preview.take();self.panel.clear();
        let site=Rc::new(RefCell::new(url.clone()));let nav_site=site.clone();let preview_proxy=self.proxy.clone();
        let builder=WebViewBuilder::new_with_web_context(&mut self.context).with_browser_extensions_enabled(!self.private).with_incognito(self.private).with_bounds(bounds(&self.window,false,false)).with_visible(false).with_focused(false).with_background_color(theme_background(&self.profile.theme)).with_url("about:blank")
            .with_navigation_handler(move|u|{let ok=u=="about:blank"||safe_preview_url(&u);if ok{*nav_site.borrow_mut()=u;}ok}).with_new_window_req_handler(|_,_|NewWindowResponse::Deny)
            .with_on_page_load_handler(move|event,_|{if matches!(event,PageLoadEvent::Finished){let _=preview_proxy.send_event(Msg::PreviewLoaded);}});
        match builder.build_as_child(&self.window){Ok(v)=>{
            allow_native_drop(&v,false);configure_view(&v,&self.profile.theme,false);attach_page_theme(&v,self.theme_policy.clone(),&url);
            if deny_aux_downloads(&v).is_err(){self.status="Не удалось защитить окно просмотра".into();self.refresh();self.notify();return}
            if attach_ad_filter(&v,self.ad_settings.clone(),site,self.blocked.clone(),self.ad_engine.clone()).is_err(){self.status="Не удалось подключить блокировку рекламы к просмотру".into();self.refresh();self.notify();return}
            if let Ok(a)=v.webview().cast::<ICoreWebView2_8>(){let _=unsafe{a.SetIsMuted(true)};}
            if let Err(e)=v.load_url(&url){self.status=format!("Быстрый просмотр: {e}");self.refresh();self.notify();return}
            let size=self.window.inner_size();let scale=self.window.scale_factor();let w=(size.width as f64/scale) as i32;let h=(size.height as f64/scale) as i32;
            self.preview=Some(LinkPreview{view:v,source:id,original:url,rect:Cell::new([(w-640)/2,(h-460)/2,640,460]),pinned:false});
        },Err(e)=>{self.status=format!("Быстрый просмотр: {e}");}}
        self.refresh();if !self.status.is_empty(){self.notify();}
    }
    fn close_preview(&mut self){self.preview.take();self.refresh();self.focus_page();}
    fn open_preview_tab(&mut self){if self.tabs.len()>=MAX_TABS{self.status="Достигнут лимит вкладок".into();return}if let Some(p)=self.preview.take(){let u=p.view.url().ok().filter(|u|safe_preview_url(u)).unwrap_or(p.original);let parent=if self.tabs.iter().any(|t|t.id==p.source){p.source}else{self.active};self.add_with_opener(u,Some(parent));self.dirty=true;}}
    fn update_ads(&mut self){*self.ad_settings.borrow_mut()=self.profile.ad.clone();let i=self.index();if let Some(v)=&self.tabs[i].view{let _=v.reload();}self.dirty=true;}
    fn drawer(&self)->bool{matches!(self.panel.as_str(),"history"|"bookmarks"|"quick"|"ads"|"downloads")}

    fn wallpaper_path(&self)->PathBuf{self.root().join("new-tab-wallpaper.jpg")}
    fn sync_wallpaper(&self){
        let data=if self.private||self.secondary||self.locked{None}else{read_wallpaper_bytes(&self.wallpaper_path(),WALLPAPER_STORED_LIMIT).ok()
            .filter(|img|img.starts_with(&[0xff,0xd8,0xff]))
            .map(|img|format!("data:image/jpeg;base64,{}",STANDARD.encode(img)))};
        let _=self.shell.evaluate_script(&format!("window.setNewTabWallpaper && window.setNewTabWallpaper({});",serde_json::json!(data)));
    }
    fn choose_wallpaper(&mut self){
        if let Some(path)=rfd::FileDialog::new().set_title("Выбрать обои новой вкладки").set_parent(&self.window).add_filter("PNG, JPEG, WebP",&["png","jpg","jpeg","webp"]).pick_file(){
            let dest=self.wallpaper_path();
            self.status=match read_wallpaper_bytes(&path,WALLPAPER_INPUT_LIMIT).and_then(|bytes|normalize_wallpaper(&bytes)).and_then(|bytes|{
                let tmp=dest.with_extension("tmp");
                let result=fs::write(&tmp,bytes).and_then(|()|fs::rename(&tmp,&dest));
                if result.is_err(){let _=fs::remove_file(tmp);}
                result.map_err(|_|"Не удалось сохранить обои".to_owned())
            }){
                Ok(())=>{self.sync_wallpaper();"Обои новой вкладки сохранены".into()},
                Err(e)=>e
            };
        }
    }
    fn clear_wallpaper(&mut self){
        let result=fs::remove_file(self.wallpaper_path());
        self.status=match result{
            Ok(())=>{self.sync_wallpaper();"Обои сброшены".into()},
            Err(e) if e.kind()==std::io::ErrorKind::NotFound=>{self.sync_wallpaper();"Используется фон по умолчанию".into()},
            Err(_)=>"Не удалось сбросить обои".into(),
        };
    }
    fn root(&self)->&std::path::Path{self.file.parent().unwrap_or(std::path::Path::new("."))}
    fn lock_path(&self)->PathBuf{self.file.with_file_name("browser-lock.json")}
    fn update_lock_state(&mut self){let (enabled,locked)=crate::lock::state(&self.lock_path());let changed=self.locked!=locked||self.lock_enabled!=enabled;self.lock_enabled=enabled;self.locked=locked;if changed{if locked{self.translator.take();self.preview.take();for t in &self.tabs{if let Some(v)=&t.view{if t.media_guard.get(){let _=v.evaluate_script("if(document.pictureInPictureElement)document.exitPictureInPicture().catch(()=>{});");}}}self.leave_video_fullscreen();self.browser_fullscreen=false;self.set_native_fullscreen();self.cancel_download_type_reviews();self.panel.clear();self.consent=None;self.download_notice=None;self.overlay_rects.clear();self.modal_open=false;}else{self.wake();}self.sync_wallpaper();self.refresh();}}
    fn play_tab_sound(&self, opening:bool) {
        if !self.locked&&self.profile.tab_sounds {crate::sounds::play(&self.profile.sound_pack,opening,self.profile.sound_volume,self.root());}
    }
    fn notice_record(&self)->Option<DownloadRecord>{self.download_notice.and_then(|(id,_)|self.download_list().into_iter().find(|d|d.id==id))}
    fn show_download_notice(&mut self,id:u64){if !self.locked{self.download_notice=Some((id,Instant::now()));self.refresh();}}
    fn update_notice(&mut self){if self.locked{return}if let Some((id,since))=self.download_notice{let rec=self.notice_record();if rec.is_none()||since.elapsed()>Duration::from_secs(8)&&rec.as_ref().map(|r|!matches!(r.state.as_str(),"loading"|"paused"|"verifying"|"interrupted")).unwrap_or(true){self.download_notice=None;self.refresh();}else{let _=self.shell.evaluate_script(&format!("window.renderDownloadNotice && window.renderDownloadNotice({});",serde_json::json!(rec)));let _=id;}}}

    fn poll_audio(&mut self){
        let mut changed=false;
        for t in &mut self.tabs {
            let audible=t.view.as_ref().and_then(|v|v.webview().cast::<ICoreWebView2_8>().ok()).and_then(|audio|{let mut b=Default::default();unsafe{audio.IsDocumentPlayingAudio(&mut b).ok()?;}Some(b.as_bool())}).unwrap_or(false);
            if audible!=t.audible{t.audible=audible;changed=true;}
        }
        if changed{let data=serde_json::json!(self.tabs.iter().map(|t|(t.id,t.audible,t.muted)).collect::<Vec<_>>());let _=self.shell.evaluate_script(&format!("window.updateAudio && window.updateAudio({data});"));}
    }
    fn mute(&mut self,id:u64){
        if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){
            let next=!t.muted;
            if let Some(v)=&t.view{match v.webview().cast::<ICoreWebView2_8>().and_then(|a|unsafe{a.SetIsMuted(next)}){Ok(())=>{},Err(e)=>{self.status=format!("Не удалось изменить звук: {e}");return;}}}
            t.muted=next;
        }
    }
    fn index(&self) -> usize { self.tabs.iter().position(|t| t.id == self.active).unwrap_or(0) }
    fn save(&mut self) {
        if self.private || self.secondary || !self.dirty { return; }
        self.profile.last_active_index=Some(self.index());
        self.profile.open_tabs=self.tabs.iter().map(|t|SessionTab{title:t.title.clone(),url:t.url.clone(),pinned:t.pinned,muted:t.muted,favicon:t.favicon.clone()}).collect();
        if let Ok(data) = serde_json::to_vec_pretty(&self.profile) {
            let tmp = self.file.with_extension("tmp");
            // On Windows rename can replace a regular file. Preserve old file on failure.
            if fs::write(&tmp, data).is_ok() && fs::rename(&tmp, &self.file).is_ok() { self.dirty = false; }
        }
    }
    fn sync(&self) {
        if self.locked{let _=self.shell.evaluate_script(&format!("window.setBrowserLock && window.setBrowserLock(true,{});",serde_json::json!(self.status)));return}
        let _=self.shell.evaluate_script("window.setBrowserLock && window.setBrowserLock(false,'');");
        let tabs: Vec<_> = self.tabs.iter().map(|t| TabUi { favicon:t.favicon.clone(), id:t.id, title:t.title.clone(), url:t.url.clone(), sleeping:t.view.is_none() && t.url != HOME, pinned:t.pinned, muted:t.muted, audible:t.audible }).collect();
        let t = &self.tabs[self.index()];
        let (back, forward) = t.view.as_ref().map(|v| (v.can_go_back().unwrap_or(false), v.can_go_forward().unwrap_or(false))).unwrap_or((false,false));
        let (password_count,logins,vault_error)=if !self.private && self.panel=="passwords" {match vault::info(&self.vault_path(),&t.url){Ok((n,l))=>(n,l,String::new()),Err(e)=>(0,Vec::new(),e)}}else{(0,Vec::new(),String::new())};
        let entries=if !self.private&&self.panel=="passwords"{vault::list(&self.vault_path()).unwrap_or_default()}else{Vec::new()};
        let (google,_yandex)=oauth::available(&self.file.with_file_name("oauth.json"));
        let data = serde_json::json!({"updateVersion":env!("CARGO_PKG_VERSION"),"updateKeyReady":crate::updater::key_ready(),"updatePhase":self.update_phase,"updateStatus":self.update_status,"updateOffer":self.update_offer.as_ref().map(|r|r.version.as_str()),"updateNotes":self.update_offer.as_ref().map(|r|r.notes.as_str()),"updateSize":self.update_offer.as_ref().map(|r|r.size),"updatePercent":self.update_percent,"updateSigned":self.update_staged.as_ref().map(|r|r.signed).unwrap_or(false),"updateAuto":self.profile.update_auto,"updateAutoDownload":self.profile.update_download,"vaultEntries":entries,"siteTheme":self.profile.site_theme,"siteExcluded":self.profile.site_exceptions.contains(&host(&t.url)),"siteForced":self.theme_policy.borrow().force_for(&t.url),"siteThemeHost":host(&t.url),"animations":self.profile.animations,"displayName":self.profile.display_name,"avatar":self.profile.avatar,"provider":self.profile.provider,"googleOAuth":google,"yandexOAuth":false,"oauthBusy":self.oauth_busy,"secondary":self.secondary,"tabs":tabs,"active":self.active,"panel":self.panel,"status":self.status,"autoSleep":self.profile.auto_sleep,"memoryMode":self.profile.memory_mode,"theme":self.profile.theme,"startupAnimation":self.profile.startup_animation,"newTabLogo":self.profile.new_tab_logo,"autostartRegistered":self.autostart_registered,"startupMinimized":self.profile.startup_minimized,"restoreSession":self.profile.restore_session,"passwordSave":self.profile.password_save,"closed":if self.panel=="history" {self.profile.closed.as_slice()}else{&[]},"history":if self.panel=="history" {self.profile.history.as_slice()}else{&[]},"bookmarks":if self.panel=="bookmarks"||self.panel=="settings" {self.profile.bookmarks.as_slice()}else{&[]},"passwordCount":password_count,"logins":logins,"vaultError":vault_error,"back":back,"forward":forward,"live":self.tabs.iter().filter(|t|t.view.is_some()).count(),"starred":self.profile.bookmarks.iter().any(|e|e.url==t.url),"shortcuts":self.profile.shortcuts,"sidebar":self.profile.sidebar,"sidebarHidden":self.profile.sidebar_hidden,"private":self.private,"chatOpen":self.chat_open,"translatorOpen":self.translator.is_some(),"preview":self.preview_ui(),"adEnabled":self.profile.ad.enabled,"adSite":allowed_ad(&self.profile.ad,&host(&t.url)),"adHost":host(&t.url),"blocked":self.blocked.get(),"adError":self.ad_errors,"adListCount":self.ad_list_count,"adUpdating":self.ad_updating,"adCustomCount":self.profile.ad.custom.get(&host(&t.url)).map(Vec::len).unwrap_or(0),"tabSounds":self.profile.tab_sounds,"soundPack":self.profile.sound_pack,"soundVolume":self.profile.sound_volume,"userSoundOpen":crate::sounds::user_ready(self.root(),true),"userSoundClose":crate::sounds::user_ready(self.root(),false),"lockEnabled":self.lock_enabled,"downloadNotice":self.notice_record(),"downloadDir":self.profile.download_dir,"askDownload":self.profile.ask_download,"downloads":if self.panel=="downloads" {self.download_list()}else{Vec::new()},"extensions":if self.panel=="settings" {self.extension_list()}else{Vec::new()},"downloadCount":self.downloads_live.borrow().iter().filter(|d|matches!(d.record.state.as_str(),"loading"|"verifying"|"interrupted")).count(),"googleEmail":self.profile.google_email,"autoTranslate":self.profile.auto_translate_sites.contains(&host(&t.url))});
        let _ = self.shell.evaluate_script(&format!("window.renderZ && window.renderZ({});", data));
    }
    fn is_foreground(&self)->bool{
        #[link(name="user32")]extern "system"{fn GetForegroundWindow()->isize;fn GetAncestor(hwnd:isize,flags:u32)->isize;}
        unsafe{GetForegroundWindow()==GetAncestor(self.shell.hwnd().0 as isize,2)}
    }
    fn page_owns_focus(&self)->bool{
        #[link(name="user32")]extern "system"{fn GetFocus()->isize;fn IsChild(parent:isize,child:isize)->i32;}
        let current=unsafe{GetFocus()};
        let owns=|v:&WebView|{let h=v.hwnd().0 as isize;current==h||unsafe{IsChild(h,current)}!=0};
        self.tabs[self.index()].view.as_ref().map(&owns).unwrap_or(false)||self.chat_open&&self.chat.as_ref().map(&owns).unwrap_or(false)||self.translator.as_ref().map(&owns).unwrap_or(false)||self.preview.as_ref().filter(|_|self.preview_visible()).map(|p|owns(&p.view)).unwrap_or(false)
    }
    fn focus_page(&self){
        if self.locked||self.modal_open||self.active_download_review.is_some()||self.chrome_edit||!self.panel.is_empty()||!self.is_foreground(){return}
        #[link(name="user32")]extern "system"{fn GetFocus()->isize;fn IsChild(parent:isize,child:isize)->i32;}
        if self.chat_open{if let Some(v)=&self.chat{let h=v.hwnd().0 as isize;let current=unsafe{GetFocus()};if current==h||unsafe{IsChild(h,current)}!=0{return}}}
        for v in self.translator.iter().chain(self.preview.as_ref().filter(|_|self.preview_visible()).map(|p|&p.view)){let h=v.hwnd().0 as isize;let current=unsafe{GetFocus()};if current==h||unsafe{IsChild(h,current)}!=0{return}}
        if let Some(v)=&self.tabs[self.index()].view{let h=v.hwnd().0 as isize;let current=unsafe{GetFocus()};if current!=h&&unsafe{IsChild(h,current)}==0{let _=v.focus();}}
    }
    fn set_native_fullscreen(&self){
        let wanted=self.browser_fullscreen||self.video_fullscreen.is_some();
        if wanted!=self.window.fullscreen().is_some(){self.window.set_fullscreen(if wanted{Some(Fullscreen::Borderless(self.window.current_monitor()))}else{None});}
    }
    fn leave_video_fullscreen(&mut self){
        if let Some(id)=self.video_fullscreen.take(){self.suppress_video_fullscreen=Some(id);if let Some(v)=self.tabs.iter().find(|t|t.id==id).and_then(|t|t.view.as_ref()){let _=v.evaluate_script("if(document.fullscreenElement) document.exitFullscreen().catch(()=>{});");}}
        self.set_native_fullscreen();
    }
    fn poll_fullscreen(&mut self){
        let mut yes=Default::default();
        let contains=self.tabs[self.index()].view.as_ref().map(|v|unsafe{v.webview().ContainsFullScreenElement(&mut yes).is_ok()&&yes.as_bool()}).unwrap_or(false);
        if self.suppress_video_fullscreen==Some(self.active)&&!contains{self.suppress_video_fullscreen=None;}
        let desired=if contains&&!self.locked&&!self.modal_open&&self.active_download_review.is_none()&&self.suppress_video_fullscreen!=Some(self.active){Some(self.active)}else{None};
        if desired!=self.video_fullscreen{self.video_fullscreen=desired;if desired.is_some(){self.panel.clear();self.chrome_edit=false;}self.set_native_fullscreen();self.layout();self.focus_page();}
    }
    fn notify_webview_positions(&self){
        unsafe{let _=self.shell.controller().NotifyParentWindowPositionChanged();
            for t in &self.tabs{if let Some(v)=&t.view{let _=v.controller().NotifyParentWindowPositionChanged();}}
            if let Some(v)=&self.chat{let _=v.controller().NotifyParentWindowPositionChanged();}
            if let Some(v)=&self.translator{let _=v.controller().NotifyParentWindowPositionChanged();}
            if let Some(p)=&self.preview{let _=p.view.controller().NotifyParentWindowPositionChanged();}
        }
    }
    fn layout(&self) {
        let active=&self.tabs[self.index()];let drawer=self.drawer();let page=active.view.is_some();
        let full=!self.locked&&!self.modal_open&&self.active_download_review.is_none()&&page&&self.panel.is_empty()&&(self.browser_fullscreen||self.video_fullscreen==Some(self.active));
        if self.shell_hidden.replace(full)!=full{let _=self.shell.set_visible(!full);}
        let left=if self.profile.sidebar_hidden{0.0}else{SIDE};
        let right=if self.chat_open||self.translator.is_some(){(self.window.inner_size().width as f64/self.window.scale_factor()*0.43).clamp(300.0,480.0)}else{0.0};
        // The local shell occupies the whole parent. Native remote surfaces occupy disjoint rectangles above it.
        let _=self.shell.set_bounds(bounds(&self.window,true,true));
        for t in &self.tabs{if let Some(v)=&t.view{let visible=!self.locked&&page&&t.id==self.active;if visible{let _=v.set_bounds(if full{bounds(&self.window,false,true)}else{content_bounds(&self.window,left,right)});if let Ok(w)=v.webview().cast::<ICoreWebView2_3>(){if t.suspend_requested.replace(false){let _=unsafe{w.Resume()};}}if t.low.get(){if v.set_memory_usage_level(MemoryUsageLevel::Normal).is_ok(){t.low.set(false);}}}if t.visible.replace(visible)!=visible{if !visible{allow_native_drop(v,false);}let _=v.set_visible(visible);if visible{allow_native_drop(v,true);}}#[link(name="user32")]extern "system"{fn EnableWindow(h:isize,enable:i32)->i32;}unsafe{EnableWindow(v.hwnd().0 as isize,if self.modal_open{0}else{1});}}}
        if let Some(v)=&self.chat{let _=v.set_bounds(chat_bounds(&self.window));let _=v.set_visible(self.chat_open&&!self.locked&&!full);#[link(name="user32")]extern "system"{fn EnableWindow(h:isize,enable:i32)->i32;}unsafe{EnableWindow(v.hwnd().0 as isize,if self.modal_open{0}else{1});}}
        if let Some(v)=&self.translator{let _=v.set_bounds(translator_bounds(&self.window));let _=v.set_visible(!self.locked&&!full&&self.panel.is_empty());#[link(name="user32")]extern "system"{fn EnableWindow(h:isize,enable:i32)->i32;}unsafe{EnableWindow(v.hwnd().0 as isize,if self.modal_open{0}else{1});}}
        if let Some(p)=&self.preview{
            let show=self.preview_visible();let _=p.view.set_visible(show);
            if show{if let Some([x,y,w,h])=self.preview_rect(){let scale=self.window.scale_factor();let px=|n:i32|(n as f64*scale).round() as i32;
                let _=p.view.set_bounds(Rect{position:PhysicalPosition::new(px(x+6),px(y+36)).into(),size:PhysicalSize::new(px((w-12).max(1)).max(1) as u32,px((h-42).max(1)).max(1) as u32).into()});
                #[link(name="user32")]extern "system"{fn SetWindowPos(hwnd:isize,after:isize,x:i32,y:i32,cx:i32,cy:i32,flags:u32)->i32;}unsafe{SetWindowPos(p.view.hwnd().0 as isize,0,0,0,0,0,0x0013);}
            }}
        }
        if !full{self.clip_shell(!self.locked&&page && (self.panel.is_empty()||drawer),drawer,left,right);}
        self.notify_webview_positions();
        if self.preview.is_some(){self.sync_preview();}
    }
    fn clip_shell(&self,page:bool,drawer:bool,left:f64,right:f64){
        #[link(name="user32")]extern "system"{fn SetWindowRgn(hwnd:isize,rgn:isize,redraw:i32)->i32;fn SetWindowPos(hwnd:isize,after:isize,x:i32,y:i32,cx:i32,cy:i32,flags:u32)->i32;}
        #[link(name="gdi32")]extern "system"{fn CreateRectRgn(l:i32,t:i32,r:i32,b:i32)->isize;fn CombineRgn(dest:isize,a:isize,b:isize,mode:i32)->i32;fn DeleteObject(obj:isize)->i32;}
        let hwnd=self.shell.hwnd().0 as isize;let size=self.window.inner_size();let scale=self.window.scale_factor();let w=size.width as i32;let h=size.height as i32;let px=|n:f64|(n*scale).round() as i32;
        unsafe {
            if !self.locked&&(page||right>0.0) {
                // The shell remains full-sized, but only visible UI regions occlude the remote view.
                let top=px(TOP).min(h);let rgn=CreateRectRgn(0,0,w,if page{top}else{h});
                if rgn!=0 {
                    if page {let side=CreateRectRgn(0,top,px(left+if drawer{DRAWER}else{0.0}).min(w),h);if side!=0{CombineRgn(rgn,rgn,side,2);DeleteObject(side);}}
                    else if right>0.0 {let hole_top=if self.translator.is_some(){px(TOP+TRANSLATOR_HEADER).min(h)}else{top};let hole=CreateRectRgn((w-px(right)).max(0),hole_top,w,h);if hole!=0{CombineRgn(rgn,rgn,hole,4);DeleteObject(hole);}}
                    if page&&self.translator.is_some(){let q=CreateRectRgn((w-px(right)).max(0),top,w,px(TOP+TRANSLATOR_HEADER).min(h));if q!=0{CombineRgn(rgn,rgn,q,2);DeleteObject(q);}}
                    if self.preview_visible(){if let Some([x,y,w,h])=self.preview_rect(){for [l,t,r,b] in [[x,y,x+w,y+36],[x,y+36,x+6,y+h],[x+w-6,y+36,x+w,y+h],[x,y+h-6,x+w,y+h]]{let q=CreateRectRgn(px(l as f64),px(t as f64),px(r as f64),px(b as f64));if q!=0{CombineRgn(rgn,rgn,q,2);DeleteObject(q);}}}}
                    for [x,y,r,b] in &self.overlay_rects{let q=CreateRectRgn(px(*x as f64).max(0),px(*y as f64).max(0),px(*r as f64).min(w),px(*b as f64).min(h));if q!=0{CombineRgn(rgn,rgn,q,2);DeleteObject(q);}}
                    if self.download_notice.is_some(){let popup=CreateRectRgn((w-px(372.0)).max(0),px(TOP+4.0),w-px(12.0),px(TOP+214.0).min(h));if popup!=0{CombineRgn(rgn,rgn,popup,2);DeleteObject(popup);}}
                    if SetWindowRgn(hwnd,rgn,1)==0{DeleteObject(rgn);}
                }
            }else{SetWindowRgn(hwnd,0,1);}
            SetWindowPos(hwnd,0,0,0,0,0,0x0013);
        }
    }
    fn memory(&self) {
        let owners:HashSet<u64>=self.downloads_live.borrow().iter().map(|d|d.owner).collect();
        for t in &self.tabs {
            let Some(v)=&t.view else{continue};
            let protected=t.id==self.active||t.pinned||t.audible||t.media_guard.get()||owners.contains(&t.id)||realtime_host(&t.url)||self.modal_open||self.active_download_review.is_some();
            let hard_guard=t.guard.get()||protected_media_host(&t.url);
            let can_suspend=crate::performance::suspend(&self.profile.memory_mode,protected,hard_guard,t.used.elapsed());
            let soft=crate::performance::soft_target(&self.profile.memory_mode,protected,hard_guard,t.used.elapsed());
            // Low/Normal for live guarded pages; TrySuspend/Resume for eligible ordinary pages.
            // Never mix an explicit target change into a pending suspension.
            if !can_suspend&&t.suspend_requested.replace(false){if let Ok(w)=v.webview().cast::<ICoreWebView2_3>(){let _=unsafe{w.Resume()};}}
            if !t.suspend_requested.get()&&t.low.get()!=soft{
                if v.set_memory_usage_level(if soft{MemoryUsageLevel::Low}else{MemoryUsageLevel::Normal}).is_ok(){t.low.set(soft);}
            }
            if can_suspend&&!t.low.get()&&!t.suspend_requested.get(){
                if let Ok(w)=v.webview().cast::<ICoreWebView2_3>(){
                    t.suspend_requested.set(true);let pending=t.suspend_requested.clone();
                    let h=webview2_com::TrySuspendCompletedHandler::create(Box::new(move|result,success|{if result.is_err()||!success{pending.set(false);}Ok(())}));
                    if unsafe{w.TrySuspend(&h)}.is_err(){t.suspend_requested.set(false);}
                }
            }
        }
    }
    fn refresh(&self) { self.layout(); self.memory(); self.sync(); }
    fn create_view(&mut self, i: usize) -> Result<(), wry::Error> {
        if self.tabs[i].url == HOME || self.tabs[i].view.is_some() { return Ok(()); }
        let id = self.tabs[i].id;
        self.tabs[i].generation += 1;self.tabs[i].favicon_uri.clear();
        let generation = self.tabs[i].generation;
        let u = self.tabs[i].url.clone();
        let p = self.proxy.clone(); let p2 = p.clone(); let p3 = p.clone();let link_proxy=p.clone();
        let site=Rc::new(RefCell::new(u.clone()));let nav_site=site.clone();
        let mut approved_local=HashSet::<String>::new();
        if local_file::native_url(&u){approved_local.insert(u.clone());}
        let approved_local=RefCell::new(approved_local);
        let guard=Rc::new(Cell::new(true));self.tabs[i].guard=guard.clone();self.tabs[i].visible.set(false);self.tabs[i].low.set(false);self.tabs[i].suspend_requested=Rc::new(Cell::new(false));
        let nav_guard=guard.clone();let guard_site=site.clone();
        let media_guard=Rc::new(Cell::new(true));self.tabs[i].media_guard=media_guard.clone();let nav_media_guard=media_guard.clone();
        let view = WebViewBuilder::new_with_web_context(&mut self.context)
            .with_bounds(bounds(&self.window,false,false))
            .with_visible(false).with_focused(false).with_background_color(theme_background(&self.profile.theme))
            .with_browser_extensions_enabled(!self.private).with_incognito(self.private).with_hotkeys_zoom(true).with_url("about:blank")
            .with_initialization_script(SEARCH_THEME)
            .with_initialization_script(LINK_ROUTING)
            .with_initialization_script(MEMORY_GUARD)
            .with_initialization_script_for_main_only(VIDEO_PIP,false)
            .with_ipc_handler(move|req|{let body=req.body();if body.len()>8192{return}if let Ok((mode,url,protect))=serde_json::from_str::<(String,String,bool)>(body){if web_url(&url)&&(protect||url.as_str()==guard_site.borrow().as_str()){if mode=="z_memory_guard"{guard.set(protect);}else if mode=="z_media_guard"{media_guard.set(protect);}}return}if let Ok((mode,url,token,selector))=serde_json::from_str::<(String,String,String,String)>(body){if mode=="ad_pick"&&selector.len()<=1024&&web_url(&url){let _=link_proxy.send_event(Msg::Pick(id,generation,url,token,selector));}return}if let Ok((mode,url,request))=serde_json::from_str::<(String,String,String)>(body){if matches!(mode.as_str(),"window"|"background"|"preview")&&web_url(&url)&&request.len()<=64&&request.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'-'){let msg=if mode=="preview"{Msg::PreviewLink(id,generation,url,request)}else{Msg::Link(id,generation,url,mode=="background",request)};let _=link_proxy.send_event(msg);}}})
            .with_navigation_handler(move |u| {
                let local=local_file::native_url(&u)&&(local_file::native_url(&nav_site.borrow())||approved_local.borrow().contains(&u));
                let ok=web_url(&u)||local||u=="about:blank"||external_uri(&u);
                if ok&&(web_url(&u)||local){
                    if local{approved_local.borrow_mut().insert(u.clone());}
                    nav_guard.set(true);nav_media_guard.set(true);*nav_site.borrow_mut()=u.clone();
                }
                ok
            })
            .with_new_window_req_handler(move |u, _| { if external_uri(&u){return NewWindowResponse::Allow} if web_url(&u) { let _ = p3.send_event(Msg::Popup(id,generation,u)); } NewWindowResponse::Deny })
            .with_on_page_load_handler(move |event, url| { if matches!(event, PageLoadEvent::Finished) { let _ = p.send_event(Msg::Loaded(id,generation,url)); } })
            .with_document_title_changed_handler(move |title| { let _ = p2.send_event(Msg::Title(id,generation,title)); })
            .build_as_child(&self.window)?;
        // Register external drop only when the normal layout activates this child.
        allow_native_drop(&view,false);
        configure_view(&view,&self.profile.theme,!self.private&&self.profile.password_save);
        attach_page_theme(&view,self.theme_policy.clone(),&u);
        let _=attach_downloads(&view,id,self.downloads_live.clone(),self.download_settings.clone(),self.download_dialogs.clone(),self.download_reviews.clone(),self.proxy.clone());
        attach_accelerators(&view,self.proxy.clone());
        let _=attach_translate_menu(&view,id,generation,self.proxy.clone());
        let focus_proxy=self.proxy.clone();let focus_handler=webview2_com::FocusChangedEventHandler::create(Box::new(move|_,_|{let _=focus_proxy.send_event(Msg::PageFocus(id,generation));Ok(())}));
        let mut focus_token=0;let _=unsafe{view.controller().add_GotFocus(&focus_handler,&mut focus_token)};
        let full_proxy=self.proxy.clone();let full_handler=webview2_com::ContainsFullScreenElementChangedEventHandler::create(Box::new(move|_,_|{let _=full_proxy.send_event(Msg::FullscreenChanged(id,generation));Ok(())}));
        let mut full_token=0;let _=unsafe{view.webview().add_ContainsFullScreenElementChanged(&full_handler,&mut full_token)};
        if attach_ad_filter(&view,self.ad_settings.clone(),site,self.blocked.clone(),self.ad_engine.clone()).is_err(){self.ad_errors=true;}
        if self.tabs[i].muted {if let Ok(a)=view.webview().cast::<ICoreWebView2_8>(){let _=unsafe{a.SetIsMuted(true)};}}
        if let Some(html)=local_file::preview_html(&u){view.load_html(&html)?;}else{view.load_url(&u)?;}
        if let Some(z)=self.profile.zoom.get(&host(&u)){let _=unsafe{view.controller().SetZoomFactor(*z)};}
        self.tabs[i].view = Some(view);
        Ok(())
    }
    fn wake(&mut self) { let i=self.index(); if let Err(e)=self.create_view(i) { self.status=format!("Ошибка WebView2: {e}"); } }
    fn add(&mut self, url: String) { self.add_with_opener(url,None); }
    fn add_with_opener(&mut self, url: String, opener: Option<u64>) {
        if self.tabs.len() >= MAX_TABS { self.status = "Достигнут лимит 100 вкладок".into(); return; }
        self.leave_video_fullscreen();self.chrome_edit=false;let i=self.index(); self.tabs[i].used=Instant::now();
        if self.preview.as_ref().map(|p|!p.pinned).unwrap_or(false){self.preview.take();}
        let id=self.next; self.next+=1;
        let at=crate::patch_logic::linked_position(self.tabs.iter().map(|t|(t.id,t.opener)),opener);
        let title=local_file::title(&url).unwrap_or_else(||"Новая вкладка".into());
        self.tabs.insert(at,Tab {favicon_uri:String::new(),favicon:String::new(),opener,id,url,title,view:None,used:Instant::now(),pinned:false,generation:0,muted:false,audible:false,guard:Rc::new(Cell::new(true)),media_guard:Rc::new(Cell::new(true)),visible:Cell::new(false),low:Cell::new(false),suspend_requested:Rc::new(Cell::new(false))});
        self.active=id; self.panel.clear(); self.wake(); self.play_tab_sound(true);
    }
    fn add_background(&mut self,url:String){
        if self.tabs.len()>=MAX_TABS{return}let id=self.next;self.next+=1;
        let opener=self.active;
        // Insert after the active tab and its contiguous background children.
        // Closing/reordering a child does not affect the selected tab ID.
        let at=crate::patch_logic::linked_position(self.tabs.iter().map(|t|(t.id,t.opener)),Some(opener));
        let title=host(&url);self.tabs.insert(at,Tab {favicon_uri:String::new(),favicon:String::new(),opener:Some(opener),id,url,title,view:None,used:Instant::now(),pinned:false,generation:0,muted:false,audible:false,guard:Rc::new(Cell::new(true)),media_guard:Rc::new(Cell::new(true)),visible:Cell::new(false),low:Cell::new(false),suspend_requested:Rc::new(Cell::new(false))});
        self.play_tab_sound(true);
    }
    fn restore(&mut self,index:usize){if self.last_restore.map(|t|t.elapsed()<Duration::from_millis(220)).unwrap_or(false){return}if self.tabs.len()>=MAX_TABS||index>=self.profile.closed.len(){return}self.last_restore=Some(Instant::now());let e=self.profile.closed.remove(index);let pos=e.folder.parse::<usize>().ok();self.add(e.url);let i=self.index();self.tabs[i].pinned=e.pinned;self.tabs[i].title=e.title;if let Some(pos)=pos{let tab=self.tabs.remove(i);let at=pos.min(self.tabs.len());self.tabs.insert(at,tab);}self.dirty=true;}
    fn apply_theme(&self){
        std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR",if theme_is_dark(&self.profile.theme){"FF101010"}else{"FFFFFFFF"});
        *self.theme_policy.borrow_mut()=ThemePolicy::from_profile(&self.profile);
        let policy=self.theme_policy.borrow();
        configure_view(&self.shell,&self.profile.theme,false);
        for t in &self.tabs{if let Some(v)=&t.view{configure_view(v,&self.profile.theme,!self.private&&self.profile.password_save);let url=v.url().unwrap_or_else(|_|t.url.clone());apply_page_theme(&v.webview(),&policy,&url);}}
        if let Some(v)=&self.chat{configure_view(v,&self.profile.theme,!self.private&&self.profile.password_save);let url=v.url().unwrap_or_else(|_|"https://chatgpt.com/".into());apply_page_theme(&v.webview(),&policy,&url);}
        for v in self.translator.iter().chain(self.preview.as_ref().map(|p|&p.view)){configure_view(v,&self.profile.theme,false);if let Ok(url)=v.url(){apply_page_theme(&v.webview(),&policy,&url);}}
    }
    fn acknowledge_link(&self,id:u64,generation:u64,request:&str){
        if let Some(v)=self.tabs.iter().find(|t|t.id==id&&t.generation==generation).and_then(|t|t.view.as_ref()){
            let _=v.evaluate_script(&format!("window.zLinkAck && window.zLinkAck({});",serde_json::json!(request)));
        }
    }
    fn open_link(&mut self,id:u64,generation:u64,url:String,background:bool,request:String){
        // Tao's focus event can refer to the parent rather than the focused WebView.
        // Check the actual foreground HWND instead; never silently cancel a click in JS.
        if self.locked||self.modal_open||!self.is_foreground()||id!=self.active||!self.tabs.iter().any(|t|t.id==id&&t.generation==generation&&t.view.is_some())||!web_url(&url){return}
        if background{
            if self.tabs.len()>=MAX_TABS{self.status="Достигнут лимит вкладок".into();self.notify();self.acknowledge_link(id,generation,&request);return}
            self.add_background(url);self.acknowledge_link(id,generation,&request);self.dirty=true;self.save();self.refresh();return
        }
        let mut args=vec!["--new-window".to_owned(),url.clone()];if self.private{args.push("--incognito".into());}
        match std::env::current_exe().and_then(|p|std::process::Command::new(p).args(args).spawn()){
            Ok(child)=>{#[link(name="user32")]extern "system"{fn AllowSetForegroundWindow(pid:u32)->i32;}unsafe{AllowSetForegroundWindow(child.id());}self.acknowledge_link(id,generation,&request);},
            Err(_)=>{self.acknowledge_link(id,generation,&request);self.navigate(&url);self.status="Новое окно недоступно: ссылка открыта в текущей вкладке".into();self.dirty=true;self.save();self.refresh();self.notify();}
        }
    }
    fn select(&mut self, id:u64) {
        if !self.tabs.iter().any(|t|t.id==id) {return;}
        if self.active!=id{self.leave_video_fullscreen();if self.preview.as_ref().map(|p|!p.pinned).unwrap_or(false){self.preview.take();}}self.chrome_edit=false;let i=self.index(); self.tabs[i].used=Instant::now(); self.active=id;
        let i=self.index(); self.tabs[i].used=Instant::now(); self.panel.clear(); self.wake();
    }
    fn try_transfer(&mut self,id:u64)->bool{
        if self.private||self.locked||self.pending_transfer.is_some(){return false}
        let Some(pid)=crate::transfer::target(self.parent_hwnd())else{return false};
        let Some(t)=self.tabs.iter().find(|t|t.id==id)else{return false};
        if let Ok(ack)=crate::transfer::send(self.root(),pid,&t.url,&t.title,t.pinned,t.muted){self.pending_transfer=Some((id,ack,Instant::now()));return true}
        self.status="Не удалось передать вкладку".into();self.notify();true
    }
    fn poll_transfer(&mut self){
        if !self.private&&!self.locked&&self.tabs.len()<MAX_TABS{for item in crate::transfer::receive(self.root()).into_iter().take(MAX_TABS-self.tabs.len()){
            if item.url==HOME||web_url(&item.url)||local_file::is_url(&item.url){self.add(item.url);let i=self.index();self.tabs[i].title=item.title;self.tabs[i].pinned=item.pinned;if item.muted&&!self.tabs[i].muted{let id=self.tabs[i].id;self.mute(id);}self.dirty=true;self.save();self.refresh();crate::transfer::ack(self.root(),&item.token);self.window.set_visible(true);crate::transfer::foreground(self.parent_hwnd());}
        }}
        if let Some((id,ack,start))=&self.pending_transfer{if ack.exists(){let id=*id;let _=fs::remove_file(ack);self.pending_transfer=None;let was_web=self.tabs.iter().find(|t|t.id==id).map(|t|web_url(&t.url)).unwrap_or(false);let last=self.tabs.len()==1;self.close(id);if was_web&&!self.profile.closed.is_empty(){self.profile.closed.remove(0);}if last&&self.secondary&&self.downloads_live.borrow().is_empty()&&!self.chat_open{self.exit_after_transfer=true;}self.dirty=true;self.save();self.refresh();}else if start.elapsed()>Duration::from_secs(5){self.pending_transfer=None;self.status="Окно не приняло вкладку. Она осталась здесь.".into();self.notify();}}
    }
    fn tab_downloading(&self,id:u64)->bool{self.downloads_live.borrow().iter().any(|d|d.owner==id)}
    fn close(&mut self,id:u64) {
        if self.tab_downloading(id){self.status="Вкладка скачивает файл. Заверши или отмени загрузку перед закрытием.".into();return}
        if let Some(i)=self.tabs.iter().position(|t|t.id==id) {
            if self.active==id{self.leave_video_fullscreen();self.chrome_edit=false;}if self.preview.as_ref().map(|p|!p.pinned&&(p.source==id||self.active==id)).unwrap_or(false){self.preview.take();}let t=self.tabs.remove(i); let opener=t.opener; if web_url(&t.url){self.profile.closed.insert(0,Entry{title:t.title,url:t.url,folder:i.to_string(),visited:now_ms(),pinned:t.pinned});self.profile.closed.truncate(50);} self.translated.retain(|(tab,_)|*tab!=id); self.play_tab_sound(false);
            if self.tabs.is_empty() { let id=self.next; self.next+=1; self.tabs.push(Tab {favicon_uri:String::new(),favicon:String::new(),opener:None,id,url:HOME.into(),title:"Новая вкладка".into(),view:None,used:Instant::now(),pinned:false,generation:0,muted:false,audible:false,guard:Rc::new(Cell::new(true)),media_guard:Rc::new(Cell::new(true)),visible:Cell::new(false),low:Cell::new(false),suspend_requested:Rc::new(Cell::new(false))}); self.active=id; }
            else if self.active==id { self.active=crate::patch_logic::close_target(self.tabs.iter().map(|t|t.id),opener,i).expect("nonempty tabs"); }
            self.panel.clear(); self.wake();
        }
    }
    fn open_local_tab(&mut self,u:String){
        if self.tabs[self.index()].url==HOME{self.navigate(&u);}else{self.add(u);}
        self.dirty=true;
    }
    fn pick_local_file(&mut self){
        if self.locked||self.modal_open||self.active_download_review.is_some(){return}
        let formats:Vec<&str>=local_file::NATIVE.iter().chain(local_file::TEXT.iter()).copied().collect();
        self.modal_open=true;
        let path=rfd::FileDialog::new().set_title("Открыть локальный файл").set_parent(&self.window).add_filter("Поддерживаемые файлы",&formats).add_filter("Все файлы",&["*"]).pick_file();
        self.modal_open=false;
        if let Some(p)=path{match local_file::from_path(&p){Ok(u)=>self.open_local_tab(u),Err(e)=>self.status=e}}
    }
    fn navigate(&mut self, s:&str) {
        let u=match local_file::input(s,false){
            Some(Ok(u))=>u,
            Some(Err(e))=>{self.status=e;return},
            None=>match address(s){Some(u)=>u,None=>{self.status="Некорректный адрес HTTP/HTTPS или локального файла".into();return}},
        };
        if local_file::is_url(&u)&&self.tab_downloading(self.active){self.add(u);return}
        if u==HOME&&self.tab_downloading(self.active){self.status="Вкладка скачивает файл. Открой новую вкладку.".into();return}
        if self.preview.as_ref().map(|p|!p.pinned).unwrap_or(false){self.preview.take();}self.leave_video_fullscreen();self.chrome_edit=false;self.panel.clear(); let i=self.index(); if let Some(v)=&self.tabs[i].view{let z=self.profile.zoom.get(&host(&u)).copied().unwrap_or(1.0);let _=unsafe{v.controller().SetZoomFactor(z)};} if self.tabs[i].url!=u{self.tabs[i].favicon.clear();self.tabs[i].favicon_uri.clear();self.tabs[i].title=if u==HOME{"Новая вкладка".into()}else{host(&u)};}self.tabs[i].url=u.clone(); self.tabs[i].used=Instant::now();
        if local_file::is_url(&u) {
            self.tabs[i].view.take(); self.tabs[i].title=local_file::title(&u).unwrap_or_else(||u.clone()); self.wake(); return;
        }
        if u==HOME { self.tabs[i].guard.set(true);self.tabs[i].visible.set(false);self.tabs[i].low.set(false);self.tabs[i].suspend_requested.set(false);self.tabs[i].view.take(); self.tabs[i].audible=false; self.tabs[i].title="Новая вкладка".into(); }
        else if let Some(v)=&self.tabs[i].view { if let Err(e)=v.load_url(&u) { self.status=e.to_string(); } }
        else { self.tabs[i].title=u; self.wake(); }
    }
    fn discard(&mut self, all:bool) {
        let mut n=0;
        for t in &mut self.tabs {
            if self.downloads_live.borrow().is_empty() && !self.modal_open && self.active_download_review.is_none() && t.id!=self.active && !t.pinned && !t.audible && !t.guard.get() && !t.media_guard.get() && !protected_media_host(&t.url) && t.view.is_some() && (all || t.used.elapsed()>=crate::performance::DEEP_SLEEP) {
                if let Some(v)=&t.view {
                    let mut suspended=Default::default();
                    let engine_suspended=v.webview().cast::<ICoreWebView2_3>().ok().map(|w|unsafe{w.IsSuspended(&mut suspended).is_ok()&&suspended.as_bool()}).unwrap_or(false);
                    if !crate::performance::discard(&self.profile.memory_mode,all,false,t.guard.get(),t.used.elapsed(),engine_suspended){continue;}
                    if let Ok(u)=v.url(){if web_url(&u)||local_file::native_url(&u){t.url=u;}}
                }
                t.view.take();t.guard.set(true);t.visible.set(false);t.low.set(false);t.suspend_requested.set(false);n+=1;
            }
        }
        if n>0 { self.dirty=true; self.status=format!("Выгружено вкладок: {n}"); self.refresh(); }
        else if all { self.status="Нет фоновых вкладок для выгрузки".into(); }
    }
    fn vault_path(&self)->PathBuf{self.file.with_file_name("passwords.dpapi")}
    fn import_tabs(&mut self, entries:Vec<Entry>)->(usize,usize){
        let mut seen:HashSet<String>=self.tabs.iter().map(|t|t.url.clone()).collect();let(mut added,mut skipped)=(0,0);
        for e in entries {if self.tabs.len()>=MAX_TABS||!web_url(&e.url)||!seen.insert(e.url.clone()){skipped+=1;continue}
            let id=self.next;self.next+=1;self.tabs.push(Tab {favicon_uri:String::new(),favicon:String::new(),opener:None,id,url:e.url.clone(),title:if e.title.is_empty(){e.url}else{e.title},view:None,used:Instant::now(),pinned:false,generation:0,muted:false,audible:false,guard:Rc::new(Cell::new(true)),media_guard:Rc::new(Cell::new(true)),visible:Cell::new(false),low:Cell::new(false),suspend_requested:Rc::new(Cell::new(false))});added+=1;
        }self.dirty=true;(added,skipped)
    }
    fn import_opera(&mut self, request:&str, manual:bool){
        let (browser,selection)=request.split_once('|').unwrap_or(("opera_gx",request));
        let root=if manual{rfd::FileDialog::new().set_title("Выбери папку профиля браузера").pick_folder()}else{opera::default_profile(browser)};
        let Some(root)=root else{self.status=if manual{"Импорт отменён".into()}else{"Профиль браузера не найден; выбери папку вручную".into()};return};
        let root=match opera::profile_path(&root){Ok(p)=>p,Err(e)=>{self.status=e;return}};
        let selection:Vec<&str>=selection.split(',').collect();let mut result=Vec::new();
        if selection.contains(&"bookmarks"){match opera::bookmarks(&root){Ok(entries)=>{let mut seen:HashSet<_>=self.profile.bookmarks.iter().map(|e|(e.url.clone(),e.folder.clone())).collect();let before=self.profile.bookmarks.len();self.profile.bookmarks.extend(entries.into_iter().filter(|e|seen.insert((e.url.clone(),e.folder.clone()))));result.push(format!("Закладки: +{}",self.profile.bookmarks.len()-before));},Err(e)=>result.push(format!("Закладки: {e}"))}}
        if selection.contains(&"history"){match opera::history(&root){Ok(entries)=>{let mut seen:HashSet<_>=self.profile.history.iter().map(|e|e.url.clone()).collect();let before=self.profile.history.len();self.profile.history.extend(entries.into_iter().filter(|e|seen.insert(e.url.clone())));self.profile.history.sort_by(|a,b|b.visited.cmp(&a.visited));self.profile.history.truncate(MAX_HISTORY);result.push(format!("История: +{}",self.profile.history.len().saturating_sub(before)));},Err(e)=>result.push(format!("История: {e}"))}}
        if selection.contains(&"tabs"){match opera::tabs(&root){Ok(entries)=>{let(a,b)=self.import_tabs(entries);result.push(format!("Вкладки: +{a}, пропущено {b}. Если не все найдены, используй папку закладок."));},Err(e)=>result.push(format!("Вкладки: {e}. Используй папку закладок."))}}
        self.status=if result.is_empty(){"Выбери данные для импорта".into()}else{result.join(" · ")};self.dirty=true;
    }
    fn import_passwords(&mut self){
        let Some(path)=rfd::FileDialog::new().set_title("Выбери CSV, экспортированный из браузера").add_filter("CSV",&["csv"]).pick_file()else{self.status="Импорт отменён".into();return};
        self.status=match vault::import_csv(&self.vault_path(),&path){Ok((a,u,s))=>format!("Пароли: добавлено {a}, обновлено {u}, пропущено {s}. Удали исходный CSV после проверки."),Err(e)=>e};
    }
    fn fill_password(&mut self,id:u64){
        let i=self.index();
        let Some(view)=self.tabs[i].view.as_ref()else{self.status="Сначала открой сайт".into();return};
        let Ok(url)=view.url()else{self.status="Не удалось определить сайт".into();return};
        let login=match vault::get(&self.vault_path(),id,&url){Ok(e)=>e,Err(e)=>{self.status=e;return}};
        let data=Zeroizing::new(serde_json::to_string(&login).unwrap_or_default());
        let js=Zeroizing::new(format!(r#"(()=>{{const c={};if(location.origin!==c.origin||location.protocol!=='https:')return;const visible=e=>!e.disabled&&!e.readOnly&&e.getClientRects().length>0;const fields=[...document.querySelectorAll('input[type=password]')].filter(e=>visible(e)&&e.autocomplete!=='new-password');if(fields.length!==1)return;const p=fields[0];if(p.form&&new URL(p.form.action||location.href,location.href).origin!==c.origin)return;const scope=p.form||document;const users=[...scope.querySelectorAll('input[autocomplete=username],input[type=email],input[type=text],input:not([type])')].filter(visible);const u=users.find(e=>e.autocomplete==='username')||users.find(e=>e.type==='email')||users[0];const set=(e,v)=>{{Object.getOwnPropertyDescriptor(HTMLInputElement.prototype,'value').set.call(e,v);e.dispatchEvent(new Event('input',{{bubbles:true}}));e.dispatchEvent(new Event('change',{{bubbles:true}}));}};if(u&&c.username)set(u,c.username);set(p,c.password);}})()"#,data.as_str()));
        self.panel.clear();self.layout();
        self.status=match self.tabs[i].view.as_ref().map(|v|v.evaluate_script(&js)){Some(Ok(()))=>"Запрос заполнения отправлен. Проверь форму; вход автоматически не выполняется.".into(),_=>"Не удалось выполнить заполнение".into()};
    }
    fn toolbar_pip(&mut self){
        if self.locked||self.modal_open||!self.panel.is_empty(){return}
        let t=&self.tabs[self.index()];let Some(v)=t.view.as_ref()else{return};
        if !web_url(&t.url){return}
        // Fixed expression only, invoked exclusively from trusted local shell IPC.
        let expression=include_str!("../assets/toolbar-pip.js");
        let params=serde_json::json!({"expression":expression,"userGesture":true,"awaitPromise":true,"returnByValue":true}).to_string();
        let method=wide("Runtime.evaluate");let args=wide(&params);let proxy=self.proxy.clone();let id=t.id;let generation=t.generation;
        let handler=webview2_com::CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move|result,value|{
            let message=if result.is_err(){"Не удалось вызвать PiP через WebView2".to_string()}else{
                let parsed=serde_json::from_str::<serde_json::Value>(&value).unwrap_or_default();
                match parsed.pointer("/result/value").and_then(|v|v.as_str()){
                    Some("opened")=>"Картинка в картинке открыта".into(),Some("closed")=>"Картинка в картинке закрыта".into(),Some("no-video")=>"В основной странице нет доступного видео. Для встроенного плеера используй Alt+Shift+P".into(),_=>"PiP недоступен для этого видео или Runtime".into(),
                }
            };let _=proxy.send_event(Msg::PipResult(id,generation,message));Ok(())
        }));
        if unsafe{v.webview().CallDevToolsProtocolMethod(PCWSTR(method.as_ptr()),PCWSTR(args.as_ptr()),&handler)}.is_err(){self.status="Не удалось вызвать PiP через WebView2".into();self.notify();}
    }
    fn update_check(&mut self){
        if self.private||self.secondary||self.locked||self.update_busy||self.update_staged.is_some(){return}
        if let Err(seconds)=crate::update_http::begin_check(){
            // Preserve an existing offer, error or successful result rather than starting another request.
            self.status=format!("Следующая проверка GitHub через {seconds} с");self.notify();self.sync();return;
        }
        self.update_busy=true;self.update_phase="checking".into();self.update_status="Проверяем GitHub…".into();self.update_offer=None;self.sync();
        let proxy=self.proxy.clone();std::thread::spawn(move||{let _=proxy.send_event(Msg::UpdateChecked(crate::updater::check()));});
    }
    fn update_start_download(&mut self){
        if self.private||self.secondary||self.locked||self.update_busy||self.update_staged.is_some(){return}
        let Some(offer)=self.update_offer.clone()else{return};self.update_busy=true;self.update_percent=0;self.update_phase="downloading".into();self.update_status="Загрузка и проверка обновления…".into();self.sync();
        let proxy=self.proxy.clone();std::thread::spawn(move||{let p=proxy.clone();let result=crate::updater::download(offer,move|n|{let _=p.send_event(Msg::UpdateProgress(n));});let _=proxy.send_event(Msg::UpdateReady(result));});
    }
    fn update_install(&mut self){
        if self.private||self.secondary||self.locked||self.update_busy{return}
        if self.installing||self.oauth_busy||self.pending_transfer.is_some()||self.downloads_live.borrow().iter().any(|d|matches!(d.record.state.as_str(),"loading"|"paused"|"verifying"|"interrupted")){self.status="Сначала заверши активные загрузки, вход и перенос вкладок".into();return}
        if self.update_staged.is_none(){return}self.dirty=true;self.save();if self.dirty{self.status="Не удалось сохранить сеанс. Обновление отменено".into();return}
        if let Some(stage)=self.update_staged.as_mut(){match crate::updater::launch(stage){Ok(())=>{self.cancel_download_type_reviews();self.update_exit=true;},Err(e)=>self.status=format!("Не удалось запустить обновление: {e}")}}
    }
    fn command(&mut self, c:Command) {
        self.update_lock_state();
        self.status.clear();
        if self.locked {
            if c.action=="unlock_browser" {
                if self.last_unlock.map(|t|t.elapsed()<Duration::from_millis(1200)).unwrap_or(false){self.status="Подожди секунду перед повтором".into();self.sync();return}
                self.last_unlock=Some(Instant::now());let password=Zeroizing::new(c.value);match crate::lock::unlock(&self.lock_path(),password.as_str()){Ok(())=>self.update_lock_state(),Err(e)=>{self.status=e;self.sync();}};
            }else if c.action=="window_min"{self.window.set_minimized(true);}else if c.action=="ready"{self.refresh();}
            return;
        }
        if self.private && (c.action.starts_with("import_")||matches!(c.action.as_str(),"bookmark"|"remove_bookmark"|"fill_password"|"clear_passwords"|"vault_remove"|"vault_add"|"profile_name"|"profile_avatar"|"profile_logout"|"profile_settings"|"oauth"|"oauth_config"|"extension_install"|"extension_toggle"|"extension_remove"|"extension_refresh"|"vault_edit"|"vault_reveal"|"default_browser")||(c.action=="panel"&&c.value=="passwords")){self.status="Недоступно в инкогнито".into();self.refresh();return;}
        match c.action.as_str() {
            "toolbar_pip"=>{self.toolbar_pip();return},
            "update_check"=>{self.update_check();return},
            "update_download"=>{self.update_start_download();return},
            "update_install"=>{self.update_install();},
            "update_auto"=>{if !self.private&&!self.secondary{self.profile.update_auto=c.value=="true";self.dirty=true;}},
            "update_auto_download"=>{if !self.private&&!self.secondary{self.profile.update_download=c.value=="true";self.dirty=true;}},
            "ui_modal"=>{self.modal_open=c.value=="true";if self.modal_open{self.leave_video_fullscreen();}self.layout();return},
            "chrome_edit"=>{self.chrome_edit=c.value=="true";return},
            "fullscreen"=>{if !self.modal_open&&self.active_download_review.is_none(){if self.video_fullscreen.is_some(){self.leave_video_fullscreen();}else{self.browser_fullscreen=!self.browser_fullscreen;self.set_native_fullscreen();}self.panel.clear();self.chrome_edit=false;self.layout();self.focus_page();}return},
            "download_type_decision"=>{self.decide_download_type(&c.value);return},
            "ui_overlay"=>{if let Ok(rects)=serde_json::from_str::<Vec<[i32;4]>>(&c.value){self.overlay_rects=rects.into_iter().filter(|r|r[2]>r[0]&&r[3]>r[1]&&r.iter().all(|v|(-100..=20000).contains(v))).take(8).collect();self.layout();}return},
            "extension_store"=>{let url=self.tabs[self.index()].url.clone();if let Some(id)=crate::extensions::store_page_id(&url){self.crx_request(id)}else{self.status="Открой страницу расширения в Chrome Web Store".into();self.notify();}return},
            "incognito"=>self.launch_private(),
            "profile_settings"=>{self.chat_open=false;self.translator.take();self.panel="settings".into();},
            "autostart"=>{if !self.private&&!self.secondary&&matches!(c.value.as_str(),"true"|"false"){
                match crate::autostart::set(c.value=="true"){Ok(())=>{self.autostart_registered=c.value=="true";self.status=if self.autostart_registered{"Автозагрузка включена".into()}else{"Автозагрузка отключена".into()};},Err(e)=>{self.autostart_registered=crate::autostart::registered();self.status=e;}}
            }},
            "startup_minimized"=>{if !self.private&&!self.secondary{self.profile.startup_minimized=c.value=="true";self.dirty=true;}},
            "restore_session"=>{if !self.private&&!self.secondary{self.profile.restore_session=c.value=="true";self.dirty=true;}},
            "default_browser"=>{self.status=match default_browser::register_and_open(){Ok(())=>"Выбери Seyl в параметрах Windows для HTTP, HTTPS, HTML и PDF".into(),Err(e)=>e};},
            "profile_name"=>{self.profile.display_name=c.value.trim().chars().filter(|x|!x.is_control()).take(64).collect();self.dirty=true;},
            "profile_avatar"=>{if let Some(p)=rfd::FileDialog::new().add_filter("Изображения",&["png","jpg","jpeg","webp"]).pick_file(){if let Ok(meta)=fs::metadata(&p){if meta.len()<=8388608{if let Ok(data)=fs::read(&p){let mime=if data.starts_with(b"\x89PNG\r\n\x1a\n"){"image/png"}else if data.starts_with(&[255,216,255]){"image/jpeg"}else if data.starts_with(b"RIFF")&&data.get(8..12)==Some(&b"WEBP"[..]){"image/webp"}else{""};if !mime.is_empty(){match crate::avatar::normalize(&data){Ok(a)=>{self.profile.avatar=a;self.dirty=true;},Err(e)=>self.status=e}}else{self.status="Неизвестный формат изображения".into();}}}else{self.status="Аватар должен быть меньше 8 МБ".into();}}}},
            "profile_logout"=>{self.profile.google_email.clear();self.profile.provider.clear();self.profile.avatar.clear();self.profile.display_name.clear();self.dirty=true;},
            "oauth_config"=>{if let Some(p)=rfd::FileDialog::new().add_filter("Google OAuth JSON",&["json"]).pick_file(){self.status=match oauth::import_google(&p,&self.file.with_file_name("oauth.json")){Ok(())=>"Google OAuth настроен".into(),Err(e)=>e};}},
            "oauth"=>{if !self.oauth_busy&&matches!(c.value.as_str(),"google"){let path=self.file.with_file_name("oauth.json");let provider=c.value;let proxy=self.proxy.clone();self.oauth_busy=true;std::thread::spawn(move||{let _=proxy.send_event(Msg::OAuth(oauth::sign_in(&path,&provider)));});}},
            "animations"=>{if matches!(c.value.as_str(),"off"|"minimal"|"full"){self.profile.animations=c.value;self.dirty=true;}},
            "site_theme"=>{if matches!(c.value.as_str(),"off"|"dark"|"system"){self.profile.site_theme=c.value;self.apply_theme();self.dirty=true;}},
            "site_exclude"=>{let url=self.tabs[self.index()].url.clone();let h=host(&url);if web_url(&url)&&!h.is_empty(){let was_forced=self.theme_policy.borrow().force_for(&url);self.profile.site_exceptions.retain(|v|v!=&h);self.profile.site_forced.retain(|v|v!=&h);if was_forced{self.profile.site_exceptions.push(h)}else{self.profile.site_forced.push(h)}self.apply_theme();self.dirty=true;}},
            "reorder"=>{if let Ok(target)=c.value.parse::<u64>(){if let (Some(a),Some(b))=(self.tabs.iter().position(|t|t.id==c.id),self.tabs.iter().position(|t|t.id==target)){let tab=self.tabs.remove(a);self.tabs.insert(b,tab);self.dirty=true;}}},
            "detach"=>{if self.tab_downloading(c.id){self.status="Сначала заверши загрузку в этой вкладке".into();self.notify();return}if self.try_transfer(c.id)||crate::transfer::over_topbar(self.parent_hwnd()){return}if let Some(t)=self.tabs.iter().find(|t|t.id==c.id){let url=t.url.clone();let mut args=vec!["--new-window".to_owned(),url];if self.private{args.push("--incognito".into());}match std::env::current_exe().and_then(|p|std::process::Command::new(p).args(args).spawn()){Ok(child)=>{#[link(name="user32")]extern "system"{fn AllowSetForegroundWindow(pid:u32)->i32;}unsafe{AllowSetForegroundWindow(child.id());}self.close(c.id);self.dirty=true;},Err(e)=>self.status=e.to_string()}}},
            "vault_remove"=>{self.status=match vault::remove(&self.vault_path(),c.id){Ok(())=>"Запись удалена".into(),Err(e)=>e};},
            "vault_reveal"=>self.request_vault_reveal(c.id),
            "vault_edit"=>{if let Ok(v)=serde_json::from_str::<[String;3]>(&c.value){self.status=match vault::edit(&self.vault_path(),c.id,&v[0],&v[1],&v[2]){Ok(())=>"Запись обновлена".into(),Err(e)=>e};}},
            "vault_add"=>{if let Ok(v)=serde_json::from_str::<[String;3]>(&c.value){self.status=match vault::upsert(&self.vault_path(),&v[0],&v[1],&v[2]){Ok(())=>"Запись сохранена".into(),Err(e)=>e};}},
            "mute"=>self.mute(c.id),
            "tab_sounds"=>{self.profile.tab_sounds=c.value=="true";self.dirty=true;},
            "zoom_reset"|"zoom_step"=>{let tab=&self.tabs[self.index()];if let Some(v)=&tab.view{let mut z=1.0;let _=unsafe{v.controller().ZoomFactor(&mut z)};let next=if c.action=="zoom_reset"{1.0}else{(z+if c.value=="+"{0.1}else{-0.1}).clamp(0.25,5.0)};let _=unsafe{v.controller().SetZoomFactor(next)};self.profile.zoom.insert(host(&tab.url),next);self.dirty=true;self.show_zoom(next);}},
            "download_dir"=>{if let Some(p)=rfd::FileDialog::new().pick_folder(){self.profile.download_dir=p.to_string_lossy().into_owned();self.dirty=true;*self.download_settings.borrow_mut()=(self.profile.download_dir.clone(),self.profile.ask_download);}},
            "download_ask"=>{self.profile.ask_download=c.value=="true";self.dirty=true;*self.download_settings.borrow_mut()=(self.profile.download_dir.clone(),self.profile.ask_download);},
            "download_action"=>self.download_action(c.id,&c.value),
            "open_downloads"=>{self.panel="downloads".into();},
            "open_local_file"=>self.pick_local_file(),
            "download_clear"=>{self.profile.downloads.clear();self.dirty=true;},
            "extension_refresh"=>self.refresh_extensions(),
            "extension_install"=>self.extension_install(),
            "extension_toggle"|"extension_remove"=>self.extension_action(&c.value,c.action=="extension_remove"),
            "sound_pack"=>{if crate::sounds::valid(&c.value){self.profile.sound_pack=c.value;self.dirty=true;}},
            "sound_volume"=>{if let Ok(v)=c.value.parse::<u8>(){self.profile.sound_volume=v.min(100);self.dirty=true;}},
            "sound_import"=>{if !self.private&&!self.secondary{if let Some(path)=rfd::FileDialog::new().add_filter("WAV PCM 16-bit",&["wav"]).pick_file(){self.status=match crate::sounds::import(self.root(),c.id==1,&path){Ok(())=>{self.profile.sound_pack="user_wav".into();self.dirty=true;"Звук загружен".into()},Err(e)=>e};}}},
            "sound_preview"=>{if crate::sounds::valid(&c.value){crate::sounds::play(&c.value,c.id==1,self.profile.sound_volume,self.root());}return},
            "download_notice_close"=>{self.download_notice=None;},
            "download_notice_hold"=>{if let Some((id,_))=self.download_notice{self.download_notice=Some((id,Instant::now()));}},
            "lock_setup"=>{if !self.private&&!self.secondary{let value=Zeroizing::new(c.value);if let Ok(v)=serde_json::from_str::<[String;2]>(&value){let v=Zeroizing::new(v);self.status=match crate::lock::setup(&self.lock_path(),&v[0],&v[1]){Ok(())=>"Пароль блокировки сохранён".into(),Err(e)=>e};self.update_lock_state();}}},
            "lock_disable"=>{if !self.private&&!self.secondary{let password=Zeroizing::new(c.value);self.status=match crate::lock::disable(&self.lock_path(),password.as_str()){Ok(())=>"Блокировка отключена".into(),Err(e)=>e};self.update_lock_state();}},
            "lock_browser"=>{match crate::lock::lock(&self.lock_path()){Ok(())=>{self.status.clear();self.update_lock_state();},Err(e)=>self.status=e}},
            "telegram"=>self.add(TELEGRAM.into()),
            "donate"=>self.add(DONATE.into()),
            "chat"=>{self.panel.clear();self.toggle_chat();},
            "chat_tab"=>{self.chat_open=false;self.add("https://chatgpt.com/".into());},
            "sidebar_toggle"=>{self.profile.sidebar_hidden=!self.profile.sidebar_hidden;self.dirty=true;},
            "sidebar_set"=>{if let Ok(items)=serde_json::from_str::<Vec<String>>(&c.value){let valid=default_sidebar();let mut seen=HashSet::new();self.profile.sidebar=items.into_iter().filter(|v|valid.contains(v)&&seen.insert(v.clone())).collect();self.dirty=true;}},
            "shortcuts_set"=>{if let Ok(items)=serde_json::from_str::<Vec<Entry>>(&c.value){self.profile.shortcuts=items.into_iter().take(40).filter(|v|web_url(&v.url)&&v.title.len()<=256).collect();self.dirty=true;}},
            "ad_global"=>{self.profile.ad.enabled=c.value=="true";self.update_ads();self.update_filters();},
            "ad_update"=>self.update_filters(),
            "ad_pick"=>self.start_picker(),
            "ad_reset_custom"=>{let h=host(&self.tabs[self.index()].url);self.profile.ad.custom.remove(&h);self.update_ads();},
            "ad_site"=>{let h=host(&self.tabs[self.index()].url);if self.profile.ad.enabled&&!h.is_empty(){if allowed_ad(&self.profile.ad,&h){self.profile.ad.exceptions.push(h);}else{self.profile.ad.exceptions.retain(|e|h!=*e&&!h.ends_with(&format!(".{e}")));}self.update_ads();}},
            "translator_open"=>{self.show_translator("");},
            "translator_close"=>{self.translator.take();self.refresh();self.focus_page();return},
            "translator_tab"=>{if self.tabs.len()<MAX_TABS{if let Some(v)=self.translator.take(){let url=v.url().ok().filter(|u|web_url(u)).unwrap_or_else(||"https://translate.google.com/".into());self.add(url);self.dirty=true;}}},
            "preview_close"=>{self.close_preview();return},
            "preview_pin"=>{if let Some(p)=self.preview.as_mut(){p.pinned=!p.pinned;}self.sync_preview();return},
            "preview_geometry"=>{if let Ok(rect)=serde_json::from_str::<[i32;4]>(&c.value){if let Some(p)=self.preview.as_ref(){if rect.iter().all(|n|(-20000..=20000).contains(n)){p.rect.set(rect);self.layout();}}}return},
            "preview_tab"=>{self.open_preview_tab();},
            "translate"=>{let u=self.tabs[self.index()].url.clone();if let Some(t)=translation_url(&u,false){self.navigate(&t);}else{self.status="Перевод недоступен для этого адреса".into();}},
            "translate_auto"=>{if !self.private{let u=self.tabs[self.index()].url.clone();let h=host(&u);if self.profile.auto_translate_sites.contains(&h){self.profile.auto_translate_sites.retain(|v|v!=&h);self.status="Автоперевод сайта выключен".into();self.dirty=true;}else if translation_url(&u,false).is_some(){self.profile.auto_translate_sites.push(h);self.status="Автоперевод сайта включён со следующей загрузки".into();self.dirty=true;}}},
            "ready" => self.sync_wallpaper(), "wallpaper_choose" if !self.private&&!self.secondary=>self.choose_wallpaper(), "wallpaper_clear" if !self.private&&!self.secondary=>self.clear_wallpaper(), "new" => self.add(HOME.into()), "select" => self.select(c.id), "close" => self.close(c.id),
            "go" => self.navigate(&c.value), "home" => self.navigate(HOME),
            "back" | "forward" | "reload" => { self.panel.clear();let i=self.index();if c.action=="reload"&&local_file::is_url(&self.tabs[i].url)&&self.tabs[i].view.as_ref().and_then(|v|v.url().ok()).map(|u|!local_file::native_url(&u)).unwrap_or(true){if !self.tab_downloading(self.active){self.tabs[i].view.take();self.wake();}}else if let Some(v)=&self.tabs[i].view { let _=match c.action.as_str(){"back"=>v.go_back(),"forward"=>v.go_forward(),_=>v.reload()}; } }
            "panel" => { self.chat_open=false;self.translator.take(); if matches!(c.value.as_str(),"history"|"bookmarks"|"settings"|"passwords"|"quick"|"ads"|"downloads") { if self.panel==c.value {self.panel.clear();} else {self.panel=c.value;} } },
            "page" => self.panel.clear(), "sleep" => self.discard(true),
            "auto" => {self.profile.memory_mode=if c.value=="true"{"maximum"}else{"balanced"}.into();self.profile.auto_sleep=c.value=="true";self.dirty=true;},
            "memory_mode"=>{if matches!(c.value.as_str(),"performance"|"balanced"|"maximum"){self.profile.auto_sleep=c.value=="maximum";self.profile.memory_mode=c.value;self.dirty=true;}},
            "pin" => {let id=if c.id==0{self.active}else{c.id};if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id){t.pinned=!t.pinned;self.dirty=true;}},
            "restore"=>self.restore(c.id as usize),
            "duplicate"=>{if let Some(u)=self.tabs.iter().find(|t|t.id==c.id).map(|t|t.url.clone()){self.add(u);self.dirty=true;}},
            "open_background"=>{if web_url(&c.value){self.add_background(c.value);self.dirty=true;}},
            "remove_history"=>{self.profile.history.retain(|e|e.url!=c.value);self.dirty=true;},
            "theme"=>{if matches!(c.value.as_str(),"dark"|"light"|"soft-light"|"system"){self.profile.theme=c.value;self.apply_theme();self.dirty=true;}},
            "startup_animation"=>{self.profile.startup_animation=c.value=="true";self.dirty=true;},
            "new_tab_logo" if matches!(c.value.as_str(),"true"|"false")=>{self.profile.new_tab_logo=c.value=="true";self.dirty=true;},
            "password_save"=>{self.profile.password_save=c.value=="true";self.apply_theme();self.dirty=true;},
            "bookmark" => {let t=&self.tabs[self.index()]; if web_url(&t.url) {let e=Entry{url:t.url.clone(),title:t.title.clone(),folder:String::new(),visited:0,pinned:false};if let Some(i)=self.profile.bookmarks.iter().position(|b|b.url==e.url){self.profile.bookmarks.remove(i);}else{self.profile.bookmarks.push(e);}self.dirty=true;}},
            "remove_bookmark"=>{self.profile.bookmarks.retain(|e|e.url!=c.value);self.dirty=true;},
            "clear_history"=>{self.profile.history.clear();self.profile.closed.clear();self.dirty=true;},
            "import_opera"=>self.import_opera(&c.value,false),
            "import_opera_folder"=>self.import_opera(&c.value,true),
            "import_tabs_folder"=>{if c.value.is_empty(){self.status="Выбери папку закладок".into();self.refresh();return}let entries=self.profile.bookmarks.iter().filter(|e|e.folder==c.value||e.folder.starts_with(&format!("{} / ",c.value))).cloned().collect();let (a,b)=self.import_tabs(entries);self.status=format!("Вкладок добавлено: {a}; пропущено: {b}");},
            "import_html"=>{if let Some(p)=rfd::FileDialog::new().add_filter("HTML",&["html","htm"]).pick_file(){match opera::html_bookmarks(&p){Ok(entries)=>{let mut seen:HashSet<_>=self.profile.bookmarks.iter().map(|e|(e.url.clone(),e.folder.clone())).collect();let before=self.profile.bookmarks.len();self.profile.bookmarks.extend(entries.into_iter().filter(|e|seen.insert((e.url.clone(),e.folder.clone()))));self.status=format!("Закладки: +{}",self.profile.bookmarks.len()-before);self.dirty=true;},Err(e)=>self.status=e}}},
            "import_text_tabs"=>{if let Some(p)=rfd::FileDialog::new().add_filter("TXT",&["txt"]).pick_file(){match opera::text_tabs(&p){Ok(entries)=>{let(a,b)=self.import_tabs(entries);self.status=format!("Вкладки: +{a}, пропущено {b}");},Err(e)=>self.status=e}}},
            "window_min"=>{self.window.set_minimized(true);return},
            "window_max"=>{self.window.set_maximized(!self.window.is_maximized());return},
            "window_resize"=>{let direction=match c.value.as_str(){"west"=>ResizeDirection::West,"east"=>ResizeDirection::East,"north"=>ResizeDirection::North,"northwest"=>ResizeDirection::NorthWest,"northeast"=>ResizeDirection::NorthEast,_=>ResizeDirection::SouthEast};if !self.window.is_maximized(){let _=self.window.drag_resize_window(direction);}return},
            "window_drag"=>{let _=self.window.drag_window();return},
            "import_passwords"=>self.import_passwords(),
            "fill_password"=>self.fill_password(c.id),
            "clear_passwords"=>{self.status=match vault::clear(&self.vault_path()){Ok(())=>"Хранилище Z очищено".into(),Err(e)=>e};},
            _=>{},
        }
        if matches!(c.action.as_str(),"new"|"select"|"close"|"go"|"home"|"import_tabs_folder"){self.dirty=true;}
        self.save(); self.refresh();if matches!(c.action.as_str(),"select"|"go"|"home"|"back"|"forward"|"reload"|"page"|"close"|"restore"|"duplicate"|"donate"|"telegram"|"open_local_file"){self.chrome_edit=false;self.focus_page();}if !self.status.is_empty(){self.notify();}
    }
    fn loaded(&mut self,id:u64,generation:u64,url:String) {
        if local_file::native_url(&url){self.poll_metadata();self.save();self.sync();return;}
        if !web_url(&url) {return;}
        if let Some(t)=self.tabs.iter_mut().find(|t|t.id==id && t.generation==generation && t.view.is_some()) {
            // Ignore stale callbacks from a closed/discarded view when possible.
            if let Some(v)=&t.view { if let Ok(current)=v.url() {if current!=url {return;}} }
            let changed=t.url!=url;if changed{t.title=host(&url);t.favicon.clear();t.favicon_uri.clear();}t.url=url.clone();self.dirty=true;
            let title=if changed||t.title=="Новая вкладка" {url.clone()}else{t.title.clone()};
            if !self.private && !host(&url).starts_with("sso.") && self.profile.history.first().map(|e|e.url.as_str())!=Some(url.as_str()) {self.profile.history.insert(0,Entry{title,url:url.clone(),folder:String::new(),visited:now_ms(),pinned:false});self.profile.history.truncate(MAX_HISTORY);self.dirty=true;}
        }
        if let Some(v)=self.tabs.iter().find(|t|t.id==id&&t.generation==generation&&t.url==url).and_then(|t|t.view.as_ref()){
            let z=self.profile.zoom.get(&host(&url)).copied().unwrap_or(1.0);let _=unsafe{v.controller().SetZoomFactor(z)};
            
        }
        if !self.private && id==self.active && self.profile.auto_translate_sites.contains(&host(&url)) && translation_url(&url,true).is_some() && !self.translated.contains(&(id,url.clone())) {
            if let Some(v)=self.tabs.iter().find(|t|t.id==id&&t.generation==generation).and_then(|t|t.view.as_ref()){
                let p=self.proxy.clone();let u=url.clone();let _=v.evaluate_script_with_callback("document.documentElement.lang || ''",move|result|{let lang=serde_json::from_str::<String>(&result).unwrap_or_default();let _=p.send_event(Msg::Language(id,generation,u.clone(),lang));});
            }
        }
        self.poll_metadata();self.request_cosmetic(id);self.save();self.sync();
    }
    fn auto_translate(&mut self,id:u64,generation:u64,url:String,lang:String){
        if self.locked{return}
        let lang=lang.trim().to_ascii_lowercase();
        if self.private||id!=self.active||lang.is_empty()||lang=="und"||lang.split(['-','_']).next()==Some("ru")||!self.profile.auto_translate_sites.contains(&host(&url)){return;}
        let Some(target)=translation_url(&url,true)else{return};
        let Some(tab)=self.tabs.iter().find(|t|t.id==id&&t.generation==generation&&t.url==url)else{return};
        let Some(v)=&tab.view else{return};if v.url().ok().as_deref()!=Some(url.as_str()){return;}
        if self.translated.insert((id,url)){let _=v.load_url(&target);}
    }
}

pub fn run() -> Result<(),Box<dyn std::error::Error>> {
    // Initialize the Windows Runtime on the UI STA for Windows Hello.
    let _=unsafe{windows::Win32::System::WinRT::RoInitialize(windows::Win32::System::WinRT::RO_INIT_SINGLETHREADED)};
    let args:Vec<String>=std::env::args().skip(1).collect();let private=args.iter().any(|a|a=="--incognito");
    // Named mutex distinguishes the main session from independent URL/tear-off windows.
    #[link(name="kernel32")]extern "system"{fn CreateMutexW(attr:*const std::ffi::c_void,owner:i32,name:*const u16)->isize;fn GetLastError()->u32;fn CloseHandle(h:isize)->i32;}
    let name:Vec<u16>="Local\\ZBrowserPrimarySession".encode_utf16().chain(Some(0)).collect();
    let secondary=if private{false}else{unsafe{let h=CreateMutexW(std::ptr::null(),0,name.as_ptr());let already=h==0||GetLastError()==183;if already&&h!=0{CloseHandle(h);}already}};
    let external=if let Some(a)=args.iter().find(|a|web_url(a)||a.as_str()==HOME||local_file::input(a,true).is_some()){
        match local_file::input(a,true){Some(Ok(u))=>Some(u),Some(Err(e))=>return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput,e).into()),None=>Some(a.clone())}
    }else{None};
    let detached=args.iter().any(|a|a=="--new-window");
    let autostart=args.iter().any(|a|a=="--autostart")&&!private&&!detached;
    if autostart&&secondary{return Ok(())}
    let root=PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap_or_else(||std::env::temp_dir().into_os_string())).join("ZBrowser");
    if secondary&&!private&&!detached{if let Some(url)=external.as_ref().filter(|u|web_url(u)||local_file::is_url(u)){crate::external_links::queue(&root,url)?;crate::transfer::allow_primary_foreground();return Ok(())}}
    let event_loop=EventLoopBuilder::<Msg>::with_user_event().build(); let proxy=event_loop.create_proxy();
    let icon=Icon::from_rgba(include_bytes!("../assets/icon.rgba").to_vec(),64,64).ok();
    let window=WindowBuilder::new().with_title("Seyl").with_visible(false).with_decorations(false).with_theme(Some(Theme::Dark)).with_window_icon(icon).with_inner_size(LogicalSize::new(1280.0,800.0)).with_min_inner_size(LogicalSize::new(720.0,460.0)).build(&event_loop)?;
    fs::create_dir_all(&root)?; let file=root.join("profile.json");
    let mut profile: Profile = if private{Profile::default()}else{fs::read(&file).ok().and_then(|b|serde_json::from_slice(&b).ok()).unwrap_or_default()};
    if !matches!(profile.memory_mode.as_str(),"performance"|"balanced"|"maximum"){profile.memory_mode=if profile.auto_sleep{"maximum"}else{"balanced"}.into();}
    if profile.theme_revision<2{profile.site_theme="dark".into();profile.theme_revision=2;}
    if let Some((_,encoded))=profile.avatar.split_once(','){if let Ok(bytes)=STANDARD.decode(encoded){if let Ok(normalized)=crate::avatar::normalize(&bytes){profile.avatar=normalized;}}}
    profile.downloads.retain(|d|!d.path.to_ascii_lowercase().ends_with(".crx"));for d in &mut profile.downloads{if matches!(d.state.as_str(),"loading"|"paused"|"verifying"|"interrupted"){d.state="failed".into();d.detail="Предыдущий сеанс завершился без подтверждения файла.".into();}else if d.state=="complete"&&fs::metadata(&d.path).err().map(|e|e.kind()==std::io::ErrorKind::NotFound).unwrap_or(false){d.state="missing".into();d.detail="Файл перемещён или удалён.".into();}}
    if !private && profile.sidebar_revision==0 {if !profile.sidebar.contains(&"donate".to_string()){let i=profile.sidebar.iter().position(|k|k=="settings").unwrap_or(profile.sidebar.len());profile.sidebar.insert(i,"donate".into());}profile.sidebar_revision=1;}
    if profile.sidebar_revision<2{if !profile.sidebar.iter().any(|k|k=="lock_browser"){let i=profile.sidebar.iter().position(|k|k=="donate"||k=="settings").unwrap_or(profile.sidebar.len());profile.sidebar.insert(i,"lock_browser".into());}profile.sidebar_revision=2;}
    if profile.sidebar_revision<3{if !profile.sidebar.iter().any(|k|k=="telegram"){let i=profile.sidebar.iter().position(|k|k=="donate").or_else(||profile.sidebar.iter().position(|k|k=="settings")).unwrap_or(profile.sidebar.len());profile.sidebar.insert(i,"telegram".into());}profile.sidebar_revision=3;}
    if profile.download_revision==0{profile.ask_download=true;profile.download_revision=1;}
    if profile.sound_revision==0{profile.sound_pack="ceramic".into();profile.sound_revision=1;}
    let (lock_enabled,locked)=crate::lock::state(&root.join("browser-lock.json"));
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR",if theme_is_dark(&profile.theme){"FF101010"}else{"FFFFFFFF"});
    let theme_policy=Rc::new(RefCell::new(ThemePolicy::from_profile(&profile)));
    let context=WebContext::new(Some(root.join(if private{"WebView2-Private"}else{"WebView2"})));
    let p=proxy.clone();
    let mut shell_context=WebContext::new(Some(root.join("Interface")));
    // The splash uses only bundled assets and is created before the main UI.
    let start_minimized=autostart&&profile.startup_minimized;
    let mut splash:Option<(Option<WebView>,Window,Instant)>=None;
    if !start_minimized&&!locked&&!private&&!secondary&&!detached&&profile.startup_animation&&profile.animations!="off"{
        if let Ok(w)=WindowBuilder::new().with_title("Seyl — Loading").with_visible(false).with_decorations(false).with_resizable(false).with_always_on_top(true).with_theme(Some(Theme::Dark)).with_inner_size(LogicalSize::new(320.0,320.0)).build(&event_loop){
            if let Some(m)=window.current_monitor().or_else(||w.current_monitor()){
                let pos=m.position();let ms=m.size();let ws=w.outer_size();
                w.set_outer_position(tao::dpi::PhysicalPosition::new(pos.x+(ms.width as i32-ws.width as i32)/2,pos.y+(ms.height as i32-ws.height as i32)/2));
            }
            // Paint a native loading label before Wry can block creating WebView2.
            use tao::platform::windows::WindowExtWindows;
            #[link(name="user32")]extern "system"{
                fn CreateWindowExW(ex:u32,class:*const u16,title:*const u16,style:u32,x:i32,y:i32,width:i32,height:i32,parent:isize,menu:isize,instance:isize,param:*const std::ffi::c_void)->isize;
                fn RedrawWindow(hwnd:isize,rect:*const std::ffi::c_void,region:isize,flags:u32)->i32;
            }
            let hwnd=w.hwnd() as isize;
            let size=w.inner_size();
            let class:Vec<u16>="STATIC".encode_utf16().chain(Some(0)).collect();
            let text:Vec<u16>="Seyl загружается…".encode_utf16().chain(Some(0)).collect();
            const WS_CHILD_VISIBLE_CLIPPED_CENTER_LABEL:u32=0x5400_0201;
            const RDW_PAINT_NOW_WITH_CHILDREN:u32=0x0185;
            // The parent owns this child; WebView2 paints over it when ready.
            unsafe{CreateWindowExW(0,class.as_ptr(),text.as_ptr(),WS_CHILD_VISIBLE_CLIPPED_CENTER_LABEL,0,0,size.width as i32,size.height as i32,hwnd,0,0,std::ptr::null());}
            w.set_visible(true);
            unsafe{RedrawWindow(hwnd,std::ptr::null(),0,RDW_PAINT_NOW_WITH_CHILDREN);}
            let start=Instant::now();
            let welcome=if profile.display_name.trim().is_empty(){"Welcome to Seyl".to_owned()}else{format!("Welcome, {}",profile.display_name)};
            let welcome=welcome.replace('&',"&amp;").replace('<',"&lt;").replace('>',"&gt;");
            let html=include_str!("../assets/splash.html").replace("Welcome to Seyl",&welcome);
            let view=WebViewBuilder::new_with_web_context(&mut shell_context).with_bounds(bounds(&w,true,true)).with_background_color((16,16,16,255)).with_html(html).with_navigation_handler(|u|u=="about:blank"||u.starts_with("data:text/html")).with_new_window_req_handler(|_,_|NewWindowResponse::Deny).with_browser_accelerator_keys(false).build_as_child(&w).ok();
            if view.is_some(){
                #[link(name="user32")]extern "system"{fn SetWindowRgn(hwnd:isize,rgn:isize,redraw:i32)->i32;}
                #[link(name="gdi32")]extern "system"{fn CreateRoundRectRgn(l:i32,t:i32,r:i32,b:i32,ew:i32,eh:i32)->isize;fn DeleteObject(obj:isize)->i32;}
                unsafe{let size=w.outer_size();let round=(32.0*w.scale_factor()) as i32;let region=CreateRoundRectRgn(0,0,size.width as i32+1,size.height as i32+1,round,round);if region!=0&&SetWindowRgn(hwnd,region,1)==0{DeleteObject(region);}}
            }
            splash=Some((view,w,start));
        }
    }
    let shell_ready=Rc::new(Cell::new(false));
    let ready=shell_ready.clone();
    let shell=WebViewBuilder::new_with_web_context(&mut shell_context)
        .with_bounds(bounds(&window,true,true)).with_background_color((13,13,13,255))
        .with_html(UI).with_incognito(private).with_browser_accelerator_keys(false)
        .with_on_page_load_handler(move |event, _| { if matches!(event, PageLoadEvent::Finished) { ready.set(true); } })
        .with_navigation_handler(|u|u=="about:blank" || u.starts_with("data:text/html"))
        .with_new_window_req_handler(|_,_|NewWindowResponse::Deny)
        .with_ipc_handler(move |req|{if req.body().len()<131072 {let _=p.send_event(Msg::Ui(req.body().clone()));}})
        .build_as_child(&window)?;
    // WebView2 silently ignores InPrivate on ancient versions; never open a private browsing page there.
    if private{let mut v=PWSTR::null();unsafe{shell.environment().BrowserVersionString(&mut v)?;}let version=take_pwstr(v);if version.split('.').next().and_then(|s|s.parse::<u32>().ok()).unwrap_or(0)<101{return Err("Обнови WebView2 Runtime для режима инкогнито".into());}}
    // HTML drag/drop in the chrome (tabs, shortcuts) needs the native drop target.
    // shell.html rejects external files; the independent page views still accept them.
    allow_native_drop(&shell,true);
    configure_view(&shell,&profile.theme,false);
    let make_tab=|id:u64,e:&SessionTab|Tab{favicon_uri:String::new(),favicon:e.restored_icon(),opener:None,id,url:e.url.clone(),title:if e.title.trim().is_empty(){if e.url==HOME{"Новая вкладка".into()}else{local_file::title(&e.url).unwrap_or_else(||host(&e.url))}}else{e.title.clone()},view:None,used:Instant::now(),pinned:e.pinned,generation:0,muted:e.muted,audible:false,guard:Rc::new(Cell::new(true)),media_guard:Rc::new(Cell::new(true)),visible:Cell::new(false),low:Cell::new(false),suspend_requested:Rc::new(Cell::new(false))};
    let home=SessionTab{title:"Новая вкладка".into(),url:HOME.into(),pinned:false,muted:false,favicon:String::new()};
    let mut initial=Vec::new();
    let restoring=!private&&!secondary&&!detached&&profile.restore_session;
    if restoring {
        // Legacy sessions stored only web tabs; an absent selection meant the home tab.
        if profile.last_active_index.is_none(){initial.push(make_tab(1,&home));}
        for e in profile.open_tabs.iter().filter(|e|e.url==HOME||web_url(&e.url)||local_file::is_url(&e.url)){if initial.len()>=MAX_TABS{break;}initial.push(make_tab(initial.len() as u64+1,e));}
    }
    if initial.is_empty(){initial.push(make_tab(1,&home));}
    let restored_active=if restoring{profile.last_active_index.and_then(|i|initial.get(i)).map(|t|t.id).unwrap_or(1)}else{1};
    let next=initial.len() as u64+1;
    let ad_settings=Rc::new(RefCell::new(profile.ad.clone()));
    let ad_engine=Rc::new(RefCell::new(crate::adfilter::engine(&crate::adfilter::cached(&root))));
    let download_settings=Rc::new(RefCell::new((profile.download_dir.clone(),profile.ask_download)));
    let autostart_registered=!private&&crate::autostart::registered();
    let mut b=Browser{update_phase:"idle".into(),update_status:"Проверка ещё не выполнялась".into(),update_offer:None,update_staged:None,update_busy:false,update_percent:0,update_exit:false,autostart_registered,tabs:initial,active:restored_active,next,shell,context,_shell_context:shell_context,extension_view:None,extensions:Rc::new(RefCell::new(Vec::new())),downloads_live:Rc::new(RefCell::new(Vec::new())),download_settings,download_dialogs:Default::default(),download_reviews:Default::default(),active_download_review:None,consent:None,profile,file,window,proxy,panel:String::new(),theme_policy,status:String::new(),focused:true,dirty:false,private,chat:None,chat_open:false,translator:None,preview:None,ad_settings,blocked:Rc::new(Cell::new(0)),ad_errors:false,ad_engine,ad_list_count:0,ad_updating:false,picker:None,last_private:None,translated:HashSet::new(),last_restore:None,secondary,oauth_busy:false,locked,lock_enabled,last_unlock:None,download_notice:None,overlay_rects:Vec::new(),zoom_notice:None,pending_transfer:None,installing:false,exit_after_transfer:false,modal_open:false,chrome_edit:false,browser_fullscreen:false,video_fullscreen:None,suppress_video_fullscreen:None,shell_hidden:Cell::new(false)};
    if let Some(url)=external{if !b.locked{if b.tabs[b.index()].url==HOME||url==HOME||b.tabs.len()>=MAX_TABS{b.navigate(&url);}else{b.add(url.clone());}}else if !private&&(web_url(&url)||local_file::is_url(&url)){let _=crate::external_links::queue(b.root(),&url);}}else if !b.locked{b.wake();}
    b.update_filters();
    if !private&&!secondary{std::thread::spawn(default_browser::repair_if_registered);}
    b.dirty=!private&&!secondary;b.save();b.refresh();
    if !private{crate::transfer::register(b.parent_hwnd());if !secondary{crate::transfer::register_primary(b.parent_hwnd());}}
    if splash.is_none(){b.window.set_visible(true);if start_minimized{b.window.set_minimized(true);}}
    if detached {#[link(name="user32")]extern "system"{fn SetForegroundWindow(hwnd:isize)->i32;fn GetAncestor(hwnd:isize,flags:u32)->isize;fn BringWindowToTop(hwnd:isize)->i32;}unsafe{let h=GetAncestor(b.shell.hwnd().0 as isize,2);BringWindowToTop(h);SetForegroundWindow(h);}}
    #[link(name="user32")]extern "system"{fn GetAsyncKeyState(key:i32)->i16;}
    let mut chord=false;let mut restore_chord=false;let mut downloads_chord=false;let mut click_was=false;let mut esc_was=false;
    let mut last_tick=Instant::now();let mut last_system_dark=theme_is_dark(&b.profile.theme);
    let mut foreground_was=false;let mut last_fullscreen=Instant::now();let mut last_memory=Instant::now();
    let mut last_audio=Instant::now();let mut last_cosmetic=Instant::now();let mut last_filter_update=Instant::now();
    let mut last_zoom=Instant::now();
    let mut last_lock_check=Instant::now();
    let mut splash_fade:Option<Instant>=None;
    let mut update_due=Instant::now()+Duration::from_secs(45);
    event_loop.run(move |event,_,flow| {
        *flow=ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(if b.focused||splash.is_some(){35}else{250}));
        if last_lock_check.elapsed()>=Duration::from_millis(250){last_lock_check=Instant::now();b.update_lock_state();b.poll_transfer();b.poll_external();if b.exit_after_transfer{b.cancel_download_type_reviews();*flow=ControlFlow::Exit;return;}}
        match event {
            Event::WindowEvent{event,window_id,..} if window_id==b.window.id()=>match event {
                WindowEvent::CloseRequested=>{b.cancel_download_type_reviews();b.dirty=true;b.save();*flow=ControlFlow::Exit;},
                WindowEvent::Resized(_)|WindowEvent::ScaleFactorChanged{..}=>b.layout(),
                WindowEvent::Moved(_)=>b.notify_webview_positions(),
                WindowEvent::Focused(_)=>{}, _=>{}
            },
            Event::UserEvent(Msg::PipResult(id,generation,message))=>{if !b.locked&&b.active==id&&b.tabs.iter().any(|t|t.id==id&&t.generation==generation){b.status=message;b.notify();}},
            Event::UserEvent(Msg::UpdateChecked(result))=>{b.update_busy=false;match result{Ok(Some(r))=>{b.update_status=format!("Доступна версия {}",r.version);b.update_phase="available".into();b.update_offer=Some(r);if !b.locked{b.status=b.update_status.clone();b.notify();}if b.profile.update_auto&&b.profile.update_download{b.update_start_download();}},Ok(None)=>{b.update_phase="current".into();b.update_status="Новых совместимых релизов нет".into();},Err(e)=>{b.update_phase="error".into();b.update_status=e;}}b.sync();},
            Event::UserEvent(Msg::UpdateProgress(n))=>{b.update_percent=n;b.sync();},
            Event::UserEvent(Msg::UpdateReady(result))=>{b.update_busy=false;match result{Ok(stage)=>{b.update_phase="ready".into();b.update_status=format!("Версия {} готова к установке",stage.version);b.update_staged=Some(stage);if !b.locked{b.status=b.update_status.clone();b.notify();}},Err(e)=>{b.update_phase="available".into();b.update_status=e;}}b.sync();},
            Event::UserEvent(Msg::PageFocus(id,generation))=>{if b.active==id&&b.tabs.iter().any(|t|t.id==id&&t.generation==generation&&t.view.is_some())&&b.page_owns_focus(){b.chrome_edit=false;}},
            Event::UserEvent(Msg::FullscreenChanged(id,generation))=>{if b.active==id&&b.tabs.iter().any(|t|t.id==id&&t.generation==generation&&t.view.is_some()){b.poll_fullscreen();}},
            Event::UserEvent(Msg::Ui(s))=>{if let Ok(c)=serde_json::from_str::<Command>(&s){if c.action=="window_close" {b.cancel_download_type_reviews();b.dirty=true;b.save();*flow=ControlFlow::Exit;}else{b.command(c);}}},
            Event::UserEvent(Msg::ExtensionChanged(msg))=>{b.status=msg;b.refresh_extensions();b.sync();b.notify();},
            Event::UserEvent(Msg::CrxRequest(id))=>b.crx_request(id),
            Event::UserEvent(Msg::CrxReady(result))=>b.crx_ready(result),
            Event::UserEvent(Msg::DownloadChanged)=>{b.sync();},
            Event::UserEvent(Msg::DownloadSecurity)=>{b.poll_download_type_review();},
            Event::UserEvent(Msg::DownloadDialog)=>{let task=b.download_dialogs.borrow_mut().pop_front();if let Some(task)=task{task(&b.window);}},
            Event::UserEvent(Msg::DownloadStarted(id))=>{if b.panel!="downloads"&&!b.locked{b.show_download_notice(id);}else{b.refresh();}},
            Event::UserEvent(Msg::OAuth(result))=>{b.oauth_busy=false;match result{Ok((name,avatar,provider,email))=>{b.profile.google_email=email;b.profile.display_name=name;b.profile.avatar=avatar;b.profile.provider=provider;b.dirty=true;},Err(e)=>b.status=e}b.save();b.sync();},
            Event::UserEvent(Msg::Popup(id,generation,u))=>{if b.locked||!b.tabs.iter().any(|t|t.id==id&&t.generation==generation&&t.view.is_some()){return}b.add_with_opener(u,Some(id));b.dirty=true;b.save();b.refresh();b.focus_page();},
            Event::UserEvent(Msg::PreviewLink(id,generation,u,request))=>b.open_preview_link(id,generation,u,request),
            Event::UserEvent(Msg::PreviewLoaded)=>b.sync_preview(),
            Event::UserEvent(Msg::TranslateSelection(id,generation,text))=>{if b.valid_aux_source(id,generation){b.status.clear();b.show_translator(&text);b.refresh();if !b.status.is_empty(){b.notify();}}},
            Event::UserEvent(Msg::Link(id,generation,u,background,request))=>b.open_link(id,generation,u,background,request),
            Event::UserEvent(Msg::Loaded(id,generation,u))=>b.loaded(id,generation,u),
            Event::UserEvent(Msg::Language(id,generation,url,lang))=>b.auto_translate(id,generation,url,lang),
            Event::UserEvent(Msg::Favicon(id,generation,url,uri,icon))=>b.accept_favicon(id,generation,url,uri,icon),
            Event::UserEvent(Msg::Title(id,generation,_title))=>{if b.tabs.iter().any(|t|t.id==id&&t.generation==generation&&t.view.is_some()){b.poll_metadata();}},
            Event::UserEvent(Msg::FiltersReady(bytes,count))=>{if !bytes.is_empty(){let mut engine=crate::adfilter::engine("");if engine.deserialize(&bytes).is_ok(){*b.ad_engine.borrow_mut()=engine;}}b.ad_list_count=count;b.ad_updating=false;b.request_cosmetic(b.active);b.sync();},
            Event::UserEvent(Msg::Cosmetic(id,generation,url,classes,ids))=>b.apply_cosmetic(id,generation,&url,classes,ids),
            Event::UserEvent(Msg::Pick(id,generation,url,token,selector))=>b.accept_picker(id,generation,&url,&token,&selector),
            _=>{}
        }
        if b.update_exit{*flow=ControlFlow::Exit;return;}
        if !matches!(*flow,ControlFlow::Exit)&&Instant::now()>=update_due&&!b.locked{update_due=Instant::now()+Duration::from_secs(4*3600);if b.profile.update_auto&&!b.update_busy&&b.update_staged.is_none(){b.update_check();}}
        // Do not fade the startup window until the local shell is ready. A timeout
        // avoids trapping the user behind a splash if the load event is missing.
        if let Some((view,_,start))=splash.as_ref(){
            if splash_fade.is_none()&&(shell_ready.get()||start.elapsed()>=Duration::from_secs(10)){
                if let Some(view)=view{
                    let _=view.evaluate_script("document.documentElement.classList.add('leaving')");
                    splash_fade=Some(Instant::now());
                }else{
                    splash_fade=Some(Instant::now()-Duration::from_millis(220));
                }
            }
        }
        if splash_fade.map(|t|t.elapsed()>=Duration::from_millis(220)).unwrap_or(false)&&splash.is_some(){
            b.window.set_visible(true);b.refresh();splash.take();
            #[link(name="user32")]extern "system"{fn SetForegroundWindow(hwnd:isize)->i32;fn GetAncestor(hwnd:isize,flags:u32)->isize;}
            unsafe{SetForegroundWindow(GetAncestor(b.shell.hwnd().0 as isize,2));}
        }
        if !matches!(*flow,ControlFlow::Exit){
            let fg=b.is_foreground();b.focused=fg;
            if fg&&b.page_owns_focus(){b.chrome_edit=false;}
            if fg&&!foreground_was{b.focus_page();}foreground_was=fg;
            if last_fullscreen.elapsed()>=Duration::from_secs(1){last_fullscreen=Instant::now();b.poll_fullscreen();}
            b.poll_download_type_review();
        }
        if last_audio.elapsed()>=Duration::from_millis(750){last_audio=Instant::now();b.poll_audio();b.poll_metadata();b.poll_downloads();b.poll_vault_consent();b.update_notice();}
        if last_memory.elapsed()>=Duration::from_secs(5){last_memory=Instant::now();b.memory();}
        if last_cosmetic.elapsed()>=Duration::from_secs(12){last_cosmetic=Instant::now();if b.focused&&!b.locked{b.request_cosmetic(b.active);}}
        if last_filter_update.elapsed()>=Duration::from_secs(3600){last_filter_update=Instant::now();b.update_filters();}
        if b.focused&&!b.locked&&last_zoom.elapsed()>=Duration::from_millis(150){last_zoom=Instant::now();b.poll_zoom();}
        if last_tick.elapsed()>=Duration::from_secs(15){last_tick=Instant::now();if b.profile.memory_mode=="maximum"{b.discard(false);}let dark=theme_is_dark(&b.profile.theme);if b.profile.theme=="system"&&dark!=last_system_dark{b.apply_theme();b.sync();}last_system_dark=dark;}
        let down=|k|unsafe{GetAsyncKeyState(k)<0};let foreground=!b.locked&&!b.modal_open&&b.is_foreground();let pressed=foreground&&down(0x11)&&down(0x10)&&down(0x4e);if pressed&&!chord{b.launch_private();b.sync();}chord=pressed;let restore_pressed=foreground&&down(0x11)&&down(0x10)&&down(0x54);if restore_pressed&&!restore_chord{b.restore(0);b.save();b.refresh();}restore_chord=restore_pressed;let jp=foreground&&down(0x11)&&down(0x4a);if jp&&!downloads_chord&&b.panel!="downloads"{b.panel="downloads".into();b.refresh();}downloads_chord=jp;
        let esc=foreground&&down(0x1b);if esc&&!esc_was&&!b.modal_open{if b.video_fullscreen.is_some(){b.leave_video_fullscreen();b.layout();b.focus_page();}else if b.browser_fullscreen{b.browser_fullscreen=false;b.set_native_fullscreen();b.layout();b.focus_page();}else if b.preview.is_some(){b.close_preview();}else if !b.panel.is_empty(){b.panel.clear();b.refresh();b.focus_page();}}esc_was=esc;
        let click=foreground&&down(1);if click&&!click_was&&(b.drawer()||b.preview_visible()&&b.preview.as_ref().map(|p|!p.pinned).unwrap_or(false)){#[repr(C)]struct Pt{x:i32,y:i32}#[link(name="user32")]extern "system"{fn GetCursorPos(p:*mut Pt)->i32;fn ScreenToClient(h:isize,p:*mut Pt)->i32;fn GetAncestor(h:isize,f:u32)->isize;}let mut p=Pt{x:0,y:0};unsafe{if GetCursorPos(&mut p)!=0&&ScreenToClient(GetAncestor(b.shell.hwnd().0 as isize,2),&mut p)!=0{let scale=b.window.scale_factor();let edge=(if b.profile.sidebar_hidden{DRAWER}else{SIDE+DRAWER})*scale;if b.drawer()&&p.x as f64>edge&&p.y as f64>TOP*scale{b.panel.clear();b.refresh();}if b.preview_visible()&&b.preview.as_ref().map(|v|!v.pinned).unwrap_or(false){if let Some([x,y,w,h])=b.preview_rect(){let px=p.x as f64/scale;let py=p.y as f64/scale;if px<x as f64||py<y as f64||px>(x+w) as f64||py>(y+h) as f64{b.preview.take();b.refresh();}}}}}}click_was=click;
        if !matches!(*flow,ControlFlow::Exit){*flow=ControlFlow::WaitUntil(Instant::now()+Duration::from_millis(if b.focused||splash.is_some(){35}else{250}));}
    })
}

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, Read, Seek, SeekFrom, Write};
use std::os::fd::AsRawFd;
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::os::raw::{c_int, c_long, c_ulong};

#[derive(Clone, Copy, Debug, PartialEq, Eq)] struct Rect { x:i32, y:i32, w:i32, h:i32 }
impl Rect { fn contains(self,x:i32,y:i32)->bool{x>=self.x&&y>=self.y&&x<self.x+self.w&&y<self.y+self.h} fn intersect(self,o:Rect)->Option<Rect>{let x=self.x.max(o.x);let y=self.y.max(o.y);let r=(self.x+self.w).min(o.x+o.w);let b=(self.y+self.h).min(o.y+o.h);if r<=x||b<=y{None}else{Some(Rect{x,y,w:r-x,h:b-y})}} }
struct Framebuffer { w:usize,h:usize,pixels:Vec<u32>,damage:Vec<Rect> }
impl Framebuffer {
 fn new(w:usize,h:usize)->Self{let w=w.clamp(320,4096);let h=h.clamp(200,4096);Self{w,h,pixels:vec![0xff000000;w*h],damage:Vec::new()}}
 fn rect(&mut self,r:Rect,c:u32){if let Some(q)=r.intersect(Rect{x:0,y:0,w:self.w as i32,h:self.h as i32}){for y in q.y..q.y+q.h{for x in q.x..q.x+q.w{self.blend(x,y,c);}}self.damage.push(q);}}
 fn blend(&mut self,x:i32,y:i32,c:u32){if x<0||y<0||x>=self.w as i32||y>=self.h as i32{return}let i=y as usize*self.w+x as usize;let a=(c>>24)&255; if a==255{self.pixels[i]=c;return}let d=self.pixels[i];let inv=255-a;let mut out=0xff000000;for shift in [16,8,0]{let s=(c>>shift)&255;let v=(d>>shift)&255;out|=((s*a+v*inv+127)/255)<<shift;}self.pixels[i]=out;}
 fn border(&mut self,r:Rect,t:i32,c:u32){self.rect(Rect{x:r.x,y:r.y,w:r.w,h:t},c);self.rect(Rect{x:r.x,y:r.y+r.h-t,w:r.w,h:t},c);self.rect(Rect{x:r.x,y:r.y,w:t,h:r.h},c);self.rect(Rect{x:r.x+r.w-t,y:r.y,w:t,h:r.h},c);}
 fn text(&mut self,x:i32,y:i32,s:&str,c:u32,scale:i32){let mut px=x;for ch in s.chars(){let rows=glyph(ch);for (yy,row) in rows.iter().enumerate(){for xx in 0..5{if row&(1<<(4-xx))!=0{self.rect(Rect{x:px+xx*scale,y:y+yy as i32*scale,w:scale,h:scale},c);}}}px+=6*scale;}}
 fn ppm(&self,path:&str)->io::Result<()>{let mut f=File::create(path)?;write!(f,"P6\n{} {}\n255\n",self.w,self.h)?;for p in &self.pixels{f.write_all(&[((p>>16)&255)as u8,((p>>8)&255)as u8,(p&255)as u8])?;}Ok(())}
 fn bmp(&self,path:&str)->io::Result<()>{let mut f=File::create(path)?;let data=(self.w*self.h*4)as u32;f.write_all(b"BM")?;f.write_all(&(54u32+data).to_le_bytes())?;f.write_all(&[0;4])?;f.write_all(&54u32.to_le_bytes())?;f.write_all(&40u32.to_le_bytes())?;f.write_all(&(self.w as i32).to_le_bytes())?;f.write_all(&(self.h as i32).to_le_bytes())?;f.write_all(&1u16.to_le_bytes())?;f.write_all(&32u16.to_le_bytes())?;f.write_all(&[0;24])?;for p in self.pixels.iter().rev(){f.write_all(&[(p&255)as u8,((p>>8)&255)as u8,((p>>16)&255)as u8,255])?;}Ok(())}
 fn raw(&self,path:&str)->io::Result<()>{let mut f=File::create(path)?;for p in &self.pixels{f.write_all(&p.to_le_bytes())?;}Ok(())}
}
fn glyph(c:char)->[u8;7]{match c.to_ascii_uppercase(){'A'=>[14,17,17,31,17,17,17],'B'=>[30,17,17,30,17,17,30],'C'=>[14,17,16,16,16,17,14],'D'=>[30,17,17,17,17,17,30],'E'=>[31,16,16,30,16,16,31],'F'=>[31,16,16,30,16,16,16],'G'=>[14,17,16,23,17,17,15],'H'=>[17,17,17,31,17,17,17],'I'=>[14,4,4,4,4,4,14],'J'=>[7,2,2,2,18,18,12],'K'=>[17,18,20,24,20,18,17],'L'=>[16,16,16,16,16,16,31],'M'=>[17,27,21,21,17,17,17],'N'=>[17,25,21,19,17,17,17],'O'=>[14,17,17,17,17,17,14],'P'=>[30,17,17,30,16,16,16],'Q'=>[14,17,17,17,21,18,13],'R'=>[30,17,17,30,20,18,17],'S'=>[15,16,16,14,1,1,30],'T'=>[31,4,4,4,4,4,4],'U'=>[17,17,17,17,17,17,14],'V'=>[17,17,17,17,17,10,4],'W'=>[17,17,17,21,21,21,10],'X'=>[17,17,10,4,10,17,17],'Y'=>[17,17,10,4,4,4,4],'Z'=>[31,1,2,4,8,16,31],'0'=>[14,17,19,21,25,17,14],'1'=>[4,12,4,4,4,4,14],'2'=>[14,17,1,2,4,8,31],'3'=>[30,1,1,14,1,1,30],'4'=>[2,6,10,18,31,2,2],'5'=>[31,16,16,30,1,1,30],'6'=>[14,16,16,30,17,17,14],'7'=>[31,1,2,4,8,8,8],'8'=>[14,17,17,14,17,17,14],'9'=>[14,17,17,15,1,1,14],':'=>[0,4,4,0,4,4,0],'.'=>[0,0,0,0,0,4,4],'-'=>[0,0,0,31,0,0,0],'/'=>[1,2,2,4,8,8,16],' '=>[0;7],_=>[31,17,1,2,4,0,4]}}
#[derive(Clone)] struct Window { title:String, rect:Rect, color:u32, minimized:bool }
struct WindowManager { windows:Vec<Window>, focus:usize, start:bool, cursor:(i32,i32), dragging:Option<(usize,i32,i32)>, taskbar_top:i32 }
impl WindowManager {
 fn new(height:i32)->Self{Self{windows:vec![Window{title:"FILE EXPLORER".into(),rect:Rect{x:90,y:80,w:390,h:260},color:0xfff2f4f8,minimized:false},Window{title:"SYSTEM SETTINGS".into(),rect:Rect{x:270,y:155,w:390,h:245},color:0xfff8f8fb,minimized:false}],focus:1,start:false,cursor:(60,60),dragging:None,taskbar_top:height-42}}
 fn focus_at(&mut self,x:i32,y:i32)->Option<usize>{for i in (0..self.windows.len()).rev(){if !self.windows[i].minimized&&self.windows[i].rect.contains(x,y){let win=self.windows.remove(i);self.windows.push(win);self.focus=self.windows.len()-1;return Some(self.focus)}}None}
 fn open_app(&mut self,index:usize){
  let (title,color)=match index{0=>("FILE EXPLORER",0xfff2f4f8),1=>("WEB BROWSER",0xfff8f8fb),2=>("SYSTEM SETTINGS",0xfff8f8fb),3=>("POWER OPTIONS",0xfff8f8fb),_=>("TRASH",0xfff2f4f8)};
  if self.windows.len()>=10 {return}
  let offset=(self.windows.len() as i32*24)%120;
  self.windows.push(Window{title:title.into(),rect:Rect{x:100+offset,y:70+offset/2,w:500,h:340},color,minimized:false});
  self.focus=self.windows.len()-1;
 }
 fn click(&mut self,x:i32,y:i32){
  self.cursor=(x,y);
  if self.start {
   let h=self.taskbar_top+42; let sy=h-350;
   if x>=25&&x<325&&y>=sy+65&&y<sy+65+4*54 {let app=((y-(sy+65))/54) as usize;self.start=false;self.open_app(app);}
   else {self.start=false;}
   return;
  }
  if y>=self.taskbar_top && x<110 {self.start=true;return}
  if let Some(i)=self.focus_at(x,y){let r=self.windows[i].rect;if y<r.y+30{if x>r.x+r.w-26{self.windows.remove(i);if self.windows.is_empty(){self.focus=0}else{self.focus=self.focus.min(self.windows.len()-1)}}else if x>r.x+r.w-49{self.windows[i].minimized=true;}else{self.dragging=Some((i,x-r.x,y-r.y));}}return;}
  // Desktop shortcut grid: Files, Browser, Settings, Trash.
  if y>=85&&y<145&&x>=30&&x<180 {self.open_app(if x<105{0}else{1});return}
  if y>=177&&y<237&&x>=30&&x<180 {self.open_app(if x<105{2}else{4});return}
 }
 fn pointer_move(&mut self,dx:i32,dy:i32,max_w:i32,max_h:i32){
  self.cursor.0=(self.cursor.0+dx).clamp(0,max_w.saturating_sub(1));
  self.cursor.1=(self.cursor.1+dy).clamp(0,max_h.saturating_sub(1));
  if let Some((i,ox,oy))=self.dragging { if let Some(win)=self.windows.get_mut(i) { win.rect.x=(self.cursor.0-ox).clamp(0,max_w.saturating_sub(win.rect.w).max(0)); win.rect.y=(self.cursor.1-oy).clamp(0,max_h.saturating_sub(win.rect.h).max(0)); } }
 }
 fn pointer_button(&mut self,down:bool){ if down { self.click(self.cursor.0,self.cursor.1); } else { self.dragging=None; } }
 fn command(&mut self,line:&str)->bool{let p:Vec<&str>=line.split_whitespace().collect();match p.first().copied().unwrap_or(""){ "quit"=>return false,"start"|"toggle"=>self.start=!self.start,"focus"=>if let Some(n)=p.get(1).and_then(|v|v.parse::<usize>().ok()){if n<self.windows.len(){let mut win=self.windows.remove(n);win.minimized=false;self.windows.push(win);self.focus=self.windows.len()-1}},"move"=>if p.len()>=3{if let(Ok(x),Ok(y))=(p[1].parse(),p[2].parse()){self.cursor=(x,y);if let Some((i,dx,dy))=self.dragging{self.windows[i].rect.x=x-dx;self.windows[i].rect.y=y-dy;}}},"release"=>self.dragging=None,"click"=>if p.len()>=3{if let(Ok(x),Ok(y))=(p[1].parse(),p[2].parse()){self.click(x,y)}},"minimize"=>if let Some(w)=self.windows.get_mut(self.focus){w.minimized=true},"restore"=>if let Some(w)=self.windows.get_mut(self.focus){w.minimized=false},_=>eprintln!("unknown command: {line}")}true}
}
trait Backend { fn present(&mut self,fb:&Framebuffer)->io::Result<()>; fn label(&self)->&str; }
struct SnapshotBackend { path:String,format:String }
impl Backend for SnapshotBackend{
 fn present(&mut self,fb:&Framebuffer)->io::Result<()>{match self.format.as_str(){"bmp"=>fb.bmp(&self.path),"raw"=>fb.raw(&self.path),_=>fb.ppm(&self.path)}}
 fn label(&self)->&str{&self.path}
}

fn option_value<'a>(args:&'a [String],key:&str,default:&'a str)->&'a str{
 args.windows(2).find(|w|w[0]==key).map(|w|w[1].as_str()).unwrap_or(default)
}

#[repr(C)]
#[derive(Clone,Copy,Default)]
struct FbBitfield { offset:u32, length:u32, msb_right:u32 }
#[repr(C)]
#[derive(Clone,Copy,Default)]
struct FbVarScreeninfo {
 xres:u32,yres:u32,xres_virtual:u32,yres_virtual:u32,xoffset:u32,yoffset:u32,
 bits_per_pixel:u32,grayscale:u32,red:FbBitfield,green:FbBitfield,blue:FbBitfield,transp:FbBitfield,
 nonstd:u32,activate:u32,height:u32,width:u32,accel_flags:u32,pixclock:u32,left_margin:u32,right_margin:u32,
 upper_margin:u32,lower_margin:u32,hsync_len:u32,vsync_len:u32,sync:u32,vmode:u32,rotate:u32,colorspace:u32,
 reserved:[u32;4],
}
#[repr(C)]
#[derive(Clone,Copy)]
struct FbFixScreeninfo {
 id:[u8;16],smem_start:c_ulong,smem_len:u32,kind:u32,type_aux:u32,visual:u32,
 xpanstep:u16,ypanstep:u16,ywrapstep:u16,line_length:u32,mmio_start:c_ulong,mmio_len:u32,
 accel:u32,capabilities:u16,reserved:[u16;2],
}
impl Default for FbFixScreeninfo { fn default()->Self{unsafe{std::mem::zeroed()}} }
#[cfg(target_os="linux")]
unsafe extern "C" { fn ioctl(fd:c_int,request:c_ulong,...)->c_int; }

struct FbdevBackend { file:File, var:FbVarScreeninfo, fix:FbFixScreeninfo, path:String, width:usize, height:usize }
impl FbdevBackend {
 fn open(path:&str)->io::Result<Self>{
  let file=OpenOptions::new().read(true).write(true).open(path)?;
  let mut var=FbVarScreeninfo::default(); let mut fix=FbFixScreeninfo::default();
  #[cfg(target_os="linux")]
  unsafe {
   if ioctl(file.as_raw_fd(),0x4600,&mut var as *mut FbVarScreeninfo)<0 { return Err(io::Error::last_os_error()); }
   if ioctl(file.as_raw_fd(),0x4602,&mut fix as *mut FbFixScreeninfo)<0 { return Err(io::Error::last_os_error()); }
  }
  #[cfg(not(target_os="linux"))]
  return Err(io::Error::new(io::ErrorKind::Unsupported,"fbdev is Linux-only"));
  if var.xres==0||var.yres==0||var.xres>4096||var.yres>4096 { return Err(io::Error::new(io::ErrorKind::InvalidData,format!("unsupported framebuffer geometry {}x{}",var.xres,var.yres))); }
  if !matches!(var.bits_per_pixel,16|24|32) { return Err(io::Error::new(io::ErrorKind::Unsupported,format!("{} bits-per-pixel is unsupported (use 16, 24 or 32)",var.bits_per_pixel))); }
  let bytes=((var.bits_per_pixel+7)/8) as usize;
  if (fix.line_length as usize) < (var.xres_virtual as usize*bytes) || var.xoffset.saturating_add(var.xres)>var.xres_virtual || var.yoffset.saturating_add(var.yres)>var.yres_virtual { return Err(io::Error::new(io::ErrorKind::InvalidData,"framebuffer virtual geometry or line_length is inconsistent")); }
  if fix.visual!=2 { return Err(io::Error::new(io::ErrorKind::Unsupported,format!("framebuffer visual type {} is not true-colour",fix.visual))); }
  Ok(Self{file,var,fix,path:path.to_owned(),width:var.xres as usize,height:var.yres as usize})
 }
 fn component(value:u8,bits:FbBitfield)->u32 {
  if bits.length==0||bits.offset>=32{return 0}
  let mask=if bits.length>=32 {u32::MAX} else {(1u32<<bits.length)-1};
  (((value as u64*mask as u64+127)/255) as u32 & mask).wrapping_shl(bits.offset)
 }
 fn pack(&self,p:u32)->u32 {
  let r=((p>>16)&255) as u8; let g=((p>>8)&255) as u8; let b=(p&255) as u8;
  Self::component(r,self.var.red)|Self::component(g,self.var.green)|Self::component(b,self.var.blue)|Self::component(255,self.var.transp)
 }
}
impl Backend for FbdevBackend {
 fn present(&mut self,fb:&Framebuffer)->io::Result<()> {
  let bytes=((self.var.bits_per_pixel+7)/8) as usize;
  let stride=self.fix.line_length as usize;
  let mut image=vec![0u8;stride*fb.h];
  let start=self.var.xoffset as usize*bytes;
  for y in 0..fb.h {
   let row_start=y*stride;
   for x in 0..fb.w {
    let px=self.pack(fb.pixels[y*fb.w+x]);
    let encoded=px.to_le_bytes();
    let at=row_start+start+x*bytes;
    image[at..at+bytes].copy_from_slice(&encoded[..bytes]);
   }
  }
  let offset=self.var.yoffset as u64*stride as u64;
  self.file.seek(SeekFrom::Start(offset))?;
  self.file.write_all(&image)?;
  Ok(())
 }
 fn label(&self)->&str{&self.path}
}

#[derive(Clone,Copy,Debug)]
enum PointerEvent { Move(i32,i32), Button(bool), ToggleStart, Escape, Enter }
#[repr(C)]
#[derive(Default)]
struct LinuxInputEvent { seconds:c_long,microseconds:c_long,event_type:u16,code:u16,value:i32 }
fn evdev_thread()->Receiver<PointerEvent>{
 let(tx,rx)=mpsc::channel();
 #[cfg(target_os="linux")]
 if let Ok(entries)=std::fs::read_dir("/dev/input") {
  for entry in entries.flatten(){
   let path=entry.path();
   if !path.file_name().and_then(|n|n.to_str()).map(|n|n.starts_with("event")).unwrap_or(false){continue}
   let tx=tx.clone();
   thread::spawn(move||{
    let mut file=match OpenOptions::new().read(true).open(&path){Ok(f)=>f,Err(_)=>return};
    loop {
     let mut event=LinuxInputEvent::default();
     let bytes=unsafe{std::slice::from_raw_parts_mut((&mut event as *mut LinuxInputEvent).cast::<u8>(),std::mem::size_of::<LinuxInputEvent>())};
     if file.read_exact(bytes).is_err(){break}
     let msg=match (event.event_type,event.code,event.value){
      (2,0,v) if v!=0=>Some(PointerEvent::Move(v,0)),
      (2,1,v) if v!=0=>Some(PointerEvent::Move(0,v)),
      (1,0x110,1)=>Some(PointerEvent::Button(true)),
      (1,0x110,0)=>Some(PointerEvent::Button(false)),
      (1,125,1)=>Some(PointerEvent::ToggleStart),
      (1,1,1)=>Some(PointerEvent::Escape),
      (1,28,1)=>Some(PointerEvent::Enter),
      (1,103,1)=>Some(PointerEvent::Move(0,-18)),
      (1,108,1)=>Some(PointerEvent::Move(0,18)),
      (1,105,1)=>Some(PointerEvent::Move(-18,0)),
      (1,106,1)=>Some(PointerEvent::Move(18,0)),
      _=>None,
     };
     if let Some(msg)=msg { if tx.send(msg).is_err(){break} }
    }
   });
  }
 }
 drop(tx); rx
}
fn draw(f:&mut Framebuffer,wm:&WindowManager){let w=f.w as i32;let h=f.h as i32;
 f.rect(Rect{x:0,y:0,w,h},0xff182b4b);for y in 0..h{let shade=(y*28/h)as u32;f.rect(Rect{x:0,y,w,h:1},0xff102040+shade*0x00010101);} // wallpaper gradient
 f.text(28,24,"MIRAOS DESKTOP",0xffdceaff,2);
 for (i,label) in ["FILES","BROWSER","SETTINGS","TRASH"].iter().enumerate(){let x=32+(i as i32%2)*76;let y=85+(i as i32/2)*92;f.rect(Rect{x:x+12,y,w:30,h:30},[0xff65a9e8,0xff42b7a5,0xffa58be8,0xffd5dce8][i]);f.border(Rect{x:x+12,y,w:30,h:30},1,0xffe8f0ff);f.text(x,y+38,label,0xffffffff,1);}
 for (i,win) in wm.windows.iter().enumerate(){if win.minimized{continue}let r=win.rect;f.rect(Rect{x:r.x+5,y:r.y+7,w:r.w,h:r.h},0x66000000);f.rect(r,win.color);f.border(r,1,0xff69788e);f.rect(Rect{x:r.x,y:r.y,w:r.w,h:30},if i==wm.focus{0xff1768b5}else{0xff46566c});f.text(r.x+12,r.y+10,&win.title,0xffffffff,1);for (j,c) in [0xffd9e2ef,0xffe45e61].iter().enumerate(){f.rect(Rect{x:r.x+r.w-44+j as i32*21,y:r.y+7,w:14,h:14},*c);}let (heading,items)=match win.title.as_str(){"WEB BROWSER"=>("MIRA BROWSER",["HOME PAGE","BOOKMARKS","DOWNLOADS","NETWORK STATUS"]),"SYSTEM SETTINGS"=>("PERSONALIZATION     DISPLAY",["LIGHT THEME","RESOLUTION","SOUND","NETWORK"]),"POWER OPTIONS"=>("SYSTEM POWER",["LOCK SESSION","SUSPEND","RESTART","SHUT DOWN"]),"TRASH"=>("RECYCLE BIN",["EMPTY","DELETED ITEMS","RESTORE","PROPERTIES"]),_=>("QUICK ACCESS     RECENT FILES",["DOCUMENTS","DOWNLOADS","PICTURES","THIS PC"])};f.text(r.x+18,r.y+55,heading,0xff26374c,1);f.rect(Rect{x:r.x+18,y:r.y+80,w:r.w-36,h:1},0xffcbd3df);for row in 0..4{f.rect(Rect{x:r.x+20,y:r.y+98+row*27,w:18,h:18},if win.title=="SYSTEM SETTINGS"{0xff8ab9a4}else{0xff77a9d8});f.text(r.x+48,r.y+103+row*27,items[row as usize],0xff35465b,1);}}
 if wm.start{let sy=h-350;f.rect(Rect{x:10,y:sy,w:340,h:320},0xf2263449);f.border(Rect{x:10,y:sy,w:340,h:320},1,0xff8294aa);f.text(30,sy+22,"APP LAUNCHER",0xffffffff,2);for (i,s) in ["FILE EXPLORER","WEB BROWSER","SYSTEM SETTINGS","POWER OPTIONS"].iter().enumerate(){f.rect(Rect{x:25,y:sy+65+i as i32*54,w:300,h:42},0xff334a68);f.text(42,sy+81+i as i32*54,s,0xffffffff,1);}}
 f.rect(Rect{x:0,y:h-42,w,h:42},0xf20c1727);f.rect(Rect{x:0,y:h-42,w,h:1},0xff71839b);f.rect(Rect{x:12,y:h-34,w:92,h:27},0xff1768b5);f.text(29,h-26,"START",0xffffffff,1);f.text(125,h-26,"SEARCH   TASK VIEW",0xffdce6f4,1);let secs=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()%86400;let clock=format!("{:02}:{:02}",(secs/3600),(secs/60)%60);f.text(w-72,h-26,&clock,0xffffffff,1);
 let (cx,cy)=wm.cursor;f.rect(Rect{x:cx,y:cy,w:2,h:17},0xffffffff);f.rect(Rect{x:cx,y:cy,w:9,h:2},0xffffffff);f.rect(Rect{x:cx+2,y:cy+3,w:2,h:8},0xffffffff);
}
fn input_thread()->Receiver<String>{let(tx,rx)=mpsc::channel();thread::spawn(move||{for line in io::stdin().lock().lines(){match line{Ok(s)=>if tx.send(s).is_err(){break},Err(_)=>break}}});rx}
fn main()->Result<(),Box<dyn std::error::Error>>{
 let a:Vec<String>=std::env::args().collect();
 if a.iter().any(|s|s=="--help") { println!("ui-compositor [--demo|--interactive] [--backend snapshot|fbdev] [--device /dev/fb0] [--input-evdev] [--out FILE] [--format ppm|bmp|raw] [--width N --height N]\nInteractive commands: move X Y, release, focus N, click X Y, start, minimize, restore, quit. Linux evdev: mouse motion/buttons, arrows, Enter, Esc and Super toggle Start."); return Ok(()); }
 let val=|key:&'static str,default:&'static str|option_value(&a,key,default);
 let backend_kind=val("--backend","snapshot");
 let mut fbdev=if backend_kind=="fbdev" {Some(FbdevBackend::open(val("--device","/dev/fb0"))?)} else {None};
 if backend_kind!="fbdev"&&backend_kind!="snapshot" {return Err(format!("unknown backend: {backend_kind}").into())}
 let width=if let Some(b)=&fbdev{b.width}else{val("--width","1024").parse::<usize>()?};
 let height=if let Some(b)=&fbdev{b.height}else{val("--height","640").parse::<usize>()?};
 let mut fb=Framebuffer::new(width,height);
 let mut wm=WindowManager::new(height as i32);
 let mut snapshot=SnapshotBackend{path:val("--out","desktop.ppm").to_owned(),format:val("--format","ppm").to_owned()};
 let interactive=a.iter().any(|s|s=="--interactive");
 let rx=if interactive{Some(input_thread())}else{None};
 let evrx=if a.iter().any(|s|s=="--input-evdev"){Some(evdev_thread())}else{None};
 let mut running=true;
 while running {
  if let Some(ch)=&rx { while let Ok(line)=ch.try_recv(){running=wm.command(&line);if !running{break}} }
  if let Some(ch)=&evrx { while let Ok(event)=ch.try_recv(){match event{
   PointerEvent::Move(dx,dy)=>wm.pointer_move(dx,dy,fb.w as i32,fb.h as i32),
   PointerEvent::Button(down)=>wm.pointer_button(down),
   PointerEvent::ToggleStart=>wm.start=!wm.start,
   PointerEvent::Escape=>wm.start=false,
   PointerEvent::Enter=>{let (x,y)=wm.cursor;wm.click(x,y);},
  }} }
  draw(&mut fb,&wm);
  if let Some(device)=&mut fbdev {device.present(&fb)?;} else {snapshot.present(&fb)?;}
  fb.damage.clear();
  if !interactive {break}
  thread::sleep(Duration::from_millis(33));
 }
 let label=if let Some(device)=&fbdev{device.label()}else{snapshot.label()};
 println!("ui-compositor: rendered {}x{} framebuffer using {}",fb.w,fb.h,label);
 Ok(())
}
#[cfg(not(target_os="linux"))]
fn _linux_backend_not_available(){let _=c_int::default();}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rectangle_intersection_clips_to_overlap() {
        let a = Rect { x: 2, y: 3, w: 10, h: 8 };
        let b = Rect { x: 8, y: 0, w: 10, h: 7 };
        assert_eq!(a.intersect(b), Some(Rect { x: 8, y: 3, w: 4, h: 4 }));
        assert_eq!(a.intersect(Rect { x: 40, y: 40, w: 1, h: 1 }), None);
    }

    #[test]
    fn alpha_blending_preserves_opaque_alpha() {
        let mut fb = Framebuffer::new(320, 200);
        fb.blend(0, 0, 0x80ff0000);
        assert_eq!(fb.pixels[0], 0xff800000);
    }

    #[test]
    fn window_manager_opens_start_menu_app() {
        let mut wm = WindowManager::new(640);
        wm.start = true;
        wm.click(40, 640 - 350 + 80);
        assert!(!wm.start);
        assert_eq!(wm.windows.last().map(|w|w.title.as_str()), Some("FILE EXPLORER"));
    }
}

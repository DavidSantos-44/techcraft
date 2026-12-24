//! Navegação e desenho QA dos avanços com arte da instalação local.
//! Dimensões do cliente Java 1.21.1 (fon/fol no mapa oficial).
use super::{HudVertex,push_quad,push_inventory_font,inventory_font_width,push_text_fitted};
use crate::{advancement::{Catalog,Progress,Frame},advancement_view::Forest,item::ItemRegistry,
    texpack::{TexturePack,HudSpriteMesh},vanilla_data::VanillaData};

const WIN_W:f32=252.;
const WIN_H:f32=140.;
const IN_X:f32=9.;
const IN_Y:f32=18.;
const IN_W:f32=234.;
const IN_H:f32=113.;
const VIEW:[f32;4]=[IN_X,IN_Y,IN_X+IN_W,IN_Y+IN_H];

#[derive(Clone,Copy)]
struct Layout{w:f32,h:f32,scale:f32,ox:f32,oy:f32}
impl Layout{
    fn new(w:u32,h:u32)->Self{
        let (w,h)=(w.max(1)as f32,h.max(1)as f32);
        let scale=((w/320.).floor().min((h/240.).floor()).max(1.)).min(w/WIN_W).min(h/176.);
        Self{w,h,scale,ox:(w-WIN_W*scale)*0.5,oy:(h-WIN_H*scale)*0.5}
    }
    fn point(self,mouse:(f32,f32))->(f32,f32){
        ((0.5*(mouse.0+1.)*self.w-self.ox)/self.scale,(0.5*(1.-mouse.1)*self.h-self.oy)/self.scale)
    }
    fn rect(self,r:[f32;4])->super::Rect{
        let x=|p|2.*(p*self.scale+self.ox)/self.w-1.;
        let y=|p|1.-2.*(p*self.scale+self.oy)/self.h;
        (x(r[0]),y(r[3]),x(r[2]),y(r[1]))
    }
    fn full(self)->[f32;4]{
        [-self.ox/self.scale,-self.oy/self.scale,(self.w-self.ox)/self.scale,(self.h-self.oy)/self.scale]
    }
}
fn clip(r:[f32;4],limit:[f32;4])->Option<[f32;4]>{
    let x0=r[0].max(limit[0]);let y0=r[1].max(limit[1]);let x1=r[2].min(limit[2]);let y1=r[3].min(limit[3]);
    (x1>x0&&y1>y0).then_some([x0,y0,x1,y1])
}
fn inside(r:[f32;4],p:(f32,f32))->bool{p.0>=r[0]&&p.0<r[2]&&p.1>=r[1]&&p.1<r[3]}
fn solid(v:&mut Vec<HudVertex>,l:Layout,r:[f32;4],area:[f32;4],color:[f32;4]){
    if let Some(r)=clip(r,area){let q=l.rect(r);push_quad(v,q.0,q.1,q.2,q.3,color);}
}
fn sprite(v:&mut Vec<HudVertex>,l:Layout,r:[f32;4],area:[f32;4],image:&HudSpriteMesh){
    if clip(r,area).is_none(){return;}
    let dx=(r[2]-r[0])/image.width.max(1)as f32;let dy=(r[3]-r[1])/image.height.max(1)as f32;
    for run in &image.rects{
        let [a,b,c,d]=run.xyxy;solid(v,l,[r[0]+a as f32*dx,r[1]+b as f32*dy,r[0]+c as f32*dx,r[1]+d as f32*dy],
            area,run.color.map(|x|x as f32/255.));
    }
}
#[derive(Clone)]
struct VisualNode{
    parent:Option<usize>,x:f32,y:f32,root:usize,
    frame:Frame,progress:(usize,usize),title:String,desc:String,
    icon:Option<HudSpriteMesh>,
}
#[derive(Clone)]
struct Tab{root:usize,offset:[f32;2],bounds:[f32;4],title:String,background:Option<String>,icon:Option<HudSpriteMesh>}
impl Tab{
    fn offset_for(bounds:[f32;4],start:[f32;2])->[f32;2]{
        let clamp=|p:f32,lo:f32,hi:f32,width:f32|{
            if hi-lo<=width{(width-lo-hi)*0.5}else{p.clamp(width-hi,-lo)}
        };
        [clamp(start[0],bounds[0],bounds[2],IN_W),clamp(start[1],bounds[1],bounds[3],IN_H)]
    }
}
pub(crate) struct Screen{
    nodes:Vec<Option<VisualNode>>,tabs:Vec<Tab>,selected:usize,drag:Option<(f32,f32)>,
    title:String,empty:String,
}
impl Screen{
    pub(crate) fn new(catalog:&Catalog,progress:&Progress,data:Option<&VanillaData>,pack:Option<&TexturePack>,items:&ItemRegistry)->Self{
        let forest=Forest::new(catalog);let visible=forest.visibility(catalog,progress);
        let local=|key:Option<&str>|key.and_then(|key|data.and_then(|d|d.display_name(key))).unwrap_or("").to_string();
        let icon=|a:&crate::advancement::Advancement|a.icon.and_then(|id|items.get(id)).and_then(|d|pack.and_then(|p|{
            p.inventory_model_sprite(d.name).cloned()
                .or_else(||p.item_icon(d.name).map(|img|HudSpriteMesh::bake(&img.scaled_nearest(16,16))))
        })).or_else(||a.icon_key.as_deref().and_then(|key|data.and_then(|d|d.advancement_visual(key))).cloned());
        let mut nodes=vec![None;catalog.entries.len()];
        for n in &forest.positions{
            if !visible[n.advancement]{continue;}
            let a=&catalog.entries[n.advancement];
            nodes[n.advancement]=Some(VisualNode{parent:n.parent,root:n.root,
                x:(f32::from(n.column)*28.).floor(),y:(n.row*27.).floor(),frame:a.frame,
                progress:progress.requirement_progress(a),title:local(a.title_key.as_deref()),desc:local(a.description_key.as_deref()),
                icon:icon(a)});
        }
        let mut tabs=Vec::new();
        // Java original tem cinco abas vanilla, na barra superior. Esta
        // tela QA limita catálogo local a oito tabs superiores; a ordem
        // por chave é explícita, não tenta imitar ordem de hash Java.
        for root in forest.visible_tabs(&visible).into_iter().take(8){
            let a=&catalog.entries[root];
            let mut bounds=[f32::INFINITY,f32::INFINITY,f32::NEG_INFINITY,f32::NEG_INFINITY];
            for n in nodes.iter().flatten().filter(|n|n.root==root){
                bounds[0]=bounds[0].min(n.x);bounds[1]=bounds[1].min(n.y);
                bounds[2]=bounds[2].max(n.x+26.);bounds[3]=bounds[3].max(n.y+26.);
            }
            if !bounds[0].is_finite(){continue;}
            let center=[(IN_W-bounds[0]-bounds[2])*0.5,(IN_H-bounds[1]-bounds[3])*0.5];
            tabs.push(Tab{root,offset:Tab::offset_for(bounds,center),bounds,title:local(a.title_key.as_deref()),
                background:a.background.clone(),icon:icon(a)});
        }
        Self{nodes,tabs,selected:0,drag:None,title:local(Some("gui.advancements")),empty:local(Some("advancements.empty"))}
    }
    #[cfg(test)]
    pub(crate) fn tab_count(&self)->usize{self.tabs.len()}
    fn tab_rect(i:usize)->[f32;4]{let x=i as f32*32.;[x,-28.,x+28.,4.]}
    pub(crate) fn press(&mut self,w:u32,h:u32,mouse:(f32,f32)){
        let p=Layout::new(w,h).point(mouse);self.drag=None;
        if let Some(i)=(0..self.tabs.len()).find(|&i|inside(Self::tab_rect(i),p)){self.selected=i;return;}
        if inside(VIEW,p){self.drag=Some(p);}
    }
    pub(crate) fn release(&mut self){self.drag=None;}
    pub(crate) fn move_mouse(&mut self,w:u32,h:u32,mouse:(f32,f32)){
        let Some(before)=self.drag else{return;};let p=Layout::new(w,h).point(mouse);
        self.drag=Some(p);
        if let Some(tab)=self.tabs.get_mut(self.selected){
            tab.offset=Tab::offset_for(tab.bounds,[tab.offset[0]+p.0-before.0,tab.offset[1]+p.1-before.1]);
        }
    }
    fn node_rect(tab:&Tab,n:&VisualNode)->[f32;4]{
        let x=IN_X+tab.offset[0].floor()+n.x;let y=IN_Y+tab.offset[1].floor()+n.y;
        [x,y,x+26.,y+26.]
    }
    pub(crate) fn draw(&self,w:u32,h:u32,mouse:(f32,f32),pack:Option<&TexturePack>)->Vec<HudVertex>{
        let l=Layout::new(w,h);let full=l.full();let mut v=Vec::new();
        solid(&mut v,l,full,full,[0.,0.,0.,0.58]);
        let art=pack.map(|p|&p.hud().advancement_screen);
        if let Some(tab)=self.tabs.get(self.selected){
            if let Some(background)=tab.background.as_deref().and_then(|key|art.and_then(|a|a.background(key))){
                let start_x=IN_X+tab.offset[0].floor().rem_euclid(16.)-16.;
                let start_y=IN_Y+tab.offset[1].floor().rem_euclid(16.)-16.;
                for y in 0..9{for x in 0..16{
                    let a=start_x+x as f32*16.;let b=start_y+y as f32*16.;
                    sprite(&mut v,l,[a,b,a+16.,b+16.],VIEW,background);
                }}
            }else{solid(&mut v,l,VIEW,VIEW,[0.18,0.18,0.18,1.]);}
            for n in self.nodes.iter().flatten().filter(|n|n.root==tab.root){
                let Some(parent)=n.parent.and_then(|i|self.nodes.get(i)).and_then(Option::as_ref) else{continue;};
                let a=Self::node_rect(tab,parent);let b=Self::node_rect(tab,n);
                let (x0,y0,x1,y1)=(a[0]+13.,a[1]+13.,b[0]+13.,b[1]+13.);let middle=(x0+x1)*0.5;
                for (grow,color) in [(1.5,[0.,0.,0.,1.]),(0.5,[1.,1.,1.,1.]) ]{
                    solid(&mut v,l,[x0.min(middle)-grow,y0-grow,x0.max(middle)+grow,y0+grow],VIEW,color);
                    solid(&mut v,l,[middle-grow,y0.min(y1)-grow,middle+grow,y0.max(y1)+grow],VIEW,color);
                    solid(&mut v,l,[middle.min(x1)-grow,y1-grow,middle.max(x1)+grow,y1+grow],VIEW,color);
                }
            }
            for n in self.nodes.iter().flatten().filter(|n|n.root==tab.root){
                let r=Self::node_rect(tab,n);if clip(r,VIEW).is_none(){continue;}
                let frame=match n.frame{Frame::Task=>0,Frame::Goal=>1,Frame::Challenge=>2};
                if let Some(mesh)=art.and_then(|a|a.frames[frame][usize::from(n.progress.0==n.progress.1)].as_ref()){
                    sprite(&mut v,l,r,VIEW,mesh);
                }
                if let Some(icon)=&n.icon{sprite(&mut v,l,[r[0]+5.,r[1]+5.,r[0]+21.,r[1]+21.],VIEW,icon);}
            }
        }else{
            solid(&mut v,l,VIEW,VIEW,[0.18,0.18,0.18,1.]);
            text(&mut v,l,pack,&self.empty,IN_X+12.,IN_Y+50.,IN_W-24.,[1.;4]);
        }
        if let Some(window)=art.and_then(|a|a.window.as_ref()){
            sprite(&mut v,l,[0.,0.,WIN_W,WIN_H],full,window);
        }
        text(&mut v,l,pack,&self.title,8.,6.,230.,[0.25,0.25,0.25,1.]);
        for (i,tab) in self.tabs.iter().enumerate(){
            let r=Self::tab_rect(i);let side=if i==0{0}else if i+1==self.tabs.len(){2}else{1};
            if let Some(mesh)=art.and_then(|a|a.tabs[side][usize::from(i==self.selected)].as_ref()){sprite(&mut v,l,r,full,mesh);}
            if let Some(icon)=&tab.icon{sprite(&mut v,l,[r[0]+6.,r[1]+8.,r[0]+22.,r[1]+24.],full,icon);}
        }
        let mouse=l.point(mouse);
        if let Some(tab)=self.tabs.get(self.selected){
            if inside(VIEW,mouse){
                if let Some(n)=self.nodes.iter().flatten().find(|n|n.root==tab.root&&inside(Self::node_rect(tab,n),mouse)){
                    let r=Self::node_rect(tab,n);
                    let width=200.;let x=(r[0]+26.).clamp(full[0],(full[2]-width).max(full[0]));
                    let y=r[1].clamp(full[1],(full[3]-75.).max(full[1]));
                    let title=[x,y,x+width,y+26.];
                    if let Some(mesh)=art.and_then(|a|a.title_box.as_ref()){sprite(&mut v,l,title,full,mesh);}
                    else{solid(&mut v,l,title,full,[0.1,0.1,0.1,0.95]);}
                    if let Some(mesh)=art.and_then(|a|a.progress_box[0].as_ref()){
                        sprite(&mut v,l,title,full,mesh);
                        if let Some(done)=art.and_then(|a|a.progress_box[1].as_ref()){
                            let fraction=n.progress.0 as f32/n.progress.1.max(1)as f32;
                            let filled=[x,y,x+width*fraction,y+26.];sprite(&mut v,l,title,filled,done);
                        }
                    }
                    if let Some(icon)=&n.icon{sprite(&mut v,l,[x+8.,y+5.,x+24.,y+21.],full,icon);}
                    let count=if n.progress.1>1{format!("{}/{}",n.progress.0,n.progress.1)}else{String::new()};
                    text(&mut v,l,pack,&n.title,x+32.,y+9.,if count.is_empty(){163.}else{124.},[1.;4]);
                    text(&mut v,l,pack,&count,x+157.,y+9.,40.,[1.;4]);
                    let rows=wrap(pack,&n.desc,184.);
                    let h=(rows.len()as f32*10.+8.).min(120.);
                    solid(&mut v,l,[x,y+26.,x+width,y+26.+h],full,[0.1,0.1,0.1,0.96]);
                    for(i,line)in rows.iter().take(11).enumerate(){text(&mut v,l,pack,line,x+8.,y+30.+10.*i as f32,184.,[0.92,0.92,0.92,1.]);}
                }
            }
        }
        if let Some(i)=(0..self.tabs.len()).find(|&i|inside(Self::tab_rect(i),mouse)){
            let r=Self::tab_rect(i);let label=&self.tabs[i].title;
            let width=text_width(pack,label).min(180.)+8.;
            let x=(r[0]+4.).clamp(full[0],(full[2]-width).max(full[0]));let y=r[1]-15.;
            solid(&mut v,l,[x,y,x+width,y+12.],full,[0.08,0.03,0.12,0.95]);
            text(&mut v,l,pack,label,x+4.,y+2.,width-8.,[1.;4]);
        }
        v
    }
}
fn text_width(pack:Option<&TexturePack>,text:&str)->f32{
    pack.and_then(|p|inventory_font_width(text,&p.hud().inventory_font)).unwrap_or(text.chars().count()as f32*6.)
}
fn text(v:&mut Vec<HudVertex>,l:Layout,pack:Option<&TexturePack>,value:&str,x:f32,y:f32,max:f32,color:[f32;4]){
    if value.is_empty(){return;}
    let r=l.rect([x,y,x+max,y+8.]);let dx=2.*l.scale/l.w;let dy=2.*l.scale/l.h;
    if let Some(font)=pack.map(|p|&p.hud().inventory_font){
        if let Some(width)=inventory_font_width(value,font){
            push_inventory_font(v,value,(r.0,r.3),(dx*(max/width.max(1.)).min(1.),dy),color,font);return;
        }
    }
    push_text_fitted(v,value,r.0,r.3,1.4*dy,max*dx,l.w/l.h,color);
}
fn wrap(pack:Option<&TexturePack>,desc:&str,max:f32)->Vec<String>{
    let mut rows=Vec::new();let mut line=String::new();
    for word in desc.split_whitespace(){
        if !line.is_empty()&&text_width(pack,&format!("{line} {word}"))>max{rows.push(std::mem::take(&mut line));}
        if !line.is_empty(){line.push(' ');}
        line.push_str(word);
    }
    if !line.is_empty(){rows.push(line);}rows
}

#[cfg(test)]
mod tests{
    use super::*;
    use crate::{advancement::Advancement,vanilla_data::TagBake};
    #[test]
    fn advancement_screen_tabs_drag_clamps_and_releases(){
        let mut list=Vec::new();
        for i in 0..14{
            let parent=if i==0{String::new()}else{format!(r#""parent":"minecraft:story/n{:02}","#,i-1)};
            let json=format!(r#"{{{parent}"display":{{"title":{{"translate":"advancements.qa.title"}}}},"criteria":{{"done":{{"trigger":"minecraft:tick"}}}}}}"#);
            list.push(Advancement::from_local(&format!("story/n{i:02}"),json.as_bytes(),&TagBake::default(),|_|None).unwrap());
        }
        list.push(Advancement::from_local("nether/root",br#"{"display":{"title":{"translate":"advancements.qa.title"}},"criteria":{"done":{"trigger":"minecraft:tick"}}}"#,&TagBake::default(),|_|None).unwrap());
        let c=Catalog::new(list).unwrap();let mut p=Progress::default();
        for id in ["minecraft:story/n13","minecraft:nether/root"]{p.obtained.entry(id.into()).or_default().insert("done".into());}
        let mut s=Screen::new(&c,&p,None,None,&ItemRegistry::new());
        assert_eq!(s.tabs.len(),2);
        let l=Layout::new(1280,720);
        let ndc=|x,y|{let r=l.rect([x,y,x,y]);(r.0,r.1)};
        // Segunda aba contém o corredor longo, primeira fica parada.
        let t=s.tabs[0].offset;s.press(1280,720,ndc(44.,-16.));assert_eq!(s.selected,1);
        let before=s.tabs[1].offset;
        s.press(1280,720,ndc(150.,80.));
        s.move_mouse(1280,720,ndc(100.,80.));
        assert_ne!(s.tabs[1].offset,before);assert_eq!(s.tabs[0].offset,t);
        s.move_mouse(1280,720,ndc(-10000.,80.));
        assert_eq!(s.tabs[1].offset[0],IN_W-s.tabs[1].bounds[2]);
        s.release();let saved=s.tabs[1].offset;
        s.move_mouse(1280,720,ndc(10000.,80.));assert_eq!(s.tabs[1].offset,saved);
        assert!(s.draw(1280,720,ndc(10.,20.),None).iter().all(|v|v.position.iter().all(|x|x.is_finite())));
        println!("ADVANCEMENT_SCREEN_INPUT_OK tabs=2 drag=1 clamp=1 release=1 separate_offsets=1");
    }
}

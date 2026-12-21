//! Native Wave blocks. No HTML or desktop background.
use eframe::egui::{self, Color32, Painter, Pos2, Rect, Stroke, pos2};

#[cfg(test)]
pub const COMPACT_HEIGHT:f32=60.;
#[cfg(test)]
pub const MINI_EXTRA:f32=40.;
pub const MINI_TILE_H:f32=64.;
pub const MINI_GAP:f32=8.;
pub const MINI_BLOCK_H:f32=2.*MINI_TILE_H+MINI_GAP;
#[cfg(test)]
pub fn shelf_home(above:bool)->f32{if above{20.}else{115.}}
#[cfg(test)]
pub fn shelf_prefers_above(y:f32)->bool{y<(shelf_home(true)+shelf_home(false))*0.5}
#[cfg(test)]
pub fn shelf_snap_y(from:f32,target:f32,phase:f32)->f32{egui::lerp(from..=target,phase.clamp(0.,1.))}
pub const QUICK_W:f32=320.;
pub fn fmt_wave_time(secs:u64)->String{
    if secs>=3600{format!("{:02}:{:02}:{:02}",secs/3600,secs/60%60,secs%60)}
    else{format!("{:02}:{:02}",secs/60,secs%60)}
}

pub fn wave_panel(p:&Painter,r:Rect,radius:u8,wave:bool,phase:f32,accent:Color32,dark:bool){
    wave_panel_energy(p,r,radius,wave,phase,accent,dark,0.,false,1.);
}
pub fn wave_panel_energy(p:&Painter,r:Rect,radius:u8,wave:bool,phase:f32,accent:Color32,dark:bool,energy:f32,above:bool,openness:f32){
    if r.width()<20.||r.height()<10.{return;}
    let rad=(radius as f32).min(r.height()/2.).min(r.width()/2.);
    let top_rad=if radius==14{7.}else{rad};
    let wave_weight=openness.clamp(0.,1.);
    // The full media tile insets its moving edge instead of growing the HWND.
    let silhouette=wave;
    let small=r.width()<=365.;
    let (a,b)=if dark {
        (Color32::from_rgb(34,33,51),Color32::from_rgb(25,25,40))
    }else{
        (Color32::from_rgb(255,244,234),Color32::from_rgb(254,250,247))
    };
    let mut mesh=egui::Mesh::default();
    let mut edge=Vec::new();
    let (mut top_edge,mut bottom_edge)=(Vec::new(),Vec::new());
    const STEPS:usize=256;
    for i in 0..=STEPS {
        let u=i as f32/STEPS as f32;
        let x=r.left()+u*r.width();
        let dx=(u.min(1.-u)*r.width()).max(0.);
        let corner=|radius:f32| {let d=(radius-dx).max(0.);radius-(radius*radius-d*d).max(0.).sqrt()};
        let crest=(u*std::f32::consts::TAU*1.65+phase*1.9).sin()
                    *(u*std::f32::consts::PI).sin().powi(3)*(4.4+4.0*energy.clamp(0.,1.));
        let band=if silhouette {wave_weight*(if small{4.2-crest.clamp(-4.,4.)*0.78}else{5.2-crest.clamp(-4.3,4.3)})}else{0.};
        let y=r.bottom()-corner(rad)-if above{0.}else{band};
        let top=r.top()+corner(top_rad)+if above{band}else{0.};
        let middle=top+(y-top)*0.45;
        // Use the classic beat envelope but tint the new shape instead of replacing its skin.
        let pulse=energy.clamp(0.,1.)*wave_weight;
        let travel=if above{0.34}else{0.64};
        let halo=(-((u-travel-((phase*1.1).sin()*0.10))*2.45).powi(2)).exp();
        let glint=if wave{wave_weight*0.045*halo+pulse*halo*if dark{0.27}else{0.19}}else{0.};
        let blend=|from:Color32,k:f32|->Color32{egui::lerp(egui::Rgba::from(from)..=egui::Rgba::from(accent),k).into()};
        let top_fill=blend(a,glint*if above{1.}else{0.32});
        let bottom_fill=blend(b,glint*if above{0.32}else{1.});
        top_edge.push((pos2(x,top),top_fill));bottom_edge.push((pos2(x,y),bottom_fill));
        mesh.colored_vertex(pos2(x,top),top_fill);
        let center=egui::lerp(egui::Rgba::from(top_fill)..=egui::Rgba::from(bottom_fill),0.64).into();
        mesh.colored_vertex(pos2(x,middle),center);
        mesh.colored_vertex(pos2(x,y),bottom_fill);
        if wave && (STEPS/7..=STEPS-STEPS/7).contains(&i) {
            let compact=r.width()<=365.;
            let tuck=if compact{5.7}else{8.5};
            let crest=if compact{crest.clamp(-6.,6.)*0.35}else{crest.clamp(-6.,6.)};
            edge.push(pos2(x,if silhouette{if above{top+0.9}else{y-0.9}}else if above{top+tuck-crest}else{y-tuck+crest}));
        }
        if i>0{
            let k=(i*3) as u32;
            mesh.add_triangle(k-3,k-2,k);
            mesh.add_triangle(k-2,k+1,k);
            mesh.add_triangle(k-2,k-1,k+1);
            mesh.add_triangle(k-1,k+2,k+1);
        }
    }
    // The mesh renderer does not feather outlines automatically. Add a one-device-pixel alpha fringe.
    top_edge.extend(bottom_edge.into_iter().rev());
    let start=mesh.vertices.len() as u32;
    let n=top_edge.len();
    let pixel=1.0/p.pixels_per_point().max(0.5);
    for (i,&(point,color)) in top_edge.iter().enumerate(){
        let a=(point-top_edge[(i+n-1)%n].0).normalized();
        let b=(top_edge[(i+1)%n].0-point).normalized();
        let na=egui::vec2(a.y,-a.x);let nb=egui::vec2(b.y,-b.x);
        let outward=(na+nb).normalized();
        let width=pixel/(outward.dot(nb).max(0.62));
        mesh.colored_vertex(point,color);
        mesh.colored_vertex(point+outward*width,Color32::TRANSPARENT);
        let k=start+2*i as u32;let j=start+2*((i+1)%n) as u32;
        mesh.add_triangle(k,j,k+1);mesh.add_triangle(j,j+1,k+1);
    }
    p.add(egui::Shape::mesh(mesh));
    if wave && openness>0.01 {p.add(egui::Shape::line(edge,Stroke::new(1.2,crate::theme::tint(accent,(157.*openness) as u8))));}
}

#[cfg(windows)]
pub fn wave_work_area(p:Pos2)->Option<Rect>{
    use windows::Win32::Foundation::POINT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW,MonitorFromPoint,MONITORINFO,MONITOR_DEFAULTTONEAREST};
    let handle=unsafe{MonitorFromPoint(POINT{x:p.x.round() as i32,y:p.y.round() as i32},MONITOR_DEFAULTTONEAREST)};
    if handle.is_invalid(){return None;}
    let mut info=MONITORINFO{cbSize:std::mem::size_of::<MONITORINFO>() as u32,..Default::default()};
    if !unsafe{GetMonitorInfoW(handle,&mut info)}.as_bool(){return None;}
    let r=info.rcWork;
    Some(Rect::from_min_max(pos2(r.left as f32,r.top as f32),pos2(r.right as f32,r.bottom as f32)))
}
#[cfg(not(windows))]
pub fn wave_work_area(_:Pos2)->Option<Rect>{None}
/// Align the flyout with the source capsule, preferring right, then left.
pub fn quick_bounds(work:Rect, widget_w:f32, widget_h:f32, h:f32, gap:f32, below:f32, above:f32)->Rect{
    let h=h.min((work.height()-2.*gap).max(120.));
    let right=widget_w+gap;
    let left=-QUICK_W-gap;
    let y=0.0f32.clamp(work.top()+gap,(work.bottom()-gap-h).max(work.top()+gap));
    let (x,y)=if right+QUICK_W<=work.right()-gap{(right,y)}
       else if left>=work.left()+gap{(left,y)}
       else if below+gap+h<=work.bottom()-gap{((widget_w-QUICK_W)/2.,below+gap)}
       else if above-gap-h>=work.top()+gap{((widget_w-QUICK_W)/2.,above-gap-h)}
       else{((widget_w-QUICK_W)/2.,widget_h.min(y))};
    Rect::from_min_size(pos2(x,y),egui::vec2(QUICK_W,h))
}
#[cfg(windows)]
pub mod quick_input{
    use eframe::egui::{Context,Rect,pos2};
    use std::sync::{Mutex,atomic::{AtomicBool,Ordering}};
    static ARMED:Mutex<Option<(Rect,Context)>>=Mutex::new(None);
    static CLOSE:AtomicBool=AtomicBool::new(false);
    pub fn arm(rect:Option<Rect>,ctx:&Context){
        let pp=ctx.pixels_per_point();
        if let Ok(mut active)=ARMED.lock(){
            *active=rect.map(|r|(Rect::from_min_max(pos2(r.min.x*pp,r.min.y*pp),pos2(r.max.x*pp,r.max.y*pp)),ctx.clone()));
        }
    }
    pub fn hit(x:i16,y:i16)->bool{
        let ctx=ARMED.lock().ok().and_then(|mut slot|{
            if slot.as_ref().is_some_and(|(r,_)|r.contains(pos2(x as f32,y as f32))){
                slot.take().map(|(_,ctx)|ctx)
            }else{None}
        });
        if let Some(ctx)=ctx{CLOSE.store(true,Ordering::Release);ctx.request_repaint();true}else{false}
    }
    pub fn take()->bool{CLOSE.swap(false,Ordering::AcqRel)}
}
#[cfg(test)]
pub fn media_limits(work:Option<Rect>,anchor:Option<Pos2>,ppp:f32,docked:bool,stack:f32,media:f32,gap:f32)->(bool,bool){
    if docked{return (false,true);}
    if let Some((w,a))=work.zip(anchor){
        (a.y-(media+gap)*ppp>=w.top()-1.,a.y+(stack+media+gap)*ppp<=w.bottom()+1.)
    }else{(true,true)}
}
pub fn dock_anchor(work:Rect,ppp:f32,width:f32)->Pos2{
    pos2((work.center().x-width*ppp/2.).max(work.left()).round(),work.top())
}
pub fn wave_settings(uri:&str){
    #[cfg(windows)] {
        if !matches!(uri,"ms-settings:network-wifi"|"ms-settings:bluetooth"){return;}
        #[link(name="shell32")] extern "system" {
            fn ShellExecuteW(hwnd:isize, verb:*const u16,file:*const u16,
              parameters:*const u16,directory:*const u16,show:i32)->isize;
        }
        let file:Vec<u16>=uri.encode_utf16().chain([0]).collect();
        unsafe{ShellExecuteW(0,std::ptr::null(),file.as_ptr(),std::ptr::null(),std::ptr::null(),1);}
    }
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn dock_respects_negative_coordinates_and_taskbar(){
        let working=Rect::from_min_max(pos2(-1920.,42.),pos2(0.,1080.));
        assert_eq!(dock_anchor(working,1.25,424.),pos2(-1225.,42.));
    }
    #[test] fn geometry_finite_for_mini_and_music(){
        let ctx=egui::Context::default();
        let out=ctx.run_ui(egui::RawInput::default(),|ui|{
            for (w,h) in [(364.,55.),(424.,162.),(398.,102.)]{
                wave_panel(ui.painter(),Rect::from_min_size(Pos2::ZERO,egui::vec2(w,h)),31,true,1.8,Color32::LIGHT_RED,true);
            }
        });
        assert!(!out.shapes.is_empty());
        for primitive in ctx.tessellate(out.shapes,out.pixels_per_point){
            if let egui::epaint::Primitive::Mesh(m)=primitive.primitive {
                assert!(m.is_valid() && m.vertices.iter().all(|v|v.pos.is_finite()));
            }
        }
    }
}

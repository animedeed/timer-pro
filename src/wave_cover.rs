// Рисуем силуэт и обложку в одной геометрии. У дорожки и кнопок своя неподвижная область.
// Считаем один раз при смене обложки. Одиночный яркий пиксель не меняет цвет всего острова.
pub(super) fn album_tint(rgba:&[u8])->Option<Color32>{
    let mut total=0f64;
    let mut rgb=[0f64;3];
    let step=(rgba.len()/4/5000).max(1);
    for p in rgba.chunks_exact(4).step_by(step){
        let hi=p[0].max(p[1]).max(p[2]);
        let chroma=hi-p[0].min(p[1]).min(p[2]);
        if p[3]<160||chroma<35{continue;}
        let weight=(chroma as f64).powi(2)*hi as f64;
        for i in 0..3{rgb[i]+=p[i] as f64*weight;}
        total+=weight;
    }
    if total==0.{return None;}
    let peak=rgb[0].max(rgb[1]).max(rgb[2])/total;
    let gain=(220./peak).clamp(0.9,1.35);
    let [r,g,b]=rgb.map(|c|(gain*c/total).round() as u8);
    Some(Color32::from_rgb(r,g,b))
}
fn island_face(light:bool)->Color32 {
    if light {Color32::from_rgb(248,249,245)} else {Color32::from_rgb(28,28,44)}
}
fn island_corner(dock:f32)->u8 {(22.-21.*dock).round() as u8}
fn island_body(p:&egui::Painter,r:Rect,dock:f32,light:bool) {
    let top=island_corner(dock);
    let radius=egui::CornerRadius{nw:top,ne:top,sw:22,se:22};
    p.rect_filled(r,radius,island_face(light));
}

// Все поверхности получают один снимок сигнала за кадр. Геометрия надписей и кнопок постоянна.
#[derive(Clone,Copy)]
struct CoverLight {
    phase:f32,
    level:f32,
    beat:f32,
    sway:f32,
    tint:Color32,
    color_on:bool,
    light:bool,
}

impl CoverLight{
    fn lateral(self)->f32{
        (0.25*(self.phase*1.9).sin()*self.level+0.75*self.sway).clamp(-1.,1.)
    }
    fn wash(self,x:f32,y:f32)->f32{
        if !self.color_on{return 0.;}
        let center=0.28+0.13*(self.phase*0.9).sin()+0.12*self.sway;
        let main=(-(x-center).powi(2)/0.065).exp();
        let other=(-(x-0.83).powi(2)/0.045).exp();
        let strength=if self.light{0.16}else{0.34};
        let power=0.38*self.level+0.62*self.beat;
        let glow=(main+0.45*other)*strength*(0.68+0.32*power+0.64*self.beat);
        ((glow*(1.-0.68*y)+0.047)*self.level).min(if self.light{0.25}else{0.46})
    }
    fn paint(self,p:&egui::Painter,r:Rect,dock:f32){
        island_body(p,r,dock,self.light);
        if self.level<0.005||!self.color_on{return;}
        // Внутренний градиент повторяет профиль скруглений и никогда не обводит силуэт.
        let pad=0.65/p.pixels_per_point();
        let r=r.shrink(pad);
        let mut mesh=egui::Mesh::default();
        for i in 0..=32{
            let u=(1.-(std::f32::consts::PI*i as f32/32.).cos())*0.5;
            let x=r.left()+r.width()*u;
            let d=u.min(1.-u)*r.width();
            let corner=|radius:f32|{
                let rad=(radius-pad).max(0.).min(r.height()*0.5);
                rad-(rad*rad-(rad-d).max(0.).powi(2)).max(0.).sqrt()
            };
            let top=r.top()+corner(island_corner(dock) as f32);
            let bottom=r.bottom()-corner(22.);
            for j in 0..=3{
                let y=egui::lerp(top..=bottom,j as f32/3.);
                let alpha=self.wash(u,(y-r.top())/r.height());
                mesh.colored_vertex(pos2(x,y),t::tint(self.tint,(255.*alpha) as u8));
            }
            if i>0{
                for j in 0..3{
                    let v=(i-1)*4+j;
                    mesh.add_triangle(v,v+1,v+4);
                    mesh.add_triangle(v+1,v+5,v+4);
                }
            }
        }
        p.add(egui::Shape::mesh(mesh));
    }
}

impl TimerApp{
    fn cover_tone(&self,accent:Color32)->Color32{
        self.cover_color.map(|c|kit::lerp(accent,c,0.70)).unwrap_or(accent)
    }
    fn cover_light(&mut self,ctx:&egui::Context,accent:Color32,visible:bool)->CoverLight{
        let playing=visible&&self.music_last.as_ref().is_some_and(|s|s.playing);
        let moving=self.config.wave_layout.animate&&self.config.music_motion;
        let phase=self.wave.phase.advance(ctx.input(|i|i.time),playing&&moving,self.config.wave_layout.wave_speed);
        let level=if visible{self.wave_line_opacity(ctx,playing)}else{0.};
        let preview=self.wave_preview.and(self.wave.test_pulse).or_else(||self.glow_preview.map(|at|at.elapsed()));
        let target=if moving&&playing&&self.config.music_glow{self.music_glow.wave_energy(preview)}else{0.};
        let dir=self.music_glow.wave_direction(preview);
        let dt=ctx.input(|i|i.stable_dt).clamp(0.001,0.06);
        let k=if moving&&level>0.{1.-(-dt/0.055).exp()}else{1.};
        let state=&mut self.wave.cover;
        state.beat+=(target-state.beat)*k;
        state.sway+=(target*dir-state.sway)*k;
        let beat=state.beat*level;
        let sway=state.sway*level;
        let color_on=!self.config.wave_layout.neutral_tiles;
        CoverLight{phase,level,beat,sway,tint:if color_on{self.cover_tone(accent)}else{accent},color_on,light:t::is_light()}
    }
    pub(super) fn cover_palette_sample(&self,ui:&Ui,r:Rect,accent:Color32){
        let enabled=!self.config.wave_layout.neutral_tiles;
        let light=CoverLight{phase:0.6,level:1.,beat:0.28,sway:0.,tint:self.cover_tone(accent),color_on:enabled,light:t::is_light()};
        let sample=r.shrink2(vec2(0.,6.));
        let base=Rect::from_min_size(sample.min,vec2(57.,57.));
        let body=Rect::from_min_max(base.right_top()+vec2(7.,0.),sample.max);
        for b in [base,body]{
            light.paint(ui.painter(),b,0.);
            ui.painter().rect_stroke(b,21,Stroke::new(1.,t::tint(t::TEXT_SECONDARY(),35)),StrokeKind::Inside);
        }
        static_icon(ui,base,ph::MUSIC_NOTES_SIMPLE,23.,false,accent);
        let label=if enabled&&self.cover_color.is_some(){"Цвет текущей обложки"}else if enabled{"Пример с цветом темы"}else{"Фон без окрашивания"};
        kit::text(ui,body.center(),Align2::CENTER_CENTER,label,t::medium(13.),t::TEXT_PRIMARY());
    }
}

// Геометрия грани в локальных координатах стыка. По оси — положение
// самой грани, поперёк — прямой участок и радиусы на обоих его концах.
#[derive(Clone,Copy)]
struct LinkEdge {
    plane:f32,
    start:f32,
    end:f32,
    first:f32,
    last:f32,
}
impl LinkEdge{
    fn new(plane:f32,lo:f32,hi:f32,first:f32,last:f32)->Self{
        Self{plane,start:lo+first,end:hi-last,first,last}
    }
    fn side(r:Rect,right:bool,dock:f32)->Self{
        Self::new(if right{r.right()}else{r.left()},r.top(),r.bottom(),island_corner(dock) as f32,22.)
    }
    fn row(r:Rect,bottom:bool)->Self{
        Self::new(if bottom{r.bottom()}else{r.top()},r.left(),r.right(),22.,22.)
    }
    fn inset(self,at:f32)->f32{
        let (r,d)=if at<self.start{(self.first,self.start-at)}
            else if at>self.end{(self.last,at-self.end)}else{return 0.};
        r-(r*r-d*d).max(0.).sqrt()
    }
    // Угол остаётся закруглённым. Не тянем шейку в обход угла к нижней волне.
    fn room(self,center:f32,sign:f32)->f32{
        if sign>0.{self.end+self.last*0.52-center}else{center-self.start+self.first*0.52}
    }
}

// Обычно у каждого конца своя ширина. У нижнего края обложки держим
// обе стороны и рассеянный свет в одной полосе между двумя дугами.
#[derive(Clone, Copy)]
struct LinkSpan {
    center: f32,
    width: f32,
    low: f32,
    high: f32,
}
impl LinkSpan {
    fn new(center:f32,width:f32)->Self {
        Self { center, width, low:f32::NEG_INFINITY, high:f32::INFINITY }
    }

    fn lower(a:LinkEdge,b:LinkEdge,pixel:f32,light:CoverLight)->Self {
        // По окружности радиуса r можно отойти от касательной на d, пока
        // смещение внутрь дуги меньше половины физического пикселя.
        let inset = 0.4 * pixel;
        let tangent = |r:f32| ((2.*r-inset)*inset).max(0.).sqrt().min(4.5);
        let low = (a.start-tangent(a.first)).max(b.start-tangent(b.first));
        let high = (a.end+tangent(a.last)).min(b.end+tangent(b.last));
        let room = (high-low)*0.5 - 0.9*pixel;
        // Амплитуду определяет свободное место заранее. На ударе
        // перемычка не упирается в ограничитель и не замирает у угла.
        let travel = (room - 5.2).clamp(0.,4.5);
        let center = (low+high)*0.5 - light.lateral()*travel;
        let width = (11.4+light.beat).min(room*1.35);
        Self { center, width, low, high }
    }
}

// На каждой поперечной координате берём реальную границу, включая скругление.
// Корни заходят за неё на один физический пиксель. Свечение затухает к корням.
fn liquid_link(p:&egui::Painter,a:LinkEdge,b:LinkEdge,along_x:bool,span:LinkSpan,k:f32,light:CoverLight){
    let LinkSpan{center,width,low,high}=span;
    if k<=0.005||b.plane-a.plane<0.1||width<=0.{return;}
    let mut mesh=egui::Mesh::default();
    let pixel=1./p.pixels_per_point();
    let base=island_face(light.light);
    let pulse=(0.10*light.level+0.58*light.beat)*if light.light{0.68}else{1.};
    let glow=kit::lerp(light.tint,Color32::WHITE,0.28*light.beat);
    for i in 0..=24 {
        let v=i as f32/24.;
        let u=(1.-(std::f32::consts::PI*v).cos())*0.5;
        let middle=(std::f32::consts::PI*v).sin().max(0.);
        let color=kit::lerp(base,glow,pulse*(0.30+0.70*middle));
        let halo=(2.2+light.beat*4.4)*middle*middle;
        let edge=t::tint(kit::lerp(base,glow,0.65),(light.beat*78.*middle*k) as u8);
        let fringe=0.9*pixel;
        let half=|sign:f32,limit:f32|{
            let cap=(limit-fringe).clamp(0.,width);
            let wa=a.room(center,sign).clamp(0.,cap);
            let wb=b.room(center,sign).clamp(0.,cap);
            let shoulder=egui::lerp(wa..=wb,u);
            let neck=(width*0.40).min(cap*0.76);
            egui::lerp(shoulder..=neck,middle)*k
        };
        let lo=center-half(-1.,center-low);
        let hi=center+half(1.,high-center);
        for (at,c) in [((lo-fringe-halo).max(low),Color32::TRANSPARENT),(lo-fringe,edge),(lo,color),
                      (hi,color),(hi+fringe,edge),((hi+fringe+halo).min(high),Color32::TRANSPARENT)]{
            let along=egui::lerp(a.plane-a.inset(at)-pixel..=b.plane+b.inset(at)+pixel,u);
            mesh.colored_vertex(if along_x{pos2(along,at)}else{pos2(at,along)},c);
        }
        if i>0 {
            for j in 0..5 {
                let v=(i-1)*6+j;
                mesh.add_triangle(v,v+1,v+6);
                mesh.add_triangle(v+1,v+7,v+6);
            }
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

fn island_links(p:&egui::Painter,rects:[Rect;4],right:bool,dock:f32,light:CoverLight,show_art:bool){
    let [music,timer,tools,date]=rects;
    let (a,b)=if date.left()<tools.left(){(date,tools)}else{(tools,date)};
    let row=a.union(b);
    let timer_top=timer.top()<row.top();
    let top=if timer_top{timer}else{row};
    if dock>0.001 {
        let all=if show_art{music.union(top)}else{top};
        p.rect_filled(Rect::from_min_size(all.min+vec2(4.,0.),vec2(all.width()-8.,3.*dock)),0,island_face(light.light));
    }
    let flow=light.lateral();
    let row_dock=if timer_top{0.}else{dock};
    liquid_link(p,LinkEdge::side(a,true,row_dock),LinkEdge::side(b,false,row_dock),true,
        LinkSpan::new(a.center().y+5.5*flow,13.+1.2*light.beat),1.,light);
    for (r,sign) in [(a,-1.),(b,1.)]{
        let distance=(r.width()*0.15).min(21.);
        let x=r.center().x+sign*distance*flow;
        let (upper,lower)=if timer_top{(timer,r)}else{(r,timer)};
        liquid_link(p,LinkEdge::row(upper,true),LinkEdge::row(lower,false),false,LinkSpan::new(x,14.+1.4*light.beat),1.,light);
    }
    if !show_art{return;}
    // Сбоку волна начинается только после угла. В самом углу значение u равно нулю.
    let mut art=music.shrink(cover_padding(p));
    art.max.y-=cover_depth(0.,light.phase,light.beat,light.level);
    let cover=LinkEdge::side(art,!right,dock);
    let adjacent=if right{b}else{a};
    let (upper,lower)=if timer_top{(timer,adjacent)}else{(adjacent,timer)};
    for (tile,dock,bottom) in [(upper,dock,false),(lower,0.,true)] {
        let edge=LinkEdge::side(tile,right,dock);
        let (first,last)=if right{(edge,cover)}else{(cover,edge)};
        let span=if bottom{
            LinkSpan::lower(first,last,1./p.pixels_per_point(),light)
        }else{
            LinkSpan::new(top.center().y+6.*flow,14.+1.4*light.beat)
        };
        liquid_link(p,first,last,true,span,1.,light);
    }
}

fn cover_padding(p:&egui::Painter)->f32{0.75/p.pixels_per_point()}

// Отступ от нижней границы слота. На паузе скругления остаются, волна исчезает.
fn cover_depth(f:f32,phase:f32,energy:f32,fade:f32)->f32{
    let u=((f-0.5).powi(2)+0.0004).sqrt()-0.02;
    let env=(std::f32::consts::PI*f).sin().max(0.).powf(1.2);
    let a=0.5+0.5*(6.*std::f32::consts::PI*u-phase*3.3).cos();
    let b=0.5+0.5*(20.*u+phase*4.).sin();
    let pulse=0.5+0.5*(phase*6.3+3.*u).cos();
    let wave=env*(0.14+0.82*a*(0.4+0.4*pulse+0.2*b));
    (7.+2.*energy.clamp(0.,1.))*fade.clamp(0.,1.)*(1.-wave)
}

fn cover_paint(p:&egui::Painter,r:Rect,art:Option<&egui::TextureHandle>,dock:f32,phase:f32,energy:f32,fade:f32,accent:Color32){
    use egui::epaint::{Mesh,Vertex};
    const N:u32=128;
    let pad=cover_padding(p);
    let r=r.shrink(pad);
    let mut image=art.map(|a|Mesh::with_texture(a.id()));
    let mut shade=Mesh::default();
    let crop=art.map(|a|{let s=a.size_vec2();vec2(s.y/s.x,s.x/s.y).min(vec2(1.,1.))}).unwrap_or(vec2(1.,1.));
    let dark=Color32::from_rgb(24,22,42);
    let radius=island_corner(dock) as f32;
    for i in 0..=N{
        let v=i as f32/N as f32;
        let f=(1.-(std::f32::consts::PI*v).cos())*0.5;
        let x=r.left()+r.width()*f;
        let dx=f.min(1.-f)*r.width();
        let corner=|rad:f32|rad-(rad*rad-(rad-dx).max(0.).powi(2)).max(0.).sqrt();
        let top=r.top()+corner(radius);
        let u=((x-r.left()-22.)/(r.width()-44.)).clamp(0.,1.);
        let bottom=r.bottom()-corner(22.)-cover_depth(u,phase,energy,fade);
        let halo=(-((f-0.28-0.16*(phase*0.9).sin()).powi(2))/0.072).exp();
        let t=halo*(0.09+0.10*fade+0.22*energy);
        let positions=[top-pad,top,top+(bottom-top)*0.20,top+(bottom-top)*0.46,top+(bottom-top)*0.80,bottom,bottom+pad];
        for (j,y) in positions.into_iter().enumerate(){
            let pos=pos2(x,y);
            let edge=j==0||j==6;
            if let Some(mesh)=image.as_mut(){
                let uv=pos2(0.5+(f-0.5)*crop.x,0.5+((y-r.top())/r.height()-0.5)*crop.y);
                mesh.vertices.push(Vertex{pos,uv,color:if edge{Color32::TRANSPARENT}else{Color32::WHITE}});
            }
            let color=if edge{Color32::TRANSPARENT}else if art.is_some(){
                let alpha=[0,24,151,184,198,231,0][j];
                let hue=if j==2||j==3{t*0.32}else{t};
                t::tint(kit::lerp(dark,accent,hue),alpha)
            }else{
                kit::lerp(dark,accent,([0.,0.38,0.32,0.17,0.07,0.11,0.][j]+t).min(1.))
            };
            shade.colored_vertex(pos,color);
        }
        if i>0{
            for j in 0..6{
                let base=(i-1)*7+j;
                shade.add_triangle(base,base+1,base+7);
                shade.add_triangle(base+1,base+8,base+7);
            }
        }
    }
    if let Some(mut pic)=image{pic.indices.clone_from(&shade.indices);p.add(egui::Shape::mesh(pic));}
    p.add(egui::Shape::mesh(shade));
}

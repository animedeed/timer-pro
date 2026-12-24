// Сохранённая тройка ролей 0.2.1 читается без преобразования рабочего профиля.
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
pub(crate) enum MiniTile { Music, Timer, Tools }

#[derive(Clone,Copy,Default,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct CoverLayout {
    pub music_right:bool,
    pub timer_top:bool,
    pub date_right:bool,
    #[serde(skip_serializing_if="std::ops::Not::not")]
    pub show_empty:bool,
}
const ART:usize=0;
const TIME:usize=1;
const ACTIONS:usize=2;
const DATE:usize=3;
const LABELS:[&str;4]=["Обложка","Таймер","Быстрые действия","Дата"];
const GROUP_W:f32=260.;
pub(super) const COVER_W:f32=MINI_BLOCK_H+MINI_GAP+GROUP_W;

impl CoverLayout {
    fn original_order(self)->Self {
        Self{show_empty:self.show_empty,..Default::default()}
    }
    fn swap(&mut self,from:usize,to:usize){
        if from==to{return}
        if from==ART||to==ART {self.music_right=!self.music_right}
        else if from==TIME||to==TIME {self.timer_top=!self.timer_top}
        else {self.date_right=!self.date_right}
    }
    #[cfg(test)]
    fn rects(self,area:Rect)->[Rect;4]{self.slots(area,MINI_GAP)}
    fn slots(self,area:Rect,gap:f32)->[Rect;4]{
        let gap=gap.clamp(t::BLOCK_GAP_MIN,t::BLOCK_GAP_MAX);
        let width=COVER_W-MINI_BLOCK_H-gap;
        let h=(MINI_BLOCK_H-gap)/2.;
        let left=area.center().x-COVER_W*0.5;
        let x=if self.music_right{left}else{left+MINI_BLOCK_H+gap};
        let y=area.top();
        let other=y+h+gap;
        let pair=if self.timer_top{other}else{y};
        let actions=width-gap-h;
        let at=|x,y,w,h|Rect::from_min_size(pos2(x,y),vec2(w,h));
        [at(if self.music_right{left+width+gap}else{left},y,MINI_BLOCK_H,MINI_BLOCK_H),
         at(x,if self.timer_top{y}else{other},width,h),
         at(if self.date_right{x}else{x+h+gap},pair,actions,h),
         at(if self.date_right{x+actions+gap}else{x},pair,h,h)]
    }
}
pub(super) fn dock_anchor(a:Pos2,work:Rect,pp:f32)->Pos2{
    let mut docked=mini_visible_anchor(a,work,pp);
    docked.y=work.top();
    docked
}

fn mini_visible_anchor(a:Pos2,work:Rect,pp:f32)->Pos2{
    let inset=(t::WINDOW_W-COVER_W)*0.5*pp;
    let left=work.left()-inset;
    pos2(a.x.clamp(left,(work.right()-inset-COVER_W*pp).max(left)),
         a.y.clamp(work.top(),(work.bottom()-MINI_BLOCK_H*pp).max(work.top())))
}
fn slot_at(rects:&[Rect;4],p:Pos2,art:bool)->Option<usize>{
    rects.iter().enumerate().find_map(|(i,r)|((i!=ART||art)&&r.expand(3.).contains(p)).then_some(i))
}
#[derive(Clone,Copy,PartialEq)]
enum GrabMode { Pending, Window, Tile }
#[derive(Clone,Copy)]
struct CoverGrab {
    tile:usize, local:Pos2, screen:Pos2, anchor:Pos2,
    since:Instant, mode:GrabMode, was_docked:bool,
}
#[derive(Default)]
struct CoverUi {
    beat:f32,sway:f32,
    resize:Option<PanelResize>,panel_focus:Option<Pos2>,
    grab:Option<CoverGrab>,snap:Option<([Rect;4],Instant)>,editing:bool,selected:Option<usize>,
    toggle_wait:Option<(String,bool,Instant)>,error:Option<Instant>,
}
fn cover_button(ui:&Ui,r:Rect,id:&str,glyph:&str,label:&str,size:f32,style:ButtonStyle,enabled:bool)->Response{
    let response=kit::button(ui,r,Id::new(id),Content::Icon{glyph,size,fill:matches!(glyph,ph::PLAY|ph::PAUSE|ph::SKIP_BACK|ph::SKIP_FORWARD)},style,enabled);
    response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,enabled,label));
    response.on_hover_text(label)
}
fn cover_timer_buttons(r:Rect)->[Rect;3]{
    let at=|dx,size| Rect::from_center_size(pos2(r.right()-dx,r.center().y),vec2(size,size));
    [at(107.,38.),at(66.,34.),at(27.,34.)]
}
fn cover_grabbable(tile:usize,r:Rect,point:Pos2,has_timer:bool,keys:&[Page])->bool{
    match tile {
        TIME if has_timer=>!cover_timer_buttons(r).iter().any(|b|b.expand(2.).contains(point)),
        TIME=>point.x<r.right()-113.||point.y<r.top()+10.||point.y>r.bottom()-10.,
        ACTIONS=>!action_buttons(r,keys).iter().any(|b|b.contains(point)),
        ART=>(point.y<r.top()+68.||point.x<r.left()+6.||point.x>r.right()-6.)&&!(point.x>=r.right()-36.&&point.y<r.top()+31.),
        _=>true,
    }
}
fn cover_clamp_rect(r:Rect,delta:Vec2,area:Rect)->Rect{
    let mut p=r.min+delta;
    p.x=p.x.clamp(area.left(),(area.right()-r.width()).max(area.left()));
    p.y=p.y.clamp(area.top(),(area.bottom()-r.height()).max(area.top()));
    Rect::from_min_size(p,r.size())
}

impl TimerApp{
    fn cover_page(&mut self,page:Page,ctx:&egui::Context){
        self.commit_presets(ctx);
        if self.wave.page==Some(page) { self.wave_home(None); }
        else { self.wave_go(page);self.wave.trail.clear(); }
        ctx.request_repaint();
    }
    fn cover_swap(&mut self,from:usize,to:usize,start:[Rect;4],ctx:&egui::Context){
        if from!=to{
            let mut l=self.config.wave_layout.cover.unwrap_or_default();
            l.swap(from,to);
            self.config.wave_layout.cover=Some(l);
            self.save_to_disk();
        }
        self.wave.cover.selected=None;
        self.wave.cover.snap=self.config.wave_layout.animate.then_some((start,Instant::now()));
        ctx.request_repaint();
    }
    fn cover_grab(&mut self,ui:&Ui,slots:[Rect;4],show_art:bool,area:Rect)->(Option<(usize,Rect)>,bool){
        let ctx=ui.ctx();
        let (point,pressed,down,release,shift,escape)=ctx.input(|i|(i.pointer.interact_pos().or(i.pointer.latest_pos()),i.pointer.primary_pressed(),i.pointer.primary_down(),i.pointer.primary_released(),i.modifiers.shift,i.key_pressed(egui::Key::Escape)));
        let point=point.or_else(||self.wave.cover.grab.map(|g|g.local));
        let target=point.and_then(|p|slot_at(&slots,p,show_art));
        let pp=ctx.pixels_per_point();
        let window=ctx.input(|i|i.viewport().outer_rect).map(|r|r.min);
        let screen=point.map(|p|window.and_then(|_|cursor_px()).unwrap_or_else(||((p.to_vec2()+window.unwrap_or_default().to_vec2())*pp).to_pos2()));
        let mut covered=false;
        if let (Some(i),Some(p),Some(mouse),Some(anchor))=(target,point,screen,self.anchor_px){
            let available=self.wave.cover.editing||shift||cover_grabbable(i,slots[i],p,self.widget_state().1.is_some(),self.config.wave_layout.island_keys());
            if available {
                ctx.set_cursor_icon(CursorIcon::Grab);
                if pressed && self.wave.cover.grab.is_none(){
                    self.wave.cover.grab=Some(CoverGrab{tile:i,local:p,screen:mouse,anchor,since:Instant::now(),mode:GrabMode::Pending,was_docked:self.config.wave_docked});
                }
            }
        }
        if escape{
            self.wave.cover.editing=false;
            self.wave.cover.selected=None;
            if let Some(g)=self.wave.cover.grab.take(){
                if g.mode==GrabMode::Window{self.anchor_px=Some(g.anchor);self.config.wave_docked=g.was_docked;self.drag_anchor_updated=true;}
                ctx.request_repaint();return (None,true)
            }
        }
        let Some(mut g)=self.wave.cover.grab else{return (None,false)};
        let delta=screen.unwrap_or(g.screen)-g.screen;
        if g.mode==GrabMode::Pending{
            let held=g.since.elapsed()>=Duration::from_millis(300);
            let moved=delta.length()>5.*pp;
            if moved||held{
                g.mode=if held||shift||self.wave.cover.editing{GrabMode::Tile}else{GrabMode::Window};
                if g.mode==GrabMode::Window{self.config.wave_docked=false;}
            }else if down{ctx.request_repaint_after(Duration::from_millis(35));}
        }
        self.wave.cover.grab=Some(g);
        let mut floating=None;
        if g.mode!=GrabMode::Pending{
            ctx.set_cursor_icon(CursorIcon::Grabbing);
            ctx.request_repaint();
            covered=true;
        }
        let ended=release||!down;
        match g.mode{
            GrabMode::Pending if ended && self.wave.cover.editing=>{
                if let Some(from)=self.wave.cover.selected.take(){self.cover_swap(from,g.tile,slots,ctx);}
                else{self.wave.cover.selected=Some(g.tile);}
            }
            GrabMode::Window=>{
                let mut a=g.anchor+delta;
                if ended {
                    // На стыке мониторов выбираем экран по центру видимого острова.
                    if let Some(work)=wave_work_area(a+vec2(t::WINDOW_W*0.5,MINI_BLOCK_H*0.5)*pp){
                        if a.y<=work.top()+14.*pp{
                            self.config.wave_docked=true;
                            a=dock_anchor(a,work,pp);
                        }else{a=mini_visible_anchor(a,work,pp);}
                    }
                }
                self.anchor_px=Some(a);
                self.drag_anchor_updated=true;
                if ended{self.config.widget_pos_px=Some([a.x.round() as i32,a.y.round() as i32]);self.save_to_disk();}
            }
            GrabMode::Tile=>{
                let r=cover_clamp_rect(slots[g.tile],delta/pp,area);
                if ended{
                    let mut start=slots;start[g.tile]=r;
                    self.cover_swap(g.tile,target.unwrap_or(g.tile),start,ctx);
                }else{floating=Some((g.tile,r));}
            }
            _=>{}
        }
        if ended{self.wave.cover.grab=None;ctx.request_repaint();}
        (floating,covered)
    }


    pub(super) fn cover_visible(&self)->bool{
        if !self.config.music_enabled||!self.config.wave_layout.player{return false;}
        match &self.music_last{
            Some(s)=>s.playing||!self.config.music_hide_idle,
            None=>self.config.wave_layout.cover.unwrap_or_default().show_empty
        }
    }

    #[cfg(test)]
    pub(super) fn draw_mini_blocks(&mut self,root:&mut Ui,area:Rect,accent:Color32){
        let light=self.cover_light(root.ctx(),accent,self.cover_visible());
        self.draw_island(root,area,accent,light);
    }

    fn draw_island(&mut self,root:&mut Ui,area:Rect,accent:Color32,light:CoverLight){
        let ctx=root.ctx().clone();
        let layout=self.config.wave_layout.cover.unwrap_or_default();
        let slots=layout.slots(area,self.config.block_gap);
        let show_art=self.cover_visible();
        if !show_art {
            self.wave.phase.running=false;
            self.wave.edge_fade=0.;
            self.wave.cover.toggle_wait=None;
            self.wave.cover.error=None;
            self.seek.drag=None;
            self.seek.pending=None;
        }
        let docked=self.config.wave_docked;
        let dock=ctx.animate_bool_with_time(Id::new("cover_attachment"),docked,if self.config.wave_layout.animate{0.38}else{0.});
        let (floating,covered)=self.cover_grab(root,slots,show_art,area);
        let motion=self.wave.cover.snap.map(|(start,at)|(start,kit::tween(at,0.24))).filter(|(_,t)|*t<1.);
        if motion.is_some(){ctx.request_repaint();}else{self.wave.cover.snap=None;}
        let editing=self.wave.cover.editing;
        if floating.is_none()&&motion.is_none(){
            island_links(root.painter(),slots,layout.music_right,dock,light,show_art);
        }
        let mut order=[ART,TIME,ACTIONS,DATE];
        if let Some((i,_))=floating{order.swap(i,3);}
        for i in order{
            if i==ART&&!show_art{continue;}
            let mut r=slots[i];
            if let Some((start,k))=motion {r=Rect::from_min_size(start[i].min.lerp(r.min,k),r.size());}
            if let Some((_,f))=floating.filter(|(tile,_)|*tile==i){r=f;}
            let top=if (r.top()-area.top()).abs()<1.{dock}else{0.};
            let mut ui=root.new_child(UiBuilder::new().max_rect(r).id_salt(("cover_tile",i)));
            ui.set_clip_rect(r.intersect(root.clip_rect()));
            if editing||covered||motion.is_some(){ui.disable();}
            if i!=ART{light.paint(ui.painter(),r,top);}
            match i{
                ART=>self.cover_player(&mut ui,r,accent,top,light),
                TIME=>self.cover_timer(&mut ui,r,accent),
                ACTIONS=>self.cover_actions(&mut ui,r,accent),
                _=>self.cover_date(&mut ui,r,accent)
            }
            if editing{
                let hit=root.interact(r,Id::new(("arrange_cover",i)),Sense::click());
                hit.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,format!("Переставить · {}",LABELS[i])));
                if hit.clicked()&&ctx.input(|input|input.key_pressed(egui::Key::Enter)||input.key_pressed(egui::Key::Space)){
                    if let Some(from)=self.wave.cover.selected.take(){self.cover_swap(from,i,slots,&ctx);}else{self.wave.cover.selected=Some(i);}
                }
                root.painter().rect_stroke(r.shrink(1.),20,Stroke::new(1.5,if self.wave.cover.selected==Some(i)||hit.has_focus(){accent}else{t::tint(accent,120)}),StrokeKind::Inside);
            }
        }
        if let Some((i,_))=floating{
            if let Some(target)=ctx.input(|input|input.pointer.interact_pos()).and_then(|p|slot_at(&slots,p,show_art)).filter(|n|*n!=i){
                root.painter().rect_stroke(slots[target].shrink(1.),20,Stroke::new(2.,accent),StrokeKind::Inside);
            }
        }
    }

    fn cover_date(&mut self,ui:&mut Ui,r:Rect,accent:Color32){
        let now=Local::now();
        let month=["янв","фев","мар","апр","май","июн","июл","авг","сен","окт","ноя","дек"][now.month0() as usize];
        let hit=ui.interact(r,Id::new("cover_date"),Sense::click());
        hit.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,"Дата · История"));
        let selected=self.wave.page==Some(History);
        if selected||hit.hovered(){ui.painter().rect_stroke(r.shrink(1.),20,Stroke::new(1.2,accent),StrokeKind::Inside);}
        kit::text(ui,r.center()-vec2(0.,8.),Align2::CENTER_CENTER,&format!("{:02}",now.day()),t::mono_medium(23.),t::TEXT_PRIMARY());
        kit::text(ui,r.center()+vec2(0.,13.),Align2::CENTER_CENTER,month,t::medium(13.5),kit::lerp(t::TEXT_PRIMARY(),accent,0.53));
        if hit.on_hover_text("История · удерживай для перестановки").clicked(){self.cover_page(History,ui.ctx());}
    }
    fn cover_timer(&mut self,ui:&mut Ui,r:Rect,accent:Color32){
        let ctx=ui.ctx().clone();
        let (state,idx)=self.widget_state();
        let data=idx.map(|i|{let v=&self.state.active_timers[i];(v.id,v.name.clone(),fmt_wave_time(v.time_left().as_secs()))});
        let [play,finish,plus]=cover_timer_buttons(r);
        let ringing=state==WidgetState::Ringing;
        let label=if ringing{"Время вышло"}else{data.as_ref().map(|(_,n,_)|n.as_str()).filter(|s|!s.is_empty()).unwrap_or("Таймер")};
        let digits=data.as_ref().map(|(_,_,s)|s.as_str()).unwrap_or("00:00");
        let text=Rect::from_min_max(r.min+vec2(12.,5.),pos2(play.left()-5.,r.bottom()-5.));
        let hit=ui.interact(text,Id::new("cover_timers"),Sense::click());
        hit.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,format!("Таймеры · {label} {digits}")));
        static_icon(ui,Rect::from_center_size(text.left_center()+vec2(8.,-13.),vec2(16.,16.)),if ringing{ph::BELL}else{ph::TIMER},15.,false,accent);
        kit::text_trunc(ui,text.left_center()+vec2(20.,-13.),Align2::LEFT_CENTER,label,t::medium(13.),t::TEXT_SECONDARY(),text.width()-20.);
        let size=if digits.len()>5{(text.width()/(digits.len() as f32*0.61)).min(22.)}else{26.};
        kit::text(ui,text.left_center()+vec2(1.,9.),Align2::LEFT_CENTER,digits,t::mono_medium(size),if ringing{t::DANGER()}else{t::TEXT_PRIMARY()});
        if hit.on_hover_text(format!("{label} · Открыть таймеры")).clicked(){self.cover_page(Timers,&ctx);return;}
        let quick=if let Some((id,_,_))=data{
            let glyph=if ringing{ph::BELL_SLASH}else if state==WidgetState::Running{ph::PAUSE}else{ph::PLAY};
            if cover_button(ui,play,"cover_run",glyph,if ringing{"Тихо"}else{"Пуск или пауза"},18.,ButtonStyle::solid(if t::is_light(){accent}else{kit::lerp(accent,Color32::WHITE,0.14)},20),true).clicked(){
                if ringing{self.silence(true);}else{self.toggle_timer(id);}
            }
            if cover_button(ui,finish,"cover_finish",ph::CHECK,"Завершить и записать в историю",17.,ButtonStyle::secondary(17),true).clicked(){self.remove_timer(id,true);}
            cover_button(ui,plus,"cover_plus",ph::PLUS,"Быстрый запуск",20.,ButtonStyle::ghost(t::TEXT_PRIMARY(),17),true)
        }else{
            let button=Rect::from_center_size(r.right_center()-vec2(61.,0.),vec2(98.,38.));
            kit::button(ui,button,Id::new("cover_launch"),Content::IconText{glyph:ph::PLUS,size:17.,fill:false,label:"Запуск",font:t::medium(15.),gap:5.},ButtonStyle::solid(accent,19),true)
        };
        quick.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,"Быстрый запуск"));
        if self.wave.quick==Some(Timer){ui.painter().rect_stroke(quick.rect.expand(1.),20,Stroke::new(1.4,t::TEXT_PRIMARY()),StrokeKind::Outside);}
        self.wave_quick_timers(&quick);
    }


    fn cover_toggle_media(&mut self,ctx:&egui::Context,s:&Snapshot){
        if self.wave_preview.is_some(){return;}
        self.wave.cover.error=None;
        self.wave.cover.toggle_wait=Some((s.source_id.clone(),s.playing,Instant::now()));
        self.handle_action(ctx,Action::MusicPlayPause);
        ctx.request_repaint_after(Duration::from_millis(180));
    }
    fn cover_player(&mut self,ui:&mut Ui,r:Rect,accent:Color32,dock:f32,light:CoverLight){
        let s=self.music_last.clone();
        let ctx=ui.ctx().clone();
        let playing=s.as_ref().is_some_and(|s|s.playing);
        let tone=self.cover_tone(accent);
        cover_paint(ui.painter(),r,self.cover.as_ref().map(|(_,tex)|tex),dock,light.phase,light.beat,light.level,tone);
        let white=Color32::WHITE;
        let ghost=ButtonStyle::ghost(white,15);
        let Some(s)=s else{
            self.wave.cover.toggle_wait=None;self.wave.cover.error=None;
            let info=ui.interact(r,Id::new("cover_no_session"),Sense::click());
            info.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,"Как подключить плеер"));
            let c=r.center();
            ui.painter().circle_filled(c-vec2(0.,29.),19.,t::tint(white,22));
            static_icon(ui,Rect::from_center_size(c-vec2(0.,29.),vec2(24.,24.)),ph::MUSIC_NOTES_SIMPLE,23.,false,white);
            kit::text(ui,c+vec2(0.,7.),Align2::CENTER_CENTER,"Нет музыки",t::medium(15.),white);
            kit::text(ui,c+vec2(0.,30.),Align2::CENTER_CENTER,"Как включить?",t::regular(13.),Color32::from_rgb(216,210,239));
            if info.clicked(){self.cover_page(Music,&ctx);}
            return;
        };
        if let Some((source,was,at))=self.wave.cover.toggle_wait.as_ref(){
            if *source!=s.source_id||*was!=s.playing{self.wave.cover.toggle_wait=None;}
            else if at.elapsed()>=Duration::from_secs(2){
                self.wave.cover.toggle_wait=None;self.wave.cover.error=Some(Instant::now());
            }else{ctx.request_repaint_after(Duration::from_millis(100));}
        }
        let failed=self.wave.cover.error.is_some_and(|at|at.elapsed()<Duration::from_secs(5));
        if self.config.music_sound_button && ui.rect_contains_pointer(r) && self.seek.drag.is_none(){
            let volume=Rect::from_center_size(r.right_top()+vec2(-20.,16.),vec2(26.,24.));
            ui.painter().rect_filled(volume,12,Color32::from_black_alpha(120));
            if cover_button(ui,volume,"cover_volume",ph::SPEAKER_HIGH,"Громкость и устройства",15.,ghost,true).clicked(){self.wave_toggle_quick(Panel(Audio));}
        }
        let title=if s.title.trim().is_empty(){s.source.as_str()}else{&s.title};
        let artist=if failed{"Нет ответа · повтори"}else if s.artist.trim().is_empty(){s.source.as_str()}else{&s.artist};
        let text=Rect::from_min_size(r.min+vec2(11.,29.),vec2(r.width()-22.,38.));
        let info=ui.interact(text,Id::new("cover_song"),Sense::click());
        info.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,format!("Плеер · {title}")));
        let artist_color=Color32::from_rgb(239,234,243);
        let width=text.width()-2.;
        let first=kit::galley(ui,title,t::medium(15.),white);
        let second=kit::galley(ui,artist,t::medium(12.5),artist_color);
        let overflow=((first.size().x-width).max(0.),(second.size().x-width).max(0.));
        let shift=if self.config.wave_layout.animate&&playing{
            self.marquee_step(&ctx,&format!("{}|{}|{}",s.source_id,title,artist),overflow.0,overflow.1,info.hovered(),self.seek.drag.is_some())
        }else{None};
        if let Some((x1,x2))=shift{
            let p=ui.painter().with_clip_rect(text.intersect(ui.clip_rect()));
            kit::paint_galley(&p,text.left_top()+vec2(1.-x1,10.),Align2::LEFT_CENTER,first,white);
            kit::paint_galley(&p,text.left_top()+vec2(1.-x2,28.),Align2::LEFT_CENTER,second,artist_color);
        }else{
            kit::text_trunc(ui,text.left_top()+vec2(1.,10.),Align2::LEFT_CENTER,title,t::medium(15.),white,width);
            kit::text_trunc(ui,text.left_top()+vec2(1.,28.),Align2::LEFT_CENTER,artist,t::medium(12.5),artist_color,width);
        }
        if info.on_hover_text(format!("{title} · {artist}")).clicked(){self.cover_page(Music,&ctx);}
        let mid=r.center_top()+vec2(0.,86.);
        ui.painter().rect_filled(Rect::from_center_size(mid,vec2(116.,37.)),20,Color32::from_black_alpha(92));
        let key=|x,size|Rect::from_center_size(mid+vec2(x,0.),vec2(size,size));
        if cover_button(ui,key(-38.,31.),"cover_prev",ph::SKIP_BACK,"Предыдущий трек",16.,ghost,s.can_prev).clicked(){self.media.send(MediaCmd::Previous);}
        if cover_button(ui,key(38.,31.),"cover_next",ph::SKIP_FORWARD,"Следующий трек",16.,ghost,s.can_next).clicked(){self.media.send(MediaCmd::Next);}
        if cover_button(ui,key(0.,34.),"cover_play",if playing{ph::PAUSE}else{ph::PLAY},if playing{"Приостановить"}else{"Воспроизвести"},16.,ButtonStyle::solid(white,18),s.can_toggle&&self.wave.cover.toggle_wait.is_none()).clicked(){
            self.cover_toggle_media(&ctx,&s);
        }
        let seek=Rect::from_center_size(r.center_top()+vec2(0.,116.),vec2(114.,21.));
        if s.can_seek&&s.duration_secs>0.{
            let mut shown=s.progress.unwrap_or(0.);
            if self.seek.pending.is_some_and(|(target,at)|(target-shown).abs()<0.02||at.elapsed()>Duration::from_millis(2500)){self.seek.pending=None;}
            if let Some(v)=self.seek.pending.map(|(v,_)|v).or(self.seek.drag){shown=v;}
            let out=kit::slider(ui,seek,Id::new("cover_seek"),&mut shown,white);
            if out.released{self.seek.drag=None;self.send_seek(shown,s.duration_secs);}
            else if out.changed{self.seek.drag=Some(shown);}
            if ui.rect_contains_pointer(seek)||self.seek.drag.is_some(){
                let at=fmt_track_time(shown as f64*s.duration_secs);
                ui.painter().rect_filled(Rect::from_center_size(r.center_top()+vec2(0.,15.),vec2(56.,21.)),10,Color32::from_black_alpha(175));
                kit::text(ui,r.center_top()+vec2(0.,15.),Align2::CENTER_CENTER,&at,t::mono_medium(12.),white);
            }
        }else{
            kit::text_trunc(ui,seek.center(),Align2::CENTER_CENTER,&s.source,t::regular(11.5),white,112.);
        }
    }
}

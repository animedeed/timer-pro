
#[derive(Clone,Copy,PartialEq,Eq,Debug)]
pub(super) enum Quick { Timer, Panel(Page) }
use Quick::*;
impl TimerApp {
    pub(super) fn wave_line_opacity(&mut self,ctx:&egui::Context,playing:bool)->f32{
        let visible=playing&&self.config.music_motion;
        let target=if visible{1.}else{0.};
        let dt=ctx.input(|i|i.stable_dt).clamp(0.001,0.06);
        self.wave.edge_fade=if self.config.wave_layout.animate{
            self.wave.edge_fade+(target-self.wave.edge_fade)*(1.-(-dt/0.055).exp())
        }else{target};
        if (target-self.wave.edge_fade).abs()<0.008{self.wave.edge_fade=target;}
        else{ctx.request_repaint();}
        self.wave.edge_fade
    }
    #[cfg(test)]
    fn wave_nav_icon(&mut self,ui:&mut Ui,p:Page)->Response{
        let (hit,slot)=ui.allocate_exact_size(vec2(30.,28.),Sense::hover());
        let chosen=self.wave.quick==Some(Panel(p));
        let color=accent_of(&self.config);
        let style=if chosen{ButtonStyle::accent(color,9)}else{ButtonStyle::ghost(t::TEXT_SECONDARY(),9)};
        let r=kit::button(ui,hit,slot.id.with(("shelf_icon",p as u8)),Content::Icon{glyph:p.icon(),size:16.,fill:false},style,true);
        r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,p.title()));
        if matches!(p,Wifi|Bt|Audio|Events){self.wave.quick_hits.insert(p,hit);self.wave.quick_ctx=Some(ui.ctx().clone());
            #[cfg(windows)]
            if self.wave.quick==Some(Panel(p)){quick_input::arm(Some(hit),ui.ctx());}
        }
        let on=self.wave.radio_flags.get(&p).copied();
        if on==Some(true)||chosen{
            let accent=accent_of(&self.config);
            ui.painter().rect_stroke(r.rect.shrink(2.),10,Stroke::new(1.,t::tint(accent,if chosen{190}else{90})),StrokeKind::Inside);
            if on==Some(true){ui.painter().circle_filled(r.rect.right_top()+vec2(-7.,6.),2.5,accent);}
        }
        let label=match on {Some(true)=>format!("{} · включено",p.title()),Some(false)=>format!("{} · выключено",p.title()),None=>p.title().into()};
        if self.config.wave_compact || chosen {r}
        else{r.on_hover_text(label)}
    }
    pub(super) fn wave_capture_flyout_source(&mut self,ctx:&egui::Context){
        let Some(Panel(p))=self.wave.quick else{return;};
        let Some(rect)=self.wave.quick_hits.get(&p).copied() else{return;};
        let pressed=ctx.input(|i|i.events.iter().any(|e|matches!(e,egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed:true,..} if rect.contains(*pos))));
        #[cfg(windows)] let pressed=quick_input::take()||pressed;
        if pressed {
            self.wave.suppress_nav_release=Some(p);
            self.wave_toggle_quick(Panel(p));
            ctx.request_repaint();
        }
    }
    fn wave_nav_pressed(&mut self,r:&Response,p:Page)->bool{
        let (down,up)=r.ctx.input(|i|{
            let mut down=None;let mut up=false;
            for e in &i.events{
                if let egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,..}=e{
                    if *pressed{down=Some(*pos);}else{up=true;}
                }
            }
            (down,up)
        });
        if self.wave.suppress_nav_release==Some(p){
            if up{self.wave.suppress_nav_release=None;}
            return false;
        }
        let same=self.wave.quick==Some(Panel(p));
        if same&&down.is_some_and(|pos|r.rect.contains(pos)){
            if !up{self.wave.suppress_nav_release=Some(p);}
            return true;
        }
        if p==Wifi && std::env::args_os().any(|a|a=="--wave-click-qa") && same && (down.is_some()||up){
            use std::io::Write;
            if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(storage::get_default_path().join("click-state.txt")){
                let _=writeln!(f,"Wi-Fi raw: down={down:?}, up={up}, source={:?}, clicked={}",r.rect,r.clicked());
            }
        }
        r.clicked()
    }
    #[cfg(test)]
    pub(super) fn wave_hover_hit(&mut self,ui:&Ui,_:Rect){
        self.wave.mini_focus=ui.ctx().memory(|m|m.focused()).is_some_and(|id|
            ["wave_mini_music","wave_mini_time","wave_mini_play","wave_mini_note","wave_fold"].into_iter().any(|k|Id::new(k)==id));
    }
    pub(super) fn wave_toggle_quick(&mut self,page:Quick){
        if std::env::args_os().any(|a|a=="--wave-click-qa"){
            use std::io::Write;
            if let Ok(mut f)=std::fs::OpenOptions::new().create(true).append(true).open(storage::get_default_path().join("click-state.txt")){
                let _=writeln!(f,"toggle {:?} from {:?}",page,self.wave.quick);
            }
        }
        if self.wave.page.is_some(){
            if let Some(ctx)=self.wave.quick_ctx.clone(){self.commit_presets(&ctx);}
            self.wave_home(None);
        }
        let was_audio=self.wave.quick==Some(Panel(Audio));
        if self.wave.quick==Some(Panel(Wifi)){self.wave.wifi_password.clear();}
        self.wave.quick=if self.wave.quick==Some(page){None}else{Some(page)};
        if self.config.wave_compact&&self.wave.quick.is_none(){self.wave.mini_until=Some(Instant::now()+Duration::from_millis(320));}
        if was_audio && self.wave.quick!=Some(Panel(Audio)){let mut ignored=false;self.sound.close(&mut ignored);self.menu_open=false;}
        #[cfg(windows)]
        if let Some(ctx)=&self.wave.quick_ctx{quick_input::arm(self.wave.quick.and_then(|q|if let Panel(p)=q{self.wave.quick_hits.get(&p).copied()}else{None}),ctx);}
        if page==Panel(Audio){
            self.menu_open=self.wave.quick.is_some();
            if self.menu_open{self.sound.show(false);}else{let mut ignored=false;self.sound.close(&mut ignored);}
        }
    }
    pub(super) fn wave_quick_timers(&mut self,btn:&Response){if btn.clicked(){self.wave_toggle_quick(Timer);}}
    pub(super) fn wave_notes(&mut self){
        match self.config.wave_layout.notes{
            2=>if let Some(id)=self.wave.last_note.filter(|id|self.note_index(*id).is_some()){
                self.open_note(id);self.wave_go(Notes);
            }else{self.wave_go(Notes);},
            1|3=>self.wave_toggle_quick(Panel(Notes)),
            _=>{self.notes_expanded=None;self.wave_go(Notes);}
        }
    }
    #[cfg(test)]
    pub(super) fn wave_shelf(&mut self,root:&mut Ui,rect:Rect){
        let detached=self.config.wave_layout.detached_shelf;
        let up=detached&&self.config.wave_layout.shelf_above;
        let target=shelf_home(up);
        let ctx=root.ctx().clone();
        let mid=rect.top()+if detached{
            if let Some((y,_))=self.wave.tools_drag{y}
            else if let Some((from,at))=self.wave.tools_snap{
                let u=kit::tween(at,if self.config.wave_layout.animate{t::ANIM_MUSIC_SNAP}else{0.001});
                if u>=1.{self.wave.tools_snap=None;}else{ctx.request_repaint_after(Duration::from_millis(12));}
                shelf_snap_y(from,target,u)
            }else{target}
        }else{116.};
        let shelf=Rect::from_center_size(pos2(rect.center().x,mid),vec2(rect.width()-74.,37.));
        if detached{
            wave_panel(root.painter(),shelf,17,false,0.,accent_of(&self.config),!t::is_light());
            // Same precedence as the original: register the surface first, controls claim their own clicks.
            let drag=root.interact(shelf,Id::new("tools_island_drag"),Sense::click_and_drag());
            let grip=Rect::from_center_size(shelf.center_bottom()-vec2(0.,3.5),vec2(25.,2.));
            root.painter().rect_filled(grip,1,t::tint(t::TEXT_SECONDARY(),95));
            let cursor=match (cursor_px(),self.anchor_px){
                (Some(p),Some(a))=>Some((p.y-a.y)/ctx.pixels_per_point()),
                _=>drag.interact_pointer_pos().map(|p|p.y-rect.top())
            };
            let local=mid-rect.top();
            if drag.drag_started(){if let Some(y)=cursor{self.wave.tools_drag=Some((local,y-local));self.wave.tools_snap=None;}}
            if drag.dragged(){
                if let (Some((y,grab)),Some(p))=(self.wave.tools_drag.as_mut(),cursor){*y=(p-*grab).clamp(shelf_home(true),shelf_home(false));}
                ctx.set_cursor_icon(CursorIcon::Grabbing);
                ctx.request_repaint_after(Duration::from_millis(12));
            }else if drag.hovered(){ctx.set_cursor_icon(CursorIcon::Grab);}
            if drag.drag_stopped(){if let Some((y,grab))=self.wave.tools_drag.take(){
                let dropped=cursor.map_or(y,|p|(p-grab).clamp(shelf_home(true),shelf_home(false)));
                let above=shelf_prefers_above(dropped);
                self.wave.tools_snap=Some((dropped,Instant::now()));
                if above!=up{self.config.wave_layout.shelf_above=above;self.save_to_disk();}
                ctx.request_repaint();
            }}
        }
        let area=Rect::from_center_size(pos2(rect.center().x,mid),vec2(shelf.width()-20.,28.));
        let mut content=root.new_child(UiBuilder::new().max_rect(area).id_salt("wave_shelf"));
        content.horizontal(|ui|{
            ui.spacing_mut().item_spacing.x=if detached{4.}else{8.};
            let mut shown=self.config.wave_layout.quick.clone();
            shown.retain(|p|SHORTCUTS.contains(p));shown.truncate(5);
            for p in shown{
                let r=if detached || matches!(p,Notes|Wifi|Bt|Music){self.wave_nav_icon(ui,p)}
                    else{ui.add_sized([67.,30.],egui::Button::new(p.title()).frame(false)).on_hover_text(p.title())};
                if self.wave_nav_pressed(&r,p){self.wave_shortcut(p);}
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
                for p in [System,Options,Layout,Events]{
                    let r=self.wave_nav_icon(ui,p);
                    if p==Events&&self.wave.alert.is_some(){ui.painter().circle_filled(r.rect.right_top()+vec2(-7.,6.),2.5,accent_of(&self.config));}
                    if self.wave_nav_pressed(&r,p){if p==Events{self.wave_toggle_quick(Panel(Events));}else{self.wave_go(p);}}
                }
            });
        });
        if self.config.wave_layout.note_preview{
            let area=Rect::from_min_size(rect.min+vec2(22.,137.),vec2(rect.width()-40.,31.));
            let mut strip=root.new_child(UiBuilder::new().max_rect(area).id_salt("note_preview"));
            let id=self.shown_timer_id().and_then(|i|self.config.wave_note_links.get(&i).copied());
            let note=id.and_then(|id|self.note_index(id).map(|i|&self.state.notes[i])).or_else(||self.state.notes.iter().find(|n|!n.done)).map(|n|(n.id,n.title.clone(),n.done));
            strip.horizontal(|ui|{if let Some((id,title,done))=note{
                if icon_button(ui,if done{ph::CHECK_SQUARE}else{ph::SQUARE},"Отметить заметку").clicked(){
                    if let Some(i)=self.note_index(id){self.state.notes[i].set_done(!done);self.save_to_disk();}
                }
                if ui.add(egui::Button::new(title).truncate()).clicked(){self.open_note(id);self.wave_go(Notes);}
            }else if row(ui,"Добавить заметку  ›").clicked(){self.wave_toggle_quick(Panel(Notes));}});
        }
    }
    #[cfg(test)]
    fn wave_shortcut(&mut self,page:Page){match page{Notes=>self.wave_notes(),Wifi|Bt|Audio=>self.wave_toggle_quick(Panel(page)),_=>self.wave_go(page)}}
    #[cfg(test)]
    pub(super) fn wave_mini_tools(&mut self,root:&mut Ui,rect:Rect,phase:f32){
        let r=Rect::from_min_size(rect.min+vec2(12.,61.-4.*(1.-phase)),vec2(rect.width()-24.,32.));
        let mut ui=root.new_child(UiBuilder::new().max_rect(r).id_salt("wave_mini_tools"));
        ui.set_clip_rect(rect.intersect(root.clip_rect()));
        ui.multiply_opacity(((phase-0.38)/0.62).clamp(0.,1.));
        if phase<0.82{ui.disable();}
        let accent=accent_of(&self.config);
        ui.painter().line_segment([r.left_top(),r.right_top()],Stroke::new(1.,t::tint(accent,34)));
        ui.horizontal(|ui|{
            ui.spacing_mut().item_spacing.x=3.;
            let s=self.music_last.clone();
            if ui.add_enabled_ui(s.as_ref().is_some_and(|s|s.can_prev),|ui|icon_button(ui,ph::SKIP_BACK,"Предыдущий трек")).inner.clicked(){self.media.send(MediaCmd::Previous);}
            self.wave_seek_bar(ui,s.as_ref(),(r.width()-7.*34.-7.*3.-3.).max(60.));
            if ui.add_enabled_ui(s.as_ref().is_some_and(|s|s.can_next),|ui|icon_button(ui,ph::SKIP_FORWARD,"Следующий трек")).inner.clicked(){self.media.send(MediaCmd::Next);}
            for p in [Audio,Wifi,Bt]{
                let r=self.wave_nav_icon(ui,p);if self.wave_nav_pressed(&r,p){self.wave_shortcut(p);}
            }
            let events=self.wave_nav_icon(ui,Events);
            if self.wave_nav_pressed(&events,Events){self.wave_toggle_quick(Panel(Events));}
            let r=icon_button(ui,ph::PLUS,"Быстрый запуск");self.wave_quick_timers(&r);
        });
    }
    pub(super) fn wave_quick_height(&self)->Option<f32>{
        match self.wave.quick.or(self.wave.quick_last)?{Timer=>Some(223.),Panel(Notes)=>Some(248.),Panel(Audio)=>Some(384.),Panel(Events)=>Some(250.),Panel(_)=>Some(310.)}
    }
    fn wave_draw_quick(&mut self,ui:&mut Ui,rect:Rect,q:Quick){
        let accent=accent_of(&self.config);
        if q==Panel(Audio)&&self.wave.quick==Some(q)&&!self.sound.is_open(){
            self.wave.quick=None;self.menu_open=false;return;
        }
        let area=Rect::from_min_max(rect.min+vec2(14.,10.),rect.max-vec2(14.,10.));
        let mut body=ui.new_child(UiBuilder::new().max_rect(area).id_salt("body"));
        let title=match q{Timer=>"Быстрый запуск",Panel(p)=>p.title()};
        if q!=Panel(Audio){body.horizontal(|ui|{
            ui.label(egui::RichText::new(title).font(t::medium(16.)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{if icon_button(ui,ph::X,"Закрыть").clicked(){self.wave_toggle_quick(q);}});
        });}
        if ui.is_enabled()&&self.wave.quick!=Some(q){return;}
        if q==Panel(Audio){
            let mut a=rect;
            a.max.y-=42.;self.wave_audio_sheet(&mut body,a,accent);
            let bottom=Rect::from_min_size(pos2(area.left(),a.bottom()),vec2(area.width(),30.));
            let mut end=ui.new_child(UiBuilder::new().max_rect(bottom).id_salt("more_audio"));
            end.columns(2,|cols|{
                if row(&mut cols[0],"Плеер  ›").clicked(){self.wave_go(Music);}
                if row(&mut cols[1],"Устройства  ›").clicked(){self.wave_go(Audio);}
            });
            return;
        }
        egui::ScrollArea::vertical().max_height(area.height()-38.).show(&mut body,|ui|{
            match q{
                Timer=>self.wave_timer_form(ui),
                Panel(Notes)=>self.wave_note_form(ui),
                Panel(Events)=>self.wave_events(ui),
                Panel(p)=>self.wave_radio_body(ui,p)
            }
        });
    }
    fn wave_timer_form(&mut self,ui:&mut Ui){
        let accent=accent_of(&self.config);
        let width=ui.available_width();
        let (field,_)=ui.allocate_exact_size(vec2(width,34.),Sense::hover());
        let r=text_field(ui,field,Id::new("wave_timer_quick_name"),&mut self.wave.quick_title,"Название таймера",accent);
        let mut start=(r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter))).then_some(Some(self.config.quick_seconds[0]));
        ui.add_space(6.);
        let (line,_)=ui.allocate_exact_size(vec2(width,33.),Sense::hover());
        let w=(width-18.)/4.;
        for (i,n) in self.config.quick_seconds.into_iter().enumerate(){
            let rect=Rect::from_min_size(line.min+vec2(i as f32*(w+6.),0.),vec2(w,33.));
            let label=fmt_wave_time(n);
            if kit::button(ui,rect,Id::new(("wave_quick_preset",i)),Content::Text{label:&label,font:t::mono_medium(13.)},
                if i==0{ButtonStyle::solid(accent,11)}else{ButtonStyle::secondary(11)},true).clicked(){start=Some(Some(n));}
        }
        ui.add_space(8.);
        if row(ui,"Запустить секундомер").clicked(){start=Some(None);}
        if row(ui,"Своё время и все таймеры  ›").clicked(){
            self.new_name=std::mem::take(&mut self.wave.quick_title);self.wave_go(Timers);
        }
        if let Some(seconds)=start{
            let name=std::mem::take(&mut self.wave.quick_title);
            self.add_timer(if name.trim().is_empty(){match seconds{None=>"Секундомер",Some(n) if n==self.config.quick_seconds[1]||n==self.config.quick_seconds[2]=>"Перерыв",_=>"Фокус"}.into()}else{name.trim().into()},
                seconds.map_or(TimerMode::Stopwatch,|n|TimerMode::Timer(Duration::from_secs(n))),true);
            self.wave.quick=None;
        }
    }
    fn wave_note_form(&mut self,ui:&mut Ui){
        let mut add=false;
        ui.horizontal(|ui|{
            let r=ui.add(egui::TextEdit::singleline(&mut self.wave.quick_note).hint_text("Новая заметка").char_limit(180).desired_width((ui.available_width()-50.).max(40.)));
            add=(r.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)))||ui.button("+").clicked();
        });
        if add&&!self.wave.quick_note.trim().is_empty(){let name=std::mem::take(&mut self.wave.quick_note);self.add_note(name.trim().into(),vec![],None);self.save_to_disk();}
        let rows:Vec<_>=self.state.notes.iter().filter(|n|!n.done).take(4).map(|n|(n.id,n.title.clone())).collect();
        if rows.is_empty(){ui.label("Нет открытых заметок");}
        for (id,title) in rows {ui.horizontal(|ui|{
            if icon_button(ui,ph::SQUARE,"Отметить").clicked(){if let Some(i)=self.note_index(id){self.state.notes[i].set_done(true);self.save_to_disk();}}
            if ui.add(egui::Button::new(title).truncate()).clicked(){self.open_note(id);self.wave_go(Notes);}
        });}
        if row(ui,"Все заметки  ›").clicked(){self.wave_go(Notes);}
    }
    pub(super) fn wave_seek_bar(&mut self,ui:&mut Ui,snap:Option<&Snapshot>,width:f32){
        let mut shown=snap.and_then(|s|s.progress).unwrap_or_default();
        if self.seek.pending.is_some_and(|(target,at)| (shown-target).abs()<0.02||at.elapsed()>Duration::from_millis(2500)){self.seek.pending=None;}
        if let Some(f)=self.seek.pending.map(|(f,_)|f).or(self.seek.drag){shown=f;}
        let can=snap.is_some_and(|s|s.can_seek&&s.duration_secs>0.);
        let (r,id)=ui.allocate_exact_size(vec2(width,28.),Sense::hover());
        let Some(duration)=snap.filter(|_|can).map(|s|s.duration_secs) else{
            ui.painter().line_segment([r.left_center()+vec2(7.,0.),r.right_center()-vec2(7.,0.)],Stroke::new(3.,t::LINE()));return;
        };
        let key=id.id.with("transport_seek");
        let s=kit::slider(ui,r,key,&mut shown,accent_of(&self.config));
        if s.released {self.seek.drag=None;self.send_seek(shown,duration);}
        else if s.changed {self.seek.drag=Some(shown);}
    }
    pub(super) fn wave_reset_note_tools(&mut self,id:u64){
        if self.wave.reminder_note!=Some(id){
            self.wave.note_choice=None;self.wave.reminder_note=Some(id);
            self.wave.reminder_when.clear();self.wave.reminder_message.clear();self.wave.reminder_rule=None;self.wave.reminder_edit=None;self.wave.reminder_hint.clear();
        }
    }
    pub(super) fn wave_toggle_note_link(&mut self,timer:u64,id:u64){
        if self.config.wave_note_links.get(&timer)==Some(&id){self.config.wave_note_links.remove(&timer);}
        else{self.config.wave_note_links.insert(timer,id);}
        self.save_to_disk();
    }
    pub(super) fn wave_note_actions(&mut self,ui:&mut Ui,area:Rect) {
        let Some(id)=self.notes_expanded.filter(|id|self.note_index(*id).is_some()) else{return;};
        self.wave_reset_note_tools(id);
        self.wave.last_note=Some(id);
        let bar_rect=Rect::from_min_size(area.min,vec2(area.width(),73.));
        ui.painter().rect_filled(bar_rect,14,t::SURFACE_2());
        let mut bar=ui.new_child(UiBuilder::new().max_rect(bar_rect.shrink(5.)).id_salt("note_tools").layout(egui::Layout::top_down(egui::Align::Min)));
        let timers:Vec<_>=self.state.active_timers.iter().map(|t|(t.id,t.name.clone())).collect();
        if self.wave.note_choice.is_none_or(|i|!timers.iter().any(|(id,_)|*id==i)){
            self.wave.note_choice=timers.iter().find(|(t,_)|self.config.wave_note_links.get(t)==Some(&id)).map(|(i,_)|*i).or_else(||self.shown_timer_id());
        }
        let title=self.wave.note_choice.and_then(|id|timers.iter().find(|(i,_)|*i==id)).map(|(_,n)|n.as_str()).unwrap_or("Нет активных таймеров");
        bar.horizontal(|ui|{
            let short:String=title.chars().take(17).collect();
            egui::ComboBox::from_id_salt(("note_timer",id)).width((ui.available_width()-109.).max(95.)).selected_text(short).show_ui(ui,|ui|{
                for (id,title) in &timers{
                    let bound=self.config.wave_note_links.get(id).is_some();
                    ui.selectable_value(&mut self.wave.note_choice,Some(*id),if bound{format!("Связан · {title}")}else{title.clone()});
                }
            });
            if let Some(timer)=self.wave.note_choice{
                let bound=self.config.wave_note_links.get(&timer)==Some(&id);
                if ui.button(if bound{"Отвязать"}else{"Привязать"}).clicked(){
                    self.wave_toggle_note_link(timer,id);
                }
            }
        });
        bar.horizontal(|ui|{
            for (g,label,which) in [(ph::PLAY,"Новый таймер по заметке",0),(ph::BELL,"Напоминания",1),(ph::CHECK,"Отметить выполненной или вернуть в работу",2)]{
                if !icon_button(ui,g,label).clicked(){continue;}
                let i=self.note_index(id).unwrap();
                match which{
                    0=>{let name=self.state.notes[i].title.clone();self.add_timer(name,TimerMode::Timer(Duration::from_secs(self.config.quick_seconds[0])),true);
                        if let Some(t)=self.state.active_timers.first(){self.config.wave_note_links.insert(t.id,id);self.wave.note_choice=Some(t.id);}self.save_to_disk();},
                    1=>self.wave_go(Reminders),
                    _=>{let done=self.state.notes[i].done;self.state.notes[i].set_done(!done);if !done{self.notes_done_open=true;}self.save_to_disk();}
                }
            }
            let n=&self.state.notes[self.note_index(id).unwrap()];
            if n.done{ui.label("Выполнено");}
        });
    }

}

const OPTIONS_HEIGHT:f32=450.;
fn scroll_content_width(width:f32,bar:f32)->f32{(width-bar-8.).max(40.)}

// Координаты относительно физического якоря. Главный остров не сдвигается при раскрытии.
fn deck_bounds(work:Rect, height:f32)->Rect{
    let gap=8.;
    let margin=(t::WINDOW_W-COVER_W)/2.;
    let start=MINI_BLOCK_H+gap;
    let below=work.bottom()-start;
    let above=-work.top()-gap;
    let x=margin.clamp(work.left(),(work.right()-COVER_W).max(work.left()));
    let center=|left:f32|{
        let h=height.min(work.height());
        let y=0.0f32.clamp(work.top(),(work.bottom()-h).max(work.top()));
        Rect::from_min_size(pos2(left,y),vec2(COVER_W,h))
    };
    if below>=height.min(395.)||below>=above&&below>=350.{
        return Rect::from_min_size(pos2(x,start),vec2(COVER_W,height.min(below)));
    }
    if above>=height.min(395.)||above>=below&&above>=350.{
        let h=height.min(above);
        return Rect::from_min_size(pos2(x,-h-gap),vec2(COVER_W,h));
    }
    if work.right()>=margin+gap+2.*COVER_W{return center(margin+COVER_W+gap);}
    if work.left()<=margin-gap-COVER_W{return center(margin-gap-COVER_W);}
    if below.max(above)>=190.{
        let h=height.min(below.max(above));
        Rect::from_min_size(pos2(x,if below>=above{start}else{-h-gap}),vec2(COVER_W,h))
    }else{center(x)}
}

impl TimerApp{
    pub(super) fn draw_cover_frame(&mut self,root:&mut Ui,accent:Color32){
        let ctx=root.ctx().clone();let pp=ctx.pixels_per_point();
        if self.wave.cover.editing && (self.wave.page.is_some()||self.wave.quick.is_some()){
            self.wave.cover.editing=false;self.wave.cover.selected=None;
        }
        // Панель звука обрабатывает Escape ещё в logic, в том числе до появления полей.
        if self.wave.quick==Some(Panel(Audio))&&!self.sound.is_open(){
            self.wave_toggle_quick(Panel(Audio));
        }
        if self.wave.page.is_none()&&self.wave.quick.is_none(){
            if self.notes_open{self.wave_go(Notes);}
            else if self.menu_open{self.wave_open(self.tab);}
        }else if self.notes_open&&self.wave.page!=Some(Notes){self.wave_go(Notes);}
        if self.wave.page==Some(Notes)&&!self.notes_open{self.wave_home(None);}
        if self.wave.page==Some(Audio)&&!self.sound.is_open(){self.wave_back();}
        if self.wave.page.is_some() && self.wave.quick.is_none() && ctx.input_mut(|i|i.consume_key(egui::Modifiers::NONE,egui::Key::Escape)){
            if self.hotkey_edit.is_some(){self.cancel_hotkey_edit();}else{self.commit_presets(&ctx);self.wave_back();}
        }
        // При увеличении интерфейса у края монитора оставляем доступными все кнопки.
        if self.applied.is_some_and(|(_,_,old,_,_)|(old-pp).abs()>0.001)
            && !self.config.wave_docked && self.wave.cover.grab.is_none(){
            if let Some((a,w))=self.anchor_px.and_then(|a|wave_work_area(a).map(|w|(a,w))){
                self.anchor_px=Some(mini_visible_anchor(a,w,pp));
                self.drag_anchor_updated=true;
            }
        }
        let work=self.anchor_px.or(self.initial_pos_px).and_then(|a|{
            let center=a+vec2(t::WINDOW_W*0.5,MINI_BLOCK_H*0.5)*pp;
            wave_work_area(center).map(|w|{
                let a=if self.config.wave_docked{dock_anchor(a,w,pp)}else{a};
                Rect::from_min_max(((w.min-a)/pp).to_pos2(),((w.max-a)/pp).to_pos2())
            })
        }).unwrap_or_else(||Rect::from_min_max(pos2(-700.,0.),pos2(1400.,800.)));
        let gap=self.config.block_gap.clamp(t::BLOCK_GAP_MIN,t::BLOCK_GAP_MAX);
        if let Some(q)=self.wave.quick{
            if ctx.input_mut(|i|i.consume_key(egui::Modifiers::NONE,egui::Key::Escape)){self.wave_toggle_quick(q);}
        }
        let page=self.wave.page;
        let deck_open=page.is_some();
        let open=self.wave.quick.is_some();
        let animate=self.config.wave_layout.animate;
        let duration=if page==Some(Notes){0.69}else{PAGE_OPEN};
        let deck_phase=if animate&&!open&&!self.wave.cover.editing{
            self.wave.deck_motion.advance_timed(&ctx,deck_open,duration,PAGE_CLOSE)
        }else{self.wave.deck_motion.settle(deck_open)};
        let mut deck=page.map(|p|deck_bounds(work,match p{
            Layout=>469.,Buttons=>408.,System=>{
                let keys=self.config.wave_layout.island_keys();
                let extra=if keys.contains(&Notes)&&keys.contains(&Audio){0.}else{40.};
                extra+if self.wave.window_options{480.}else{278.}
            },Options=>OPTIONS_HEIGHT,Music=>if self.music_last.is_some(){385.}else{235.},Events=>306.,
            Wifi|Bt|Links=>410.,Notes=>595.,History=>554.,Timers=>if self.state.active_timers.len()>1{492.}else if self.state.active_timers.is_empty(){367.}else{430.},_=>525.
        }));
        if let Some((p,d))=page.zip(deck){self.wave.last_deck=Some((p,d));}
        else if deck_phase>0.{deck=self.wave.last_deck.map(|(_,d)|d);}
        else{self.wave.last_deck=None;}
        if open{self.wave.quick_last=self.wave.quick;}
        let phase=if animate&&!deck_open&&!self.wave.cover.editing{
            self.wave.quick_motion.advance_timed(&ctx,open,QUICK_OPEN,QUICK_CLOSE)
        }else{self.wave.quick_motion.settle(open)};
        if !open&&phase==0.{self.wave.quick_last=None;}
        let base=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
        let slots=self.config.wave_layout.cover.unwrap_or_default().slots(base,gap);
        let art=self.cover_visible();
        let face=visible_face(slots,art);
        let quick=self.wave_quick_height().filter(|_|page.is_none()&&(open||phase>0.)).map(|h|{
            flyout_bounds(work,face,h,gap)
        });
        let toast=if deck.is_none()&&quick.is_none()&&!self.wave.cover.editing{
            self.wave_toast_offset(&ctx,MINI_BLOCK_H,0.,0.).map(|_|{
                let y=if work.bottom()<MINI_BLOCK_H+58.&&work.top()<=-58.{-58.}else{MINI_BLOCK_H+gap};
                Rect::from_min_size(pos2((t::WINDOW_W-318.)*0.5,y),vec2(318.,50.))
            })
        }else{None};
        let edit=self.wave.cover.editing.then(||deck_bounds(work,49.));
        let panel=deck.or(quick);
        let (shown,reserve)=if let Some(d)=panel{
            let now=ctx.input(|i|i.time);
            let bounds=PanelResize::update(&mut self.wave.cover.resize,d,quick.is_some(),now,animate);
            if bounds.0!=d{ctx.request_repaint();}
            bounds
        }else{
            self.wave.cover.resize=None;
            self.wave.cover.panel_focus=None;
            (base,base)
        };
        let envelope=panel_envelope(work,base,gap);
        let voice_phase=self.jarvis_phase(&ctx);
        let jarvis=if voice_phase>0.{
            let occupied:Vec<Rect>=[panel.map(|_|reserve),toast,edit].into_iter().flatten().collect();
            jarvis_bounds(work.intersect(envelope),face,&occupied,gap)
                .or_else(||jarvis_bounds(work,face,&occupied,gap))
        }else{None};
        let union=[Some(reserve),toast,edit,jarvis].into_iter().flatten().fold(base,Rect::union);
        let dragging=self.wave.cover.grab.is_some_and(|g|g.mode==GrabMode::Window);
        let surface=self.surface.choose(envelope,union,dragging);
        let offset=self.sync_geometry(&ctx,surface.height(),-surface.top(),-surface.left(),surface.right()-base.width());
        if self.hold_until_placed {
            if self.geometry_pending.is_some(){ctx.request_repaint_after(Duration::from_millis(16));return;}
            self.hold_until_placed=false;
        }
        let origin=root.max_rect().min.to_vec2()+offset;
        let widget=base.translate(origin);
        self.surface.show(union.translate(origin));
        let light=self.cover_light(&ctx,accent,art);
        if let Some(full)=panel{
            let focus=self.wave.cover.panel_focus.unwrap_or_else(||{
                match (self.wave.quick_last,self.wave.last_deck.map(|(p,_)|p)){
                    (Some(Timer),_)=>slots[TIME].right_center()-vec2(42.,0.),
                    (Some(Panel(Audio)),_)|(_,Some(Music)) if art=>slots[ART].center(),
                    (_,Some(History))=>slots[DATE].center(),
                    (_,Some(Timers))=>slots[TIME].center(),
                    _=>slots[ACTIONS].center()
                }
            });
            let attach=panel_attachment(slots.map(|r|r.translate(origin)),art,shown.translate(origin),focus+origin);
            let frame=PanelFrame{full:full.translate(origin),shown:shown.translate(origin),attachment:attach,
                phase:self.wave_preview.and(self.wave.test_open).unwrap_or(if deck.is_some(){deck_phase}else{phase}),
                quick:quick.is_some(),open:deck_open||open};
            if let Some((p,_))=self.wave.last_deck.filter(|_|deck.is_some()){
                if let Some(mut shell)=frame.unfold(root,p.title(),p.icon(),accent,light){
                    let rect=shell.max_rect();
                    self.draw_cover_deck(&mut shell,p,rect,accent);
                }
            }else if let Some(q)=self.wave.quick_last{
                let (title,glyph)=match q{Timer=>("Быстрый запуск",ph::TIMER),Panel(p)=>(p.title(),p.icon())};
                if let Some(mut shell)=frame.unfold(root,title,glyph,accent,light){
                    let rect=shell.max_rect();
                    self.wave_draw_quick(&mut shell,rect,q);
                }
            }
        }
        // Сначала шейка и панель, поверх них — источник. Край не перекрывает кнопки.
        let prior=(self.wave.page,self.wave.quick);
        self.draw_island(root,widget,accent,light);
        if prior!=(self.wave.page,self.wave.quick)&&(self.wave.page.is_some()||self.wave.quick.is_some()){
            self.wave.cover.panel_focus=ctx.input(|i|i.pointer.interact_pos())
                .map(|p|p-origin).filter(|p|face.contains(*p));
        }
        if let Some(t)=toast{self.wave_toast_draw(root,t.translate(origin));}
        if let Some(r)=jarvis{self.draw_jarvis(root,r.translate(origin),voice_phase,accent);}
        if let Some(e)=edit{
            let r=e.translate(origin);
            island_body(root.painter(),r,0.,t::is_light());
            let text=if self.wave.cover.selected.is_some(){"Выбери вторую плитку"}else{"Потяни плитку или выбери две"};
            kit::text(root,r.left_center()+vec2(15.,0.),Align2::LEFT_CENTER,text,t::medium(13.),t::TEXT_PRIMARY());
            let btn=Rect::from_center_size(r.right_center()-vec2(53.,0.),vec2(84.,32.));
            if kit::button(root,btn,Id::new("cover_done"),Content::Text{label:"Готово",font:t::medium(14.)},ButtonStyle::solid(accent,17),true).clicked(){
                self.wave.cover.editing=false;self.wave.cover.selected=None;ctx.request_repaint();
            }
        }
        self.prev_menu_open=self.menu_open;
    }

    fn draw_cover_deck(&mut self,root:&mut Ui,page:Page,rect:Rect,accent:Color32){
        let ctx=root.ctx().clone();
        let mut panel=root.new_child(UiBuilder::new().max_rect(rect).id_salt("cover_deck"));
        panel.set_clip_rect(rect.intersect(root.clip_rect()));

        // Дорисовываем предыдущую страницу в этом кадре, затем меняем состояние.
        let mut next=None;
        let mut close=false;
        let mut back_requested=false;
        let mut x=rect.left()+11.;
        let cy=rect.top()+28.;
        for (p,w) in [(Timers,80.),(History,77.),(Options,71.),(System,79.)]{
            let r=Rect::from_min_size(pos2(x,cy-16.),vec2(w,32.));
            let style=if page==p{ButtonStyle::accent_outline(accent,13)}else{ButtonStyle::ghost(t::TEXT_SECONDARY(),13)};
            if kit::button(&panel,r,Id::new(("cover_tab",p as u8)),Content::Text{label:p.title(),font:t::medium(13.5)},style,true).clicked(){
                next=Some(p);
            }
            x+=w;
        }
        let head=|dx|Rect::from_center_size(pos2(rect.right()-dx,cy),vec2(33.,32.));
        if cover_button(&panel,head(61.),"cover_customize",ph::GEAR,"Настроить остров",17.,
            if matches!(page,Layout|Buttons){ButtonStyle::accent_outline(accent,14)}else{ButtonStyle::ghost(t::TEXT_SECONDARY(),14)},true).clicked(){
            next=Some(Layout);
        }
        if cover_button(&panel,head(26.),"cover_close",ph::X,"Закрыть раздел",17.,ButtonStyle::ghost(t::TEXT_SECONDARY(),14),true).clicked(){
            close=true;
        }
        let mut area=Rect::from_min_max(rect.min+vec2(14.,55.),rect.max-vec2(14.,12.));
        let sub=!matches!(page,Timers|History|Options|System|Notes|Audio);
        if sub{
            let mut left=area.left()+5.;
            if !self.wave.trail.is_empty(){
                let back=Rect::from_min_size(area.min,vec2(30.,28.));
                if cover_button(&panel,back,"deck_back",ph::CARET_LEFT,"Назад",16.,ButtonStyle::secondary(12),true).clicked(){back_requested=true;}
                left+=32.;
            }
            kit::text(&panel,pos2(left,area.top()+14.),Align2::LEFT_CENTER,page.title(),t::medium(17.),t::TEXT_PRIMARY());
            area.min.y+=38.;
        }
        let alpha=if self.config.wave_layout.animate{self.wave.sheet_since.map(|at|kit::tween(at,0.16)).unwrap_or(1.)}else{1.};
        if alpha<1.{ctx.request_repaint();}
        let mut body=panel.new_child(UiBuilder::new().max_rect(area).id_salt(("cover_page",page as u8)));
        body.set_clip_rect(area.intersect(panel.clip_rect()));
        body.multiply_opacity(0.65+0.35*alpha);
        let min=match page{Notes=>385.,Timers=>299.,History=>394.,Audio=>350.,_=>0.};
        if area.height()<min{
            egui::ScrollArea::vertical().id_salt(("small_deck",page as u8)).max_height(area.height()).show(&mut body,|ui|{
                let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),min),Sense::hover());
                let mut inside=ui.new_child(UiBuilder::new().max_rect(r));
                self.cover_page_body(&mut inside,page,r,accent);
            });
        }else{self.cover_page_body(&mut body,page,area,accent);}
        if close{self.commit_presets(&ctx);self.wave_home(None);}
        else if back_requested{self.wave_back();}
        else if let Some(p)=next{self.cover_page(p,&ctx);}
    }
    fn cover_page_body(&mut self,body:&mut Ui,page:Page,area:Rect,accent:Color32){
        match page{
            Timers=>self.draw_timers_tab(body,area,accent),
            History=>self.draw_history_tab(body,area,accent),
            Notes=>{
                self.wave_note_actions(body,area);
                let mut a=area;
                if self.notes_expanded.is_some(){a.min.y+=86.;}
                self.draw_notes(body,a,accent);
                if self.wave.page==Some(Notes) && !self.notes_open{self.wave_home(None);}
            }
            Options=>{
                let mut header=body.new_child(UiBuilder::new().max_rect(area));
                if segments(&mut header,"",["Таймер","Музыка","Тема"],&mut self.wave.option_group,accent){
                    self.commit_presets(body.ctx());self.accent_picker_open=false;
                }
                let mut inner=area;inner.min.y+=43.;
                self.draw_options_tab(body,inner,accent);
            }
            Audio=>self.wave_audio_sheet(body,area,accent),
            _=>self.wave_scroll(body,area,accent,page),
        }
    }
}

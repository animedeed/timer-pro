// Список панели 0.2.3 хранится отдельно от старой полки и её порядка.
const BASIC_KEYS:[Page;2]=[Notes,Audio];
const RADIO_KEYS:[Page;4]=[Notes,Audio,Wifi,Bt];
const AVAILABLE_KEYS:[Page;8]=[Notes,Audio,Wifi,Bt,Events,Music,History,Options];

impl LayoutPrefs {
    fn island_keys(&self)->&[Page]{
        self.cover_keys.as_deref().filter(|keys|{
            (1..=4).contains(&keys.len()) && keys.iter().enumerate()
                .all(|(i,key)|AVAILABLE_KEYS.contains(key)&&!keys[..i].contains(key))
        }).unwrap_or(&BASIC_KEYS)
    }

    fn set_island_keys(&mut self,keys:&[Page]){
        let mut next=Vec::with_capacity(4);
        for &p in keys {
            if AVAILABLE_KEYS.contains(&p)&&!next.contains(&p){next.push(p);}
            if next.len()==4{break;}
        }
        self.cover_keys=(!next.is_empty()&&next!=BASIC_KEYS).then_some(next);
    }
}

fn action_label(p:Option<Page>,compact:bool)->&'static str {
    match p {
        None=>"Меню",
        Some(Bt) if compact=>"BT",
        Some(Bt)=>"Bluetooth",
        Some(p)=>p.title(),
    }
}

// При пяти кнопках отдадим заметкам больше ширины, чем короткой подписи BT.
fn action_buttons(r:Rect,keys:&[Page])->Vec<Rect>{
    let mut weights=[1.;5];
    if keys.len()>=3{
        for (i,p) in keys.iter().enumerate(){
            weights[i]=match p {
                Notes|History|Events=>50.,Audio=>36.,Wifi=>32.,Bt=>28.,_=>41.
            };
        }
        weights[keys.len()]=39.;
    }
    let factor=(r.width()-6.)/weights[..=keys.len()].iter().sum::<f32>();
    let mut x=r.left()+3.;
    weights[..=keys.len()].iter().map(|w|{
        let step=w*factor;
        let key=Rect::from_center_size(pos2(x+step*0.5,r.center().y),vec2(step-1.,50.));
        x+=step;
        key
    }).collect()
}

impl TimerApp{
    fn set_cover_keys(&mut self,keys:&[Page],ctx:&egui::Context){
        self.config.wave_layout.set_island_keys(keys);
        self.wave.quick_hits.clear();
        self.save_to_disk();
        ctx.request_repaint();
    }

    fn wave_buttons(&mut self,ui:&mut Ui,accent:Color32){
        let mut keys=self.config.wave_layout.island_keys().to_vec();
        let mut changed=false;
        ui.horizontal(|ui|{
            ui.label(egui::RichText::new("На острове").font(t::medium(14.)));
            ui.label(egui::RichText::new(format!("{} из 4",keys.len())).color(t::TEXT_SECONDARY()));
        });
        ui.add_space(3.);
        for pair in AVAILABLE_KEYS.chunks(2){
            let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),40.),Sense::hover());
            for (i,&p) in pair.iter().enumerate(){
                let w=(r.width()-7.)*0.5;
                let b=Rect::from_min_size(r.min+vec2(i as f32*(w+7.),0.),vec2(w,r.height()));
                let at=keys.iter().position(|k|*k==p);
                let enabled=if at.is_some(){keys.len()>1}else{keys.len()<4};
                let style=if at.is_some(){ButtonStyle::accent_outline(accent,13)}else{ButtonStyle::secondary(13)};
                let hit=kit::button(ui,b,Id::new(("choose_action",p as u8)),Content::IconText{
                    glyph:p.icon(),size:16.,fill:false,label:p.title(),font:t::medium(13.),gap:7.
                },style,enabled);
                if let Some(idx)=at{
                    kit::text(ui,b.right_center()-vec2(12.,0.),Align2::CENTER_CENTER,&(idx+1).to_string(),t::mono_medium(11.),accent);
                }
                if hit.clicked() {
                    if let Some(idx)=at{keys.remove(idx);}else{keys.push(p);}
                    changed=true;
                }
            }
        }
        let hint=if keys.len()==4{"Чтобы заменить кнопку, сначала убери одну."}
            else{"Порядок зависит от выбора. «Меню» всегда справа."};
        ui.label(egui::RichText::new(hint).font(t::regular(12.5)).color(t::TEXT_SECONDARY()));
        ui.add_space(6.);
        let basic=keys==BASIC_KEYS;
        let radios=keys==RADIO_KEYS;
        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),37.),Sense::hover());
        let label=if radios{"Вернуть заметки и звук"}else if basic{"Добавить Wi-Fi и Bluetooth"}else{"Заметки, звук, Wi-Fi и Bluetooth"};
        let glyph=if radios{ph::ARROW_COUNTER_CLOCKWISE}else{ph::GRID_FOUR};
        if kit::button(ui,r,Id::new("radio_keys_preset"),Content::IconText{glyph,size:16.,fill:false,label,font:t::medium(13.),gap:7.},
            if radios{ButtonStyle::secondary(13)}else{ButtonStyle::solid(accent,13)},true).clicked(){
            keys=if radios{BASIC_KEYS.to_vec()}else{RADIO_KEYS.to_vec()};changed=true;
        }
        if !radios && !basic && row(ui,"Оставить заметки и звук").clicked(){
            keys=BASIC_KEYS.to_vec();changed=true;
        }
        if changed{self.set_cover_keys(&keys,ui.ctx());}
    }

    fn cover_actions(&mut self,ui:&mut Ui,r:Rect,accent:Color32){
        let ctx=ui.ctx().clone();
        let keys=self.config.wave_layout.island_keys();
        let buttons=action_buttons(r,keys);
        let mut items=[None;5];
        for (i,&p) in keys.iter().enumerate(){items[i]=Some(p);}
        let compact=buttons.len()>=4;
        for (i,rect) in buttons.into_iter().enumerate(){
            let action=items[i];
            let label=action_label(action,compact||rect.width()<68.);
            let glyph=match action {
                Some(p)=>p.icon(),
                None if self.wave.page.is_some()=>ph::CARET_UP,
                _=>ph::GRID_FOUR,
            };
            let active=match action{
                Some(p)=>self.wave.page==Some(p)||self.wave.quick==Some(Panel(p)),
                None=>self.wave.page.is_some_and(|p|!items.contains(&Some(p))),
            };
            let radio=action.filter(|p|matches!(p,Wifi|Bt)).and_then(|p|self.wave.radio_flags.get(&p).copied());
            let name=action.map(Page::title).unwrap_or("Меню");
            let tip=match radio {
                Some(on)=>format!("{} · {}",name,if on{"включено"}else{"выключено"}),
                None=>name.to_owned(),
            };
            let hit=ui.interact(rect,Id::new(("cover_action",action)),Sense::click());
            hit.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,&tip));
            if active||hit.hovered()||hit.has_focus(){
                ui.painter().rect_filled(rect,12,t::tint(accent,if active{43}else{25}));
                if active||hit.has_focus(){ui.painter().rect_stroke(rect,12,Stroke::new(1.1,accent),StrokeKind::Inside);}
            }
            let ink=if active||radio==Some(true){kit::lerp(t::TEXT_PRIMARY(),accent,0.54)}else{t::TEXT_PRIMARY()};
            let pos=rect.center()-vec2(0.,9.);
            static_icon(ui,Rect::from_center_size(pos,vec2(21.,21.)),glyph,if compact{18.}else{19.},false,ink);
            let font=if compact{11.3}else{12.5};
            let text_width=kit::galley(ui,label,t::medium(font),ink).size().x.max(1.);
            let font=(font*(rect.width()-1.)/text_width).clamp(10.,font);
            kit::text_trunc(ui,rect.center()+vec2(0.,12.),Align2::CENTER_CENTER,label,t::medium(font),ink,rect.width());
            let alert=action==Some(Notes)&&self.state.notes.iter().any(|n|n.overdue())||action.is_none()&&self.wave.alert.is_some();
            if alert||radio==Some(true){
                ui.painter().circle_filled(pos+vec2(9.5f32.min(rect.width()*0.5-3.),-8.),2.4,if alert{t::DANGER()}else{accent});
            }
            if !ui.is_enabled(){continue;}
            if hit.hovered(){ctx.set_cursor_icon(CursorIcon::PointingHand);}
            if hit.secondary_clicked(){self.cover_page(Buttons,&ctx);return;}
            let quick=action.filter(|p|matches!(p,Wifi|Bt|Audio|Events));
            let clicked=if let Some(p)=quick{
                self.wave.quick_hits.insert(p,rect);self.wave.quick_ctx=Some(ctx.clone());
                #[cfg(windows)] if self.wave.quick==Some(Panel(p)){quick_input::arm(Some(rect),&ctx);}
                self.wave_nav_pressed(&hit,p)
            }else{hit.clicked()};
            hit.on_hover_text(format!("{tip} · ПКМ — настроить кнопки"));
            if clicked{
                match action{
                    Some(p) if self.wave.page==Some(p)=>self.wave_home(None),
                    Some(Notes)=>self.wave_notes(),
                    Some(p) if quick.is_some()=>self.wave_toggle_quick(Panel(p)),
                    Some(p)=>self.cover_page(p,&ctx),
                    None if self.wave.page.is_some()=>{self.commit_presets(&ctx);self.wave_home(None);},
                    None=>self.cover_page(Timers,&ctx),
                }
                ctx.request_repaint();
            }
        }
    }
}


impl TimerApp {
    fn wave_audio_sheet(&mut self,ui:&mut Ui,area:Rect,accent:Color32){
        let s=self.media.snapshot();
        if self.sound.draw(ui,area,accent,s.as_ref().map(|s|s.source.as_str())) {
            if self.wave.quick==Some(Panel(Audio)){self.wave_toggle_quick(Panel(Audio));}else{self.wave_back();}
        }
    }
    fn wave_player(&mut self,ui:&mut Ui,accent:Color32){
        self.update_cover_texture(ui.ctx());
        let Some(s)=self.music_last.clone() else{ui.label("Включи музыку в приложении или браузере. Когда Windows передаст управление, здесь появится трек.");if row(ui,"Звук  ›").clicked(){self.wave_go(Audio);}return;};
        ui.vertical_centered(|ui|{
            if let Some((_,tex))=&self.cover{ui.add(egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(),vec2(102.,102.))).corner_radius(22));}
            ui.label(egui::RichText::new(&s.title).font(t::medium(19.)).color(accent));
            ui.label(if s.artist.is_empty(){&s.source}else{&s.artist});
        });
        ui.separator();
        let width=(ui.available_width()-12.).max(80.);
        self.wave_seek_bar(ui,Some(&s),width);
        let f=self.seek.drag.or_else(||self.seek.pending.map(|p|p.0)).or(s.progress).unwrap_or_default();
        ui.label(format!("{} / {}",fmt_track_time(f as f64*s.duration_secs),fmt_track_time(s.duration_secs)));
        ui.horizontal(|ui|{
            for (enabled,glyph,label,command) in [
                (s.can_prev,ph::SKIP_BACK,"Предыдущий",MediaCmd::Previous),
                (s.can_toggle,if s.playing{ph::PAUSE}else{ph::PLAY},"Пуск / пауза",MediaCmd::TogglePlayPause),
                (s.can_next,ph::SKIP_FORWARD,"Следующий",MediaCmd::Next)]{
                if ui.add_enabled_ui(enabled,|ui|icon_button(ui,glyph,label)).inner.clicked(){
                    if matches!(command,MediaCmd::TogglePlayPause){self.music_paused_by_alarm=false;}
                    self.media.send(command);
                }
            }
        });
        if row(ui,"Громкость и устройства  ›").clicked(){self.wave_go(Audio);}
    }
    fn wave_system(&mut self,ui:&mut Ui){
        let accent=accent_of(&self.config);let mut changed=false;
        for pair in [[Wifi,Bt],[Events,Voice],[Keys,Music]]{
            let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),45.),Sense::hover());
            for (i,p) in pair.into_iter().enumerate(){
                let w=(r.width()-8.)*0.5;
                let b=Rect::from_min_size(r.min+vec2(i as f32*(w+8.),0.),vec2(w,r.height()));
                let active=self.wave.radio_flags.get(&p)==Some(&true);
                let label=if p==Keys{"Клавиши"}else{p.title()};
                let response=kit::button(ui,b,Id::new(("system",p as u8)),Content::IconText{glyph:p.icon(),size:17.,fill:false,label,font:t::medium(14.),gap:9.},
                    if active{ButtonStyle::accent(accent,14)}else{ButtonStyle::secondary(14)},true);
                if active{ui.painter().circle_filled(b.right_top()+vec2(-13.,12.),2.7,accent);}
                if response.clicked(){self.wave_go(p);return;}
            }
        }
        // Снятые с острова заметки и звук остаются доступны из меню.
        let hidden=[Notes,Audio].map(|p|!self.config.wave_layout.island_keys().contains(&p));
        if hidden.iter().any(|v|*v){
            let mut open=None;
            ui.columns(hidden.iter().filter(|v|**v).count(),|cols|{
                for (col,p) in cols.iter_mut().zip([Notes,Audio].into_iter().zip(hidden).filter_map(|(p,h)|h.then_some(p))){
                    if row(col,&format!("{}  ›",p.title())).clicked(){open=Some(p);}
                }
            });
            if let Some(p)=open{self.wave_go(p);return;}
        }
        ui.add_space(6.);
        if row(ui,"Окно, трей и данные  ›").clicked(){self.wave.window_options=!self.wave.window_options;}
        if !self.wave.window_options{return;}
        if wave_switch(ui,"Поверх других окон",&mut self.config.always_on_top,true,accent){
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::WindowLevel(if self.config.always_on_top{egui::WindowLevel::AlwaysOnTop}else{egui::WindowLevel::Normal}));
            changed=true;
        }
        changed|=wave_switch(ui,"Значок в трее",&mut self.config.tray_enabled,true,accent);
        if self.config.tray_enabled{changed|=wave_switch(ui,"Сворачивать в трей",&mut self.config.close_to_tray,true,accent);}
        if changed{self.save_to_disk();}
        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),34.),Sense::hover());
        if self.draw_data_row(ui,r.left(),r.top(),r.width()){self.save_to_disk();}
        if row(ui,"Хранилище  ·  открыть папку").clicked(){{let data=storage::state_file_path(self.config.data_path.as_ref()); if let Some(dir)=data.parent(){let _=std::process::Command::new("explorer.exe").arg(dir).spawn();}}}
        if row(ui,"Закрыть Timer Pro 2").clicked(){self.sync_and_save();ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);}
    }
    pub(super) fn wave_event(&mut self,title:String,note:Option<u64>){
        if self.config.notify_enabled{self.wave.alert=Some((title.clone(),note,Instant::now()));}
        self.wave.events.insert(0,(title,note,Local::now().format("%H:%M").to_string()));
        self.wave.events.truncate(50);
    }
    pub(super) fn wave_toast_offset(&mut self,ctx:&egui::Context,base:f32,above:f32,below:f32)->Option<f32>{
        if self.wave.alert.as_ref().is_some_and(|(_,_,at)|at.elapsed()>Duration::from_secs(8)){self.wave.alert=None;}
        if self.wave.alert.is_none()||self.wave.quick.is_some(){return None;}
        ctx.request_repaint_after(Duration::from_millis(100));
        let can_above=self.anchor_px.and_then(|a|wave_work_area(a).map(|w|a.y-(above+58.)*ctx.pixels_per_point()>=w.top())).unwrap_or(false);
        Some(if !self.config.wave_compact&&can_above{-(above+58.)}else{base+below+8.})
    }
    pub(super) fn wave_toast_draw(&mut self,ui:&mut Ui,rect:Rect){
        let Some((title,note,at))=self.wave.alert.clone() else{return;};let accent=accent_of(&self.config);
        let alpha=kit::tween(at,0.22);
        let rect=rect.translate(vec2(0.,-5.*(1.-alpha)));
        if alpha<1.{ui.ctx().request_repaint();}
        wave_panel(ui.painter(),rect,19,false,0.,accent,!t::is_light());
        let dot=rect.min+vec2(16.,25.);
        ui.painter().circle_filled(dot,3.8,accent);
        let hit=Rect::from_min_max(rect.min+vec2(22.,4.),rect.max-vec2(38.,4.));
        kit::text(ui,pos2(hit.left()+3.,hit.top()+9.),Align2::LEFT_CENTER,if note.is_some(){"Напоминание"}else{"Событие"},t::medium(10.),accent);
        kit::text_trunc(ui,pos2(hit.left()+3.,hit.top()+25.),Align2::LEFT_CENTER,&title,t::medium(13.),t::TEXT_PRIMARY(),hit.width()-6.);
        if ui.interact(hit,Id::new("island_notice"),Sense::click()).on_hover_text("Открыть уведомление").clicked(){
            self.wave.alert=None;
            if let Some(id)=note.filter(|id|self.note_index(*id).is_some()){self.open_note(id);self.wave_go(Notes);}
            else{self.wave_toggle_quick(Panel(Events));}
        }
        let close=Rect::from_center_size(rect.right_center()-vec2(20.,0.),vec2(29.,29.));
        if kit::button(ui,close,Id::new("notice_close"),Content::Icon{glyph:ph::X,size:13.,fill:false},ButtonStyle::ghost(t::TEXT_SECONDARY(),10),true).on_hover_text("Скрыть уведомление").clicked(){self.wave.alert=None;}
    }
    fn wave_reminders(&mut self,ui:&mut Ui){
        let Some(i)=self.wave.reminder_note.and_then(|id|self.note_index(id))else{ui.label("Открой заметку, чтобы добавить напоминание.");return;};
        let now=notes::now();let title=self.state.notes[i].title.clone();let accent=accent_of(&self.config);
        ui.label(egui::RichText::new(title).font(t::medium(16.)).color(accent));
        let saved=[self.state.notes[i].reminder.clone(),self.state.notes[i].second_reminder.clone()];
        for (index,slot) in saved.iter().enumerate(){
            let Some(reminder)=slot else{continue;};
            ui.group(|ui|{
                ui.strong(format!("{} · {}",index+1,notes::format_when(reminder,now)));
                if !reminder.message.is_empty(){ui.label(&reminder.message);}
                ui.horizontal(|ui|{
                    if ui.button("Изменить").clicked(){
                        self.wave.reminder_edit=Some(index);
                        self.wave.reminder_when=reminder.at.format("%d.%m.%Y %H:%M").to_string();
                        self.wave.reminder_message=reminder.message.clone();self.wave.reminder_rule=Some(reminder.repeat);
                    }
                    if ui.button("Удалить").clicked(){
                        if index==0 {self.state.notes[i].reminder=None;}else{self.state.notes[i].second_reminder=None;}
                        if self.wave.reminder_edit==Some(index){self.wave.reminder_edit=None;}
                        self.save_to_disk();
                    }
                });
            });
        }
        let dest=self.wave.reminder_edit.or_else(||saved.iter().position(Option::is_none));
        let Some(dest)=dest else {ui.label("На заметку можно поставить два напоминания. Выбери одно, чтобы изменить.");return;};
        ui.separator();ui.strong(if self.wave.reminder_edit.is_some(){"Изменить напоминание"}else{"Добавить напоминание"});
        let at=ui.add(egui::TextEdit::singleline(&mut self.wave.reminder_when).hint_text("Завтра в 9, через 20 минут…").desired_width(f32::INFINITY).char_limit(90));
        ui.add(egui::TextEdit::singleline(&mut self.wave.reminder_message).hint_text("Текст уведомления (необязательно)").desired_width(f32::INFINITY).char_limit(200));
        let rules=[(None,"Из фразы"),(Some(Repeat::Once),"Один раз"),(Some(Repeat::Daily),"Каждый день"),(Some(Repeat::Weekdays),"По будням"),(Some(Repeat::Weekly),"Раз в неделю")];
        let label=rules.iter().find(|(r,_)|*r==self.wave.reminder_rule).map(|(_,n)|*n).unwrap_or("Из фразы");
        egui::ComboBox::new("reminder_repeat","Повтор").selected_text(label).show_ui(ui,|ui|{
            for (r,txt) in rules{ui.selectable_value(&mut self.wave.reminder_rule,r,txt);}
        });
        if row(ui,"Сохранить напоминание").clicked()||(at.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter))){
            let text=self.wave.reminder_when.trim();
            let parsed=NaiveDateTime::parse_from_str(text,"%d.%m.%Y %H:%M").ok().map(|at|(at,Repeat::Once))
                .or_else(||notes::parse_when_text(text,now).map(|w|(w.at,w.repeat)));
            if let Some((when,repeat))=parsed.filter(|(at,_)|*at>now){
                let mut r=Reminder::new(when,self.wave.reminder_rule.unwrap_or(repeat));
                r.message=self.wave.reminder_message.trim().into();
                let note=&mut self.state.notes[i];if dest==0{note.reminder=Some(r);}else{note.second_reminder=Some(r);}
                self.wave.reminder_edit=None;self.wave.reminder_when.clear();self.wave.reminder_message.clear();self.wave.reminder_rule=None;self.wave.reminder_hint="Сохранено".into();
                self.save_to_disk();
            }else{self.wave.reminder_hint="Укажи будущую дату: например, «завтра в 9» или «25.12.2026 18:30».".into();}
        }
        if !self.wave.reminder_hint.is_empty(){ui.label(&self.wave.reminder_hint);}
    }
    fn wave_events(&mut self,ui:&mut Ui){
        if row(ui,"Пример уведомления").clicked(){
            let title="Проверка уведомлений Timer Pro".to_owned();
            self.wave_event(title.clone(),None);
            self.wave.alert=Some((title,None,Instant::now()));
            if self.wave.quick==Some(Panel(Events)){self.wave_toggle_quick(Panel(Events));}
            else if self.wave.page==Some(Events){self.wave_home(None);}

        }
        for (msg,note,at) in self.wave.events.clone() {
            if row(ui,&format!("{at}   {msg}")).clicked(){if let Some(id)=note.filter(|id|self.note_index(*id).is_some()){
                self.open_note(id);self.wave_go(Notes);
            }else{self.wave_go(History);}}
        }
        if self.wave.events.is_empty(){ui.label("Пока нет событий этой сессии.");}
    }
    fn wave_voice(&mut self,ui:&mut Ui,accent:Color32){
        let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),VOICE_GROUP_H+8.),Sense::hover());
        if self.draw_voice_group(ui,r.left(),r.top(),r.width(),accent){self.save_to_disk();}
        ui.separator();
        let txt=ui.add(egui::TextEdit::singleline(&mut self.wave.command).hint_text("Джарвис, …").desired_width(f32::INFINITY).char_limit(200));
        let mut exec=((txt.lost_focus()&&ui.input(|i|i.key_pressed(egui::Key::Enter)))||ui.button("Выполнить команду").clicked()).then(||self.wave.command.clone());
        for cmd in ["Таймер на 10 минут Урок","Заметка Подобрать задачи","Следующий трек","Громкость 40","Покажи заметки"]{
            if row(ui,cmd).clicked(){exec=Some(cmd.into());}
        }
        if let Some(cmd)=exec{self.wave_voice_text(ui.ctx(),&cmd);}
    }
    pub(super) fn wave_voice_text(&mut self,ctx:&egui::Context,cmd:&str){
        let phrase=cmd.trim().trim_start_matches("Джарвис").trim_start_matches("джарвис")
            .trim_start_matches(|c:char|c==','||c.is_whitespace());
        self.reply_to_command(ctx,phrase,crate::voice::parse_command_at(phrase,notes::now()));
    }
    fn wave_keys(&mut self,ui:&mut Ui,accent:Color32){
        if let Some(HotkeyEdit::SystemConflict{since,..})=&self.hotkey_edit{
            if since.elapsed().as_secs_f32()>=t::HOTKEY_SYSTEM_CONFLICT_HOLD{self.hotkey_edit=None;}
            else{ui.ctx().request_repaint_after(Duration::from_millis(100));}
        }
        if ui.checkbox(&mut self.config.hotkeys_enabled,"Глобальные горячие клавиши").changed(){self.apply_hotkeys();self.save_to_disk();}
        for (i,&action) in Action::ALL.iter().enumerate(){
            let h=if self.hotkey_edit.as_ref().is_some_and(|e|e.action()==action){24.}else{0.};
            let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),30.+h),Sense::hover());
            let row=Rect::from_min_size(r.min,vec2(r.width(),30.));
            if self.draw_hotkey_row(ui,row,i,action,accent,self.config.hotkeys_enabled,h){self.save_to_disk();}
        }
        if row(ui,"Восстановить сочетания").clicked(){
            self.cancel_hotkey_edit();self.config.hotkeys=AppConfig::default().hotkeys;self.apply_hotkeys();self.save_to_disk();
        }
    }
    fn wave_layout(&mut self,ui:&mut Ui){
        let ctx=ui.ctx().clone();let accent=accent_of(&self.config);
        let old=self.config.wave_layout.scale;
        let mut scale=self.wave.zoom_preview.unwrap_or(old);
        let mut apply=false;

        let (card,_)=ui.allocate_exact_size(vec2(ui.available_width(),98.),Sense::hover());
        ui.painter().rect_filled(card,17,t::SURFACE_2());
        kit::text(ui,card.min+vec2(13.,20.),Align2::LEFT_CENTER,"Масштаб интерфейса",t::medium(14.),t::TEXT_PRIMARY());
        kit::text(ui,pos2(card.right()-13.,card.top()+20.),Align2::RIGHT_CENTER,&format!("{:.0}%",scale*100.),t::mono_medium(14.),accent);
        let r=Rect::from_min_size(card.min+vec2(12.,33.),vec2(card.width()-24.,24.));
        let mut ratio=(scale-0.60)/0.65;
        let drag=kit::slider(ui,r,Id::new("wave_scale_v2"),&mut ratio,accent);
        if drag.changed{scale=((0.60+ratio*0.65)*100.).round()/100.;self.wave.zoom_preview=Some(scale);}
        if drag.released && self.wave.zoom_preview.is_some(){apply=true;}
        let mut choices=ui.new_child(UiBuilder::new().max_rect(Rect::from_min_size(card.min+vec2(10.,63.),vec2(card.width()-20.,28.))).id_salt("zoom_choices"));
        choices.horizontal(|ui|{for n in [0.75,0.85,0.90,1.0,1.15]{
            if ui.selectable_label((scale-n).abs()<0.005,format!("{:.0}%",n*100.)).clicked(){scale=n;apply=true;}
        }});
        if apply {
            self.wave.zoom_preview=None;
            if scale!=old {self.config.wave_layout.scale=scale;ctx.set_zoom_factor(scale);self.save_to_disk();}
        }
        ui.add_space(6.);
        if row(ui,"Быстрые кнопки  ›").clicked(){self.wave_go(Buttons);return;}
        let docked=self.config.wave_docked;
        if row(ui,if docked{"Открепить от верхнего края  ›"}else{"Прикрепить к верхнему краю  ›"}).clicked(){self.wave_home(None);self.wave_dock(&ctx,!docked);return;}
        if row(ui,"Переставить плитки  ›").clicked(){
            self.wave_home(None);self.wave.cover.editing=true;self.wave.cover.selected=None;ctx.request_repaint();return;
        }
        let layout=self.config.wave_layout.cover.unwrap_or_default();
        if layout!=layout.original_order() && row(ui,"Вернуть исходный порядок").clicked(){
            self.config.wave_layout.cover=Some(layout.original_order());
            self.save_to_disk();
        }
        ui.label(egui::RichText::new("Для переноса удерживай плитку или тяни с Shift.").size(12.5).color(t::TEXT_SECONDARY()));
        let mut changed=wave_switch(ui,"Плавные переходы",&mut self.config.wave_layout.animate,true,accent);
        changed|=segments(ui,"Кнопка заметок",["Список","Ввод","Последняя","Рядом"],&mut self.config.wave_layout.notes,accent);
        if changed{self.save_to_disk();}
    }
}

fn segments<const N:usize>(ui:&mut Ui,title:&str,labels:[&str;N],value:&mut u8,accent:Color32)->bool{
    if !title.is_empty(){ui.label(egui::RichText::new(title).color(t::TEXT_SECONDARY()));}
    let (r,_)=ui.allocate_exact_size(vec2(ui.available_width(),31.),Sense::hover());
    ui.painter().rect_filled(r,11,t::SURFACE_2());
    let step=r.width()/N as f32;
    let mut changed=false;
    for (i,label) in labels.into_iter().enumerate(){
        let b=Rect::from_min_size(r.min+vec2(i as f32*step+2.,2.),vec2(step-4.,27.));
        let active=*value==i as u8;
        if kit::button(ui,b,Id::new(("layout_option",title,i)),Content::Text{label,font:t::medium(13.)},
            if active{ButtonStyle::solid(accent,8)}else{ButtonStyle::ghost(t::TEXT_SECONDARY(),8)},true).clicked()&&!active{
            *value=i as u8;changed=true;
        }
    }
    changed
}

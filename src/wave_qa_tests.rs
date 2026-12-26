
#[test]
fn wave_pause_keeps_phase_and_resume_has_no_jump() {
    let mut p=Phase::default();assert_eq!(p.advance(1.0,true,1),0.);
    let playing=p.advance(1.08,true,1);assert!(playing>0.);
    assert_eq!(p.advance(1.12,false,1),playing);
    assert_eq!(p.advance(50.0,false,1),playing);
    assert_eq!(p.advance(100.0,true,1),playing);
    assert!(p.advance(100.06,true,1)>playing);
}
#[test]
fn paused_smtc_uses_last_position_and_accepts_explicit_seek() {
    let mut p=Progress::default();
    let mut s=Snapshot{source_id:"test".into(),source:"Test".into(),title:"One".into(),artist:"".into(),
        progress:Some(0.42_f32),duration_secs:120.,playing:true,can_prev:false,can_next:false,can_toggle:true,can_seek:true,cover:None};
    assert_eq!(p.update(&s,false),Some(0.42));
    s.playing=false;s.progress=Some(0.38);
    assert_eq!(p.update(&s,false),Some(0.42));
    assert_eq!(p.update(&s,false),Some(0.42));
    s.progress=Some(0.64);assert_eq!(p.update(&s,true),Some(0.64));
    s.playing=true;s.progress=Some(0.65);assert_eq!(p.update(&s,false),Some(0.65));
    s.title="Two".into();s.progress=Some(0.);assert_eq!(p.update(&s,false),Some(0.));
}
#[test]
fn wave_layout_clamps_to_small_default_and_keeps_blocks() {
    let cfg:LayoutPrefs=serde_json::from_str("{}").unwrap();
    assert_eq!(cfg.scale,0.90);assert!(cfg.player);assert_eq!(cfg.quick.len(),5);
    assert!(cfg.expand.page().is_none());
}

#[test]
fn quick_flyout_prefers_the_right_and_falls_back_within_the_monitor() {
    let area=Rect::from_min_max(pos2(-700.,0.),pos2(830.,760.));
    let right=quick_bounds(area,364.,60.,310.,8.,60.,0.);
    assert_eq!(right.left(),372.);assert_eq!(right.top(),8.);
    let edge=Rect::from_min_max(pos2(-680.,-15.),pos2(450.,690.));
    let left=quick_bounds(edge,364.,60.,310.,8.,60.,0.);
    assert_eq!(left.right(),-8.);
    let narrow=Rect::from_min_max(pos2(-10.,-50.),pos2(440.,650.));
    let below=quick_bounds(narrow,424.,162.,310.,8.,162.,0.);
    assert_eq!(below.top(),170.);
}

#[test]
fn old_notes_migrate_and_two_reminders_preserve_text_and_repeat() {
    let mut n:notes::Note=serde_json::from_str("{\"title\":\"Coffee\",\"id\":12}").unwrap();
    assert!(n.reminder.is_none()&&n.second_reminder.is_none());
    let now=NaiveDate::from_ymd_opt(2026,12,15).unwrap().and_hms_opt(9,0,0).unwrap();
    n.reminder=Some(Reminder::new(now,Repeat::Once));
    let mut other=Reminder::new(now,Repeat::Weekly);
    other.message="Текст уведомления".into();n.second_reminder=Some(other);
    let mut saved:notes::Note=serde_json::from_str(&serde_json::to_string(&n).unwrap()).unwrap();
    for r in [&mut saved.reminder,&mut saved.second_reminder].into_iter().flatten(){assert!(r.due(now));r.advance(now);}
    assert!(saved.overdue());
    let weekly=saved.second_reminder.unwrap();
    assert_eq!(weekly.message,"Текст уведомления");
    assert_eq!(weekly.at,now+chrono::Duration::days(7));
}

#[test]
fn docked_media_cannot_be_placed_above_the_monitor() {
    let w=Rect::from_min_max(pos2(-1920.,24.),pos2(0.,1080.));
    assert_eq!(media_limits(Some(w),Some(pos2(-900.,24.)),1.25,true,143.,94.,8.),(false,true));
    assert_eq!(media_limits(Some(w),Some(pos2(-900.,40.)),1.25,false,143.,94.,8.),(false,true));
    assert_eq!(media_limits(Some(w),Some(pos2(-900.,999.)),1.25,false,143.,94.,8.),(true,false));
    assert_eq!(media_limits(Some(w),Some(pos2(-900.,450.)),1.25,false,143.,94.,8.),(true,true));
}

#[test]
fn cover_all_arrangements_leave_four_reachable_tiles(){
    let area=Rect::from_min_size(pos2(0.,0.),vec2(424.,MINI_BLOCK_H));
    for bits in 0..8 {
        let layout=CoverLayout{music_right:bits&1!=0,timer_top:bits&2!=0,date_right:bits&4!=0,..Default::default()};
        let slots=layout.rects(area);
        for (i,r) in slots.iter().enumerate(){
            assert!(area.contains_rect(*r));
            assert_eq!(slot_at(&slots,r.center(),true),Some(i));
            assert!(!slots[i+1..].iter().any(|b|r.intersects(*b)));
        }
        assert_eq!(slots[ART].size(),vec2(136.,136.));
        assert_eq!(slots[DATE].size(),vec2(64.,64.));
        assert_eq!(slots[ACTIONS].height(),slots[TIME].height());
        assert_eq!(slot_at(&slots,slots[ART].center(),false),None);
    }
}
#[test]
fn toolbar_snap_uses_intermediate_frames_and_nearest_finish(){
    let from=shelf_home(false);let to=shelf_home(true);
    assert!(!shelf_prefers_above(from));assert!(shelf_prefers_above(to));
    assert_eq!(shelf_snap_y(from,to,0.),from);
    let mid=shelf_snap_y(from,to,0.5); assert!(mid<from&&mid>to);
    assert_eq!(shelf_snap_y(from,to,1.),to);
}

#[test]
fn cover_order_does_not_overwrite_old_miniblocks_order(){
    let old=r#"{"scale":0.75,"mini_layout":1,"mini_order":["Tools","Timer","Music"]}"#;
    let mut l:LayoutPrefs=serde_json::from_str(old).unwrap();
    assert!(l.cover.is_none());
    assert!(!serde_json::to_value(&l).unwrap().as_object().unwrap().contains_key("cover"));
    let mut grid=CoverLayout::default();
    grid.swap(ART,TIME);grid.swap(ACTIONS,DATE);
    l.cover=Some(grid);
    let restored:LayoutPrefs=serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert_eq!(restored.cover,Some(grid));
    assert_eq!(restored.scale,0.75);
    assert_eq!(restored.mini_order,Some([MiniTile::Tools,MiniTile::Timer,MiniTile::Music]));
}
#[test]
fn cover_buttons_never_start_window_drag(){
    let area=Rect::from_min_size(Pos2::ZERO,vec2(424.,MINI_BLOCK_H));
    let slots=CoverLayout::default().rects(area);
    for r in cover_timer_buttons(slots[TIME]){assert!(!cover_grabbable(TIME,slots[TIME],r.center(),true,&BASIC_KEYS));}
    for r in action_buttons(slots[ACTIONS],&BASIC_KEYS){assert!(!cover_grabbable(ACTIONS,slots[ACTIONS],r.center(),false,&BASIC_KEYS));}
    assert!(cover_grabbable(DATE,slots[DATE],slots[DATE].center(),true,&BASIC_KEYS));
    assert!(!cover_grabbable(ART,slots[ART],slots[ART].center()+vec2(0.,48.),true,&BASIC_KEYS));
    for r in slots{for delta in [vec2(-900.,-300.),vec2(850.,400.)]{assert!(area.contains_rect(cover_clamp_rect(r,delta,area)));}}
}
#[test]
fn cover_deck_does_not_cross_monitor_edges(){
    let widget=Rect::from_min_size(pos2(10.,0.),vec2(COVER_W,MINI_BLOCK_H));
    for top in [0.,-50.,-273.,-550.,-740.]{
        for left in [0.,-700.,-1156.]{
            let work=Rect::from_min_size(pos2(left,top),vec2(1580.,900.));
            let deck=deck_bounds(work,525.);
            assert!(work.contains_rect(deck));
            assert!(!deck.intersects(widget));
        }
    }
}
#[test]
fn cover_silhouette_has_no_stroke_or_motion_at_rest(){
    for j in 0..101{
        let f=j as f32/100.;
        assert_eq!(cover_depth(f,1.,1.,0.),0.);
        for phase in [0.,1.,3.,5.]{
            assert!((0.0..=9.).contains(&cover_depth(f,phase,1.,1.)));
        }
    }
    assert_ne!(cover_depth(0.5,0.,0.,1.),cover_depth(0.5,1.,0.,1.));
}
#[test]
fn mini_anchor_keeps_visible_tiles_on_negative_dpi_monitor(){
    let work=Rect::from_min_max(pos2(-1920.,-50.),pos2(0.,990.));
    for pp in [0.6,0.9375,1.25,1.875,2.5]{
        for x in [-1710.,-1350.,-1050.]{
            let expected=pos2(x,work.top());
            let anchor=dock_anchor(pos2(x,217.),work,pp);
            assert_eq!(anchor,expected);
            assert_eq!(dock_anchor(anchor,work,pp),anchor);
        }
        for p in [pos2(-2200.,-100.),pos2(-2.,980.)]{
            let a=mini_visible_anchor(p,work,pp);
            let visible=Rect::from_min_size(a+vec2((t::WINDOW_W-COVER_W)*0.5*pp,0.),vec2(COVER_W,MINI_BLOCK_H)*pp);
            assert!(work.expand(0.001).contains_rect(visible));
            let docked=dock_anchor(p,work,pp);
            assert_eq!(docked,pos2(a.x,work.top()));
        }
    }
}

#[test]
fn cover_gaps_keep_controls_inside_at_both_limits(){
    let area=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    for gap in [4.,8.,12.,16.]{
        let r=CoverLayout::default().slots(area,gap);
        assert_eq!(r[ART].width(),r[ART].height());
        assert_eq!(r[DATE].width(),r[DATE].height());
        assert_eq!(r[TIME].top()-r[ACTIONS].bottom(),gap);
        assert_eq!(r[DATE].left()-r[ART].right(),gap);
        for b in action_buttons(r[ACTIONS],&BASIC_KEYS){assert!(r[ACTIONS].contains_rect(b));}
        for b in cover_timer_buttons(r[TIME]){assert!(r[TIME].contains_rect(b));}
    }
}

#[test]
#[ignore="Отдельный тестовый профиль, события только в egui"]
fn cover_input_with_real_egui_and_isolated_storage(){
    use egui::{Event,Modifiers,PointerButton};
    let root=std::env::current_exe().unwrap().parent().unwrap().join(format!("cover-input-{}-{}",std::process::id(),Local::now().timestamp_millis()));
    storage::init_test_profile(root.clone()).unwrap();
    let ctx=egui::Context::default();
    let config=AppConfig{hotkeys_enabled:false,tray_enabled:false,notify_enabled:false,voice_enabled:false,music_enabled:false,..Default::default()};
    let mut app=TimerApp::new(&eframe::CreationContext::_new_kittest(ctx.clone()),config);
    app.config.wave_layout.animate=false;
    // Используем настоящий стартовый масштаб и отдельно задаём масштаб экрана.
    app.placed=true;
    app.hold_until_placed=false;
    app.anchor_px=Some(pos2(200.,120.));
    let frame=|app:&mut TimerApp,events:Vec<Event>,modifiers:Modifiers|{
        let mut input=egui::RawInput{screen_rect:Some(Rect::from_min_size(Pos2::ZERO,vec2(900.,820.))),events:std::iter::once(Event::ModifiersChanged(modifiers)).chain(events).collect(),..Default::default()};
        input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap().native_pixels_per_point=Some(1.25);
        let mut out=ctx.run_ui(input,|ui|{
            let accent=accent_of(&app.config);
            app.wave_capture_flyout_source(&ctx);
            app.draw_cover_frame(ui,accent);
        });
        out.textures_delta.clear();
        for p in ctx.tessellate(out.shapes,out.pixels_per_point){
            if let egui::epaint::Primitive::Mesh(m)=p.primitive{
                assert!(m.is_valid()&&m.vertices.iter().all(|v|v.pos.is_finite()));
            }
        }
    };
    let button=|pos,pressed,modifiers| Event::PointerButton{pos,button:PointerButton::Primary,pressed,modifiers};
    let click=|app:&mut TimerApp,p:Pos2|{
        frame(app,vec![],Modifiers::NONE);
        frame(app,vec![Event::PointerMoved(p),button(p,true,Modifiers::NONE)],Modifiers::NONE);
        frame(app,vec![button(p,false,Modifiers::NONE)],Modifiers::NONE);
    };
    let drag=|app:&mut TimerApp,p:Pos2,q:Pos2,m:Modifiers|{
        frame(app,vec![],m);
        frame(app,vec![Event::PointerMoved(p),button(p,true,m)],m);
        frame(app,vec![Event::PointerMoved(q)],m);
        frame(app,vec![button(q,false,m)],m);
    };
    let area=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    let slots=CoverLayout::default().rects(area);
    let buttons=action_buttons(slots[ACTIONS],&BASIC_KEYS);
    let [notes,sound,menu]=[0,1,2].map(|i|buttons[i].center());
    click(&mut app,menu);assert_eq!(app.wave.page,Some(Timers));
    click(&mut app,menu);assert_eq!(app.wave.page,None);
    click(&mut app,notes);assert_eq!(app.wave.page,Some(Notes));
    click(&mut app,notes);assert_eq!(app.wave.page,None);
    click(&mut app,slots[DATE].center());assert_eq!(app.wave.page,Some(History));
    click(&mut app,slots[DATE].center());assert_eq!(app.wave.page,None);
    click(&mut app,sound);assert_eq!(app.wave.quick,Some(Panel(Audio)));
    click(&mut app,sound);assert_eq!(app.wave.quick,None);
    app.wave.preview_radios();
    // Проходим тот же путь, что и пользователь. Координаты берём у отрисованной кнопки.
    let click_widget=|app:&mut TimerApp,id:Id|{
        frame(app,vec![],Modifiers::NONE);
        let hit=ctx.read_response(id).expect("Кнопка не отрисована");
        assert!(hit.enabled()&&hit.interact_rect.contains(hit.rect.center()),"Кнопка {id:?}: {hit:?}");
        click(app,hit.rect.center());
    };
    let configure=|app:&mut TimerApp,pos:Pos2|{
        let right=|pressed|Event::PointerButton{pos,button:PointerButton::Secondary,pressed,modifiers:Modifiers::NONE};
        frame(app,vec![Event::PointerMoved(pos),right(true)],Modifiers::NONE);
        frame(app,vec![right(false)],Modifiers::NONE);
        assert_eq!(app.wave.page,Some(Buttons));
        assert_eq!(app.wave.quick,None);
    };
    configure(&mut app,sound);
    click_widget(&mut app,Id::new("radio_keys_preset"));
    assert_eq!(storage::load_config().wave_layout.island_keys(),&RADIO_KEYS);
    app.wave_home(None);
    let all=action_buttons(slots[ACTIONS],&RADIO_KEYS);
    frame(&mut app,vec![],Modifiers::NONE);
    for (index,page) in [(2,Wifi),(3,Bt)]{
        let at=all[index].center();
        click(&mut app,at);
        assert_eq!(app.wave.quick,Some(Panel(page)));
        assert!(app.wave.task.is_none());
        click(&mut app,at);
        assert_eq!(app.wave.quick,None);
    }
    click(&mut app,all[4].center());assert_eq!(app.wave.page,Some(Timers));
    click(&mut app,all[4].center());assert_eq!(app.wave.page,None);
    configure(&mut app,all[0].center());
    click_widget(&mut app,Id::new(("choose_action",Audio as u8)));
    click_widget(&mut app,Id::new(("choose_action",History as u8)));
    assert_eq!(storage::load_config().wave_layout.island_keys(),&[Notes,Wifi,Bt,History]);
    click_widget(&mut app,Id::new("radio_keys_preset"));
    assert_eq!(storage::load_config().wave_layout.island_keys(),&RADIO_KEYS);
    click_widget(&mut app,Id::new("radio_keys_preset"));
    assert_eq!(storage::load_config().wave_layout.island_keys(),&BASIC_KEYS);
    app.wave_home(None);
    app.wave_go(Options);
    frame(&mut app,vec![],Modifiers::NONE);
    let stable=app.applied;
    for group in [1usize,2,0,2,1]{
        click_widget(&mut app,Id::new(("layout_option","",group)));
        assert_eq!(app.wave.option_group,group as u8);
        frame(&mut app,vec![],Modifiers::NONE);
        assert_eq!(app.applied,stable);
    }
    app.wave_home(None);
    let start=slots[TIME].right_center()-vec2(61.,0.);
    click(&mut app,start);assert_eq!(app.wave.quick,Some(Timer));
    click(&mut app,start);assert_eq!(app.wave.quick,None);
    let saved=app.anchor_px;
    drag(&mut app,start,start+vec2(-62.,0.),Modifiers::NONE);
    assert_eq!(app.anchor_px,saved);
    assert_eq!(app.wave.quick,None);
    drag(&mut app,slots[DATE].center(),slots[ACTIONS].center(),Modifiers::SHIFT);
    assert!(app.config.wave_layout.cover.unwrap().date_right);
    assert_eq!(app.wave.page,None);
    assert_eq!(app.anchor_px,saved);
    assert_eq!(storage::load_config().wave_layout.cover,app.config.wave_layout.cover);
    let grab=slots[TIME].left_center()+vec2(25.,0.);
    drag(&mut app,grab,grab+vec2(42.,30.),Modifiers::NONE);
    let pp=ctx.pixels_per_point();
    assert!((pp-1.25*app.config.wave_layout.scale).abs()<0.001);
    assert!(app.anchor_px.unwrap().distance(saved.unwrap()+vec2(42.,30.)*pp)<0.01);
    app.config.wave_layout.scale=0.75;
    ctx.set_zoom_factor(0.75);
    frame(&mut app,vec![],Modifiers::NONE);
    let at75=app.anchor_px.unwrap();
    drag(&mut app,grab,grab+vec2(-20.,12.),Modifiers::NONE);
    assert!((ctx.pixels_per_point()-0.9375).abs()<0.001);
    assert!(app.anchor_px.unwrap().distance(at75+vec2(-20.,12.)*0.9375)<0.01);
    assert_eq!(app.wave.page,None);
    app.config.music_enabled=true;
    app.config.wave_layout.cover=Some(CoverLayout{show_empty:true,..Default::default()});
    click(&mut app,slots[ART].center()-vec2(0.,20.));
    assert_eq!(app.wave.page,Some(Music));
    app.wave_home(None);
    frame(&mut app,vec![],Modifiers::NONE);
    let p=slots[DATE].center();
    frame(&mut app,vec![Event::PointerMoved(p),button(p,true,Modifiers::NONE)],Modifiers::NONE);
    app.wave.cover.grab.as_mut().unwrap().since=Instant::now()-Duration::from_millis(380);
    let dest=slots[TIME].center();
    frame(&mut app,vec![Event::PointerMoved(dest)],Modifiers::NONE);
    frame(&mut app,vec![button(dest,false,Modifiers::NONE)],Modifiers::NONE);
    assert!(app.config.wave_layout.cover.unwrap().timer_top);
    assert_eq!(app.wave.page,None);
    assert_eq!(storage::get_default_path(),root);
    app.wave.edge_fade=1.;
    app.wave.phase.running=true;
    app.config.wave_layout.player=false;
    frame(&mut app,vec![],Modifiers::NONE);
    assert_eq!(app.wave.edge_fade,0.);
    assert!(!app.wave.phase.running);
    // Наведение и повторный клик на динамике не должны переносить обложку.
    app.config.wave_layout.player=true;
    app.config.wave_layout.cover=None;
    app.config.music_sound_button=true;
    app.preview_cover_track();
    app.wave.cover.snap=None;
    let speaker=slots[ART].right_top()+vec2(-20.,16.);
    frame(&mut app,vec![Event::PointerMoved(speaker)],Modifiers::NONE);
    assert!(ctx.read_response(Id::new("cover_volume")).is_some());
    let home=app.anchor_px;
    click(&mut app,speaker);
    assert_eq!(app.wave.quick,Some(Panel(Audio)));
    click(&mut app,speaker);
    assert_eq!(app.wave.quick,None);
    assert_eq!(app.anchor_px,home);
    // Даже при выключенных уведомлениях отклик голоса не перетирает напоминание.
    let reminder=("Проверка".to_owned(),Some(777),Instant::now());
    app.wave.alert=Some(reminder.clone());
    let before=(app.state.history.len(),app.wave.events.len());
    app.receive_voice_event(&ctx,VoiceEvent::Listening(true));
    frame(&mut app,vec![],Modifiers::NONE);
    assert!(matches!(app.wave.jarvis.line,Some(JarvisLine::Listening)));
    assert!(ctx.read_response(Id::new("jarvis_label")).is_some());
    app.wave_voice_text(&ctx,"Джарвис, таймер на 10 минут");
    app.receive_voice_event(&ctx,VoiceEvent::Listening(false));
    frame(&mut app,vec![],Modifiers::NONE);
    assert!(matches!(app.wave.jarvis.line,Some(JarvisLine::Reply(_,true))));
    assert_eq!(app.state.active_timers.len(),1);
    assert!(app.state.active_timers[0].is_running());
    assert_eq!(app.wave.alert,Some(reminder.clone()));
    app.receive_voice_event(&ctx,VoiceEvent::Listening(true));
    assert!(app.voice_feedback.is_none());
    app.receive_voice_event(&ctx,VoiceEvent::Heard{text:"неизвестно".into(),command:None});
    app.receive_voice_event(&ctx,VoiceEvent::Listening(false));
    frame(&mut app,vec![],Modifiers::NONE);
    assert!(matches!(app.wave.jarvis.line,Some(JarvisLine::Reply(_,false))));
    app.voice_feedback.as_mut().unwrap().2=Instant::now()-VOICE_FEEDBACK_HOLD;
    app.expire_voice_feedback(&ctx);
    frame(&mut app,vec![],Modifiers::NONE);
    assert!(app.wave.jarvis.line.is_none());
    assert_eq!(app.wave.alert,Some(reminder));
    assert_eq!(before,(app.state.history.len(),app.wave.events.len()));
    assert!(!app.config.voice_enabled&&app.voice.is_none());
    app.wave.alert=None;

    // Действия над таймером не должны сбрасывать выбранную заметку.
    let note=app.add_note("Задачи к уроку".into(),vec![],None);
    app.open_note(note);
    app.wave_go(Notes);
    let timer=app.state.active_timers[0].id;
    click_widget(&mut app,Id::new("note_link"));
    assert_eq!(storage::load_config().wave_note_links.get(&timer),Some(&note));
    click_widget(&mut app,Id::new("note_play"));
    assert!(!app.state.active_timers[0].is_running());
    click_widget(&mut app,Id::new("note_play"));
    assert!(app.state.active_timers[0].is_running());
    click_widget(&mut app,Id::new("note_link"));
    assert!(!storage::load_config().wave_note_links.contains_key(&timer));
    click_widget(&mut app,Id::new("note_start"));
    let new_id=app.state.active_timers[0].id;
    assert_ne!(new_id,timer);
    assert_eq!(app.wave.note_choice,Some(new_id));
    assert_eq!(storage::load_config().wave_note_links.get(&new_id),Some(&note));
    assert!(!app.state.active_timers[0].is_running());
    assert_eq!(app.state.active_timers[0].time_left(),Duration::from_secs(app.config.quick_seconds[0]));
    click_widget(&mut app,Id::new("note_play"));
    assert!(app.state.active_timers[0].is_running());
    click_widget(&mut app,Id::new("note_reminders"));
    assert_eq!(app.wave.page,Some(Reminders));
    app.wave_back();
    assert_eq!(app.wave.page,Some(Notes));
    click_widget(&mut app,Id::new("note_done"));
    assert!(app.state.notes[0].done);
    click_widget(&mut app,Id::new("note_done"));
    assert!(!app.state.notes[0].done);
    app.wave_home(None);

    // Ручное создание оставляет полный интервал до явного нажатия «Пуск».
    app.wave_go(Timers);
    click_widget(&mut app,Id::new("add_timer"));
    let manual=app.state.active_timers[0].id;
    assert_eq!(app.wave.page,Some(Timers));
    let check_paused=|app:&TimerApp,seconds:u64|{
        let timer=&app.state.active_timers[0];
        assert!(!timer.is_running(),"Таймер запустился сразу после создания");
        assert_eq!(timer.time_left(),Duration::from_secs(seconds));
        let mut saved=storage::load_state(None).active_timers.remove(0);
        assert_eq!(saved.id,timer.id);
        saved.resume_after_load();
        assert!(!saved.is_running());
        assert_eq!(saved.time_left(),Duration::from_secs(seconds));
    };
    check_paused(&app,25*60);
    // Время теста идёт быстрее, чем анимация появления строки.
    app.row_born.remove(&manual);
    frame(&mut app,vec![],Modifiers::NONE);
    click_widget(&mut app,Id::new(("play",manual)));
    assert!(app.state.active_timers[0].is_running());
    click_widget(&mut app,Id::new(("play",manual)));
    assert!(!app.state.active_timers[0].is_running());
    click_widget(&mut app,Id::new(("preset",1usize)));
    check_paused(&app,app.config.quick_seconds[1]);
    click_widget(&mut app,Id::new("add_stopwatch"));
    check_paused(&app,0);
    app.wave_home(None);
    app.wave_toggle_quick(Timer);
    click_widget(&mut app,Id::new(("wave_quick_preset",2usize)));
    check_paused(&app,app.config.quick_seconds[2]);
    assert!(app.wave.quick.is_none());
    click_widget(&mut app,Id::new("cover_run"));
    assert!(app.state.active_timers[0].is_running());
    app.wave_home(None);

    // Обратный ход до появления содержимого и Escape после полного открытия.
    app.config.wave_layout.animate=true;
    app.wave.preview_radios();
    app.set_cover_keys(&RADIO_KEYS,&ctx);
    let wifi=action_buttons(slots[ACTIONS],&RADIO_KEYS)[2].center();
    let esc=Event::Key{key:egui::Key::Escape,physical_key:None,pressed:true,repeat:false,modifiers:Modifiers::NONE};
    frame(&mut app,vec![],Modifiers::NONE);
    let resting=app.applied;
    click(&mut app,wifi);
    for _ in 0..10{frame(&mut app,vec![],Modifiers::NONE);}
    let open_rect=app.applied;
    assert_eq!(app.wave.quick,Some(Panel(Wifi)));
    assert_eq!(open_rect,resting,"при открытии Wi-Fi меняется поверхность OpenGL");
    assert!(open_rect.is_some_and(|(_,_,_,_,right)|right>0.));
    click(&mut app,wifi);
    assert_eq!(app.wave.quick,None);
    for _ in 0..4{frame(&mut app,vec![],Modifiers::NONE);}
    click(&mut app,wifi);
    for _ in 0..50{
        frame(&mut app,vec![],Modifiers::NONE);
        assert_eq!(app.applied,open_rect);
        assert_eq!(app.anchor_px,home);
    }
    assert_eq!(app.wave.quick,Some(Panel(Wifi)));
    frame(&mut app,vec![esc],Modifiers::NONE);
    assert_eq!(app.wave.quick,None);
    for _ in 0..50{frame(&mut app,vec![],Modifiers::NONE);}
    assert_eq!(app.wave.quick_last,None);
    assert_eq!(app.anchor_px,home);
    assert_eq!(app.applied,resting,"при закрытии Wi-Fi меняется поверхность OpenGL");

    // Если Windows сообщает прежнее положение ещё несколько кадров, не переносить
    // остров второй раз внутри старого окна. Сценарий открытия влево и вверх.
    let pp=ctx.pixels_per_point();
    let anchor=pos2(860.,426.);
    app.anchor_px=Some(anchor);
    app.geometry_pending=None;
    app.drag_anchor_updated=false;
    app.config.wave_docked=false;
    let old=(anchor.to_vec2()/pp).to_pos2();
    let shift=vec2(318.,186.);
    let mut resize=|min:Pos2,padding:egui::Vec2|{
        let mut input=egui::RawInput::default();
        let viewport=input.viewports.get_mut(&egui::ViewportId::ROOT).unwrap();
        viewport.native_pixels_per_point=Some(1.25);
        viewport.outer_rect=Some(Rect::from_min_size(min,vec2(900.,620.)));
        let mut actual=egui::Vec2::ZERO;
        let mut out=ctx.run_ui(input,|ui|{
            actual=app.sync_geometry(ui.ctx(),MINI_BLOCK_H+padding.y,padding.y,padding.x,0.);
        });
        out.textures_delta.clear();
        let drift=(min+actual)*pp-anchor;
        assert!(drift.length()<0.5,"Скачок якоря при задержке Windows: {drift:?}");
    };
    for _ in 0..4{resize(old,shift);}
    resize(old-shift,shift);
    for _ in 0..4{resize(old-shift,egui::Vec2::ZERO);}
    resize(old,egui::Vec2::ZERO);
}

#[test]
fn island_keys_are_optional_unique_and_independent_of_old_layout(){
    let mut prefs:LayoutPrefs=serde_json::from_str(r#"{"quick":["Bt","Music","Wifi"]}"#).unwrap();
    assert_eq!(prefs.island_keys(),&BASIC_KEYS);
    let before=serde_json::to_value(&prefs).unwrap();
    assert!(!before.as_object().unwrap().contains_key("cover_keys"));
    assert!(!before.as_object().unwrap().contains_key("neutral_tiles"));
    prefs.set_island_keys(&[Bt,Wifi,Bt,Layout,Audio,Notes,History]);
    assert_eq!(prefs.island_keys(),&[Bt,Wifi,Audio,Notes]);
    let restored:LayoutPrefs=serde_json::from_str(&serde_json::to_string(&prefs).unwrap()).unwrap();
    assert_eq!(restored.quick,vec![Bt,Music,Wifi]);
    assert_eq!(restored.island_keys(),prefs.island_keys());
    prefs.set_island_keys(&BASIC_KEYS);
    assert_eq!(before,serde_json::to_value(&prefs).unwrap());
    prefs.cover_keys=Some(vec![Bt,Bt]);
    assert_eq!(prefs.island_keys(),&BASIC_KEYS);
}

#[test]
fn action_slots_fit_at_all_gaps_and_never_steal_drag(){
    let r=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    for gap in [4.,8.,12.,16.]{
        let actions=CoverLayout::default().slots(r,gap)[ACTIONS];
        for keys in [&BASIC_KEYS[..],&RADIO_KEYS[..],&[Bt][..],&[Notes,History,Music,Events][..]]{
            let buttons=action_buttons(actions,keys);
            assert_eq!(buttons.len(),keys.len()+1);
            for (i,b) in buttons.iter().enumerate(){
                assert!(b.width()>=24. && actions.contains_rect(*b));
                assert!(!buttons[..i].iter().any(|old|old.intersects(*b)));
                assert!(!cover_grabbable(ACTIONS,actions,b.center(),false,keys));
            }
        }
    }
}

#[test]
fn album_tint_resists_bright_outliers_and_transparency(){
    let mut image=[177,31,76,255].repeat(220);
    image.extend([255,251,0,255]);
    image.extend([0,255,255,0].repeat(300));
    let color=album_tint(&image).unwrap();
    assert!(color.r()>color.g()*3&&color.b()>color.g());
    assert_eq!(album_tint(&[235,231,240,255]),None);
    assert_eq!(album_tint(&[]),None);
}

#[test]
fn cover_beats_move_both_ways_and_rest_is_neutral(){
    let left=CoverLight{phase:0.,level:1.,beat:1.,sway:-1.,tint:Color32::RED,color_on:true,light:false};
    let right=CoverLight{sway:1.,..left};
    assert!(left.lateral() < -0.5 && right.lateral()>0.5);
    let quiet=CoverLight{beat:0.,sway:0.,..left};
    assert!(left.wash(0.13,0.2)>quiet.wash(0.13,0.2));
    let paused=CoverLight{level:0.,..quiet};
    assert_eq!(paused.lateral(),0.);
    assert_eq!(paused.wash(0.5,0.1),0.);
    for light in [true,false]{
        for x in 0..=50{
            let v=CoverLight{light,..right}.wash(x as f32/50.,0.);
            assert!((0.0..=if light{0.25}else{0.46}).contains(&v));
        }
    }
    assert!(scroll_content_width(376.,3.)+3.<=376.-7.);
}

#[test]
fn reset_cover_order_keeps_no_session_preference(){
    for show_empty in [true,false]{
        let arranged=CoverLayout{music_right:true,timer_top:true,date_right:true,show_empty};
        assert_eq!(arranged.original_order(),CoverLayout{show_empty,..Default::default()});
    }
}


// Волна должна продолжаться через границу цикла, в том числе у длинных треков.
#[test]
fn cover_phase_does_not_jump_on_wrap() {
    let mut phase=Phase::default();
    let mut prev=phase.advance(0.,true,1);
    let mut wrapped=false;
    for frame in 1..=9000 {
        let cur=phase.advance(frame as f64/120.,true,1);
        if cur<prev {
            wrapped=true;
            for x in 0..=50 {
                let v=x as f32/50.;
                let step=(cover_depth(v,cur,1.,1.)-cover_depth(v,prev,1.,1.)).abs();
                assert!(step<0.24,"скачок кромки {step} при переходе {prev} → {cur}");
            }
            break;
        }
        prev=cur;
    }
    assert!(wrapped);
}

#[test]
fn lower_bridge_lands_inside_both_rounded_tiles_on_either_side(){
    // На снимке пользователя обложка справа, таймер вверху, масштаб 75% при 125% DPI.
    let ctx=egui::Context::default();
    let area=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    for pp in [0.9375,0.6,1.125,1.875]{
        ctx.set_pixels_per_point(pp);
        for right in [true,false] {for timer_top in [true,false] {for date_right in [false,true] {for gap in [8.,4.,16.]{
            let slots=CoverLayout{music_right:right,timer_top,date_right,..Default::default()}.slots(area,gap);
            for (sway,level) in [(-1.,1.),(1.,1.),(0.,0.),(0.7,0.4)]{
                let light=CoverLight{level,phase:if sway<0.{2.48}else{0.827},beat:level,sway,tint:Color32::LIGHT_RED,light:false,color_on:true};
                let mut out=ctx.run_ui(egui::RawInput::default(),|ui|island_links(ui.painter(),slots,right,1.,light,true));
                out.textures_delta.clear();
                let mesh=out.shapes.iter().rev().find_map(|s|if let egui::Shape::Mesh(m)=&s.shape{Some(m)}else{None}).unwrap();
                assert!(mesh.is_valid());
                // Обе непрозрачные границы шейки должны заканчиваться под реальным силуэтом.
                let other=if !timer_top{TIME}else if date_right==right{DATE}else{ACTIONS};
                // Невидимый корень сам по себе не гарантирует плавного перехода.
                // По всей кромке, включая свечение, отступ дуги от касательной
                // должен оставаться меньше половины физического пикселя.
                let side=LinkEdge::side(slots[other],right,0.);
                let mut album=slots[ART].shrink(0.75/ctx.pixels_per_point());
                album.max.y-=cover_depth(0.,light.phase,light.beat,light.level);
                let art_edge=LinkEdge::side(album,!right,1.);
                for vertex in &mesh.vertices {
                    let y=vertex.pos.y;
                    let delta=side.inset(y).max(art_edge.inset(y))*ctx.pixels_per_point();
                    assert!(delta<0.5,
                        "стык вышел на дугу на {delta:.2} px, при {pp} px/pt, gap={gap}, sway={sway}, y={y:.2}");
                }
                for (i,tile) in [(0,if right{other}else{ART}),
                                 (mesh.vertices.len()-6,if right{ART}else{other})]{
                    let art=tile==ART;
                    let r=if art{slots[tile].shrink(0.75/ctx.pixels_per_point())}else{slots[tile]};
                    for index in [i+2,i+3]{
                        let p=mesh.vertices[index].pos;
                        let dx=(p.x-r.left()).min(r.right()-p.x);
                        let corner=22.-(484.-(22.-dx).max(0.).powi(2)).max(0.).sqrt();
                        let rise=if art{cover_depth(0.,light.phase,light.beat,light.level)}else{0.};
                        assert!(dx>=-0.01 && p.y<=r.bottom()-corner-rise+0.01 &&
                            p.y>=r.top()+if art{0.}else{corner}-0.01,
                            "выход за стык при {pp} px/pt, справа={right}, таймер сверху={timer_top}, gap={gap}, sway={sway}, плитка={tile}, точка={p:?}, предел={}",r.bottom()-corner-rise);
                    }
                }
            }
        }}}}
    }
}

#[test]
fn floating_links_keep_their_bridges_without_a_top_strip(){
    let ctx=egui::Context::default();
    let area=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    let light=CoverLight{level:1.,phase:1.,beat:0.65,sway:0.5,tint:Color32::WHITE,light:false,color_on:true};
    for right in [true,false] { for timer_top in [true,false] { for date_right in [true,false] {
        let slots=CoverLayout{music_right:right,timer_top,date_right,..Default::default()}.slots(area,8.);
        for art in [true,false] { for dock in [0.,0.5,1.] {
            let mut out=ctx.run_ui(egui::RawInput::default(),|ui|island_links(ui.painter(),slots,right,dock,light,art));
            out.textures_delta.clear();
            let links=out.shapes.iter().filter(|s|matches!(s.shape,egui::Shape::Mesh(_))).count();
            assert_eq!(links,if art{5}else{3});
            assert_eq!(out.shapes.iter().any(|s|matches!(s.shape,egui::Shape::Rect(_))),dock>0.);
        }}
    }}}
}

#[test]
fn panel_connections_start_at_a_visible_tile_in_all_directions(){
    let area=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    let ctx=egui::Context::default();
    for right in [true,false]{for top in [true,false]{for date in [true,false]{for art in [true,false]{
        let slots=CoverLayout{music_right:right,timer_top:top,date_right:date,..Default::default()}.slots(area,8.);
        let face=visible_face(slots,art);
        for axis in [vec2(1.,0.),vec2(-1.,0.),vec2(0.,1.),vec2(0.,-1.)]{
            let quick=axis.x!=0.;
            let size=if quick{vec2(320.,310.)}else{vec2(404.,450.)};
            let mut center=face.center()+axis*((face.size()+size)*0.5+vec2(8.,8.));
            if quick{center.y=face.top()+8.+size.y*0.5;}
            let full=Rect::from_center_size(center,size);
            for focus in [slots[TIME].center(),slots[ACTIONS].center(),slots[DATE].center(),slots[ART].center()]{
                let link=panel_attachment(slots,art,full,focus);
                assert_eq!(axis,link.axis);
                assert!(!link.music||art);
                assert!(link.tile.contains(link.point));
                let pivot=crate::reveal::Origin::attached(link.point,link.axis);
                let mut last=vec2(0.,0.);
                for phase in [0.,0.07,0.18,0.32,0.39,0.46,0.64,0.87,1.]{
                    let shell=crate::reveal::Reveal::at(full,pivot,phase).shell;
                    assert!(shell.width()>=last.x-0.01&&shell.height()>=last.y-0.01);
                    assert!(face.union(full).expand(1.).contains_rect(shell));
                    if phase==0.{assert!(link.tile.contains_rect(shell));}
                    if phase==1.{assert_eq!(shell,full);}
                    last=shell.size();
                }
            }
            let link=panel_attachment(slots,art,full,slots[ACTIONS].center());
            let mut out=ctx.run_ui(egui::RawInput::default(),|ui|{
                link.draw(ui.painter(),full,1.,CoverLight{level:0.9,phase:0.75,beat:0.8,sway:0.5,
                    tint:Color32::LIGHT_RED,light:false,color_on:true});
            });
            out.textures_delta.clear();
            let mesh=out.shapes.iter().find_map(|s|if let egui::Shape::Mesh(m)=&s.shape{Some(m)}else{None}).expect("Панель без перемычки");
            assert!(mesh.is_valid());
            assert!(mesh.vertices.iter().filter(|v|v.color.a()>127).any(|v|!face.contains(v.pos)&&!full.contains(v.pos)));
        }
    }}}}
}

#[test]
fn changing_page_height_reserves_space_once_and_can_reverse(){
    let short=Rect::from_min_size(pos2(10.,144.),vec2(404.,278.));
    let tall=Rect::from_min_size(pos2(10.,144.),vec2(404.,595.));
    let mut state=None;
    let mut step=|target,time|PanelResize::update(&mut state,target,false,time,true);
    assert_eq!(step(short,0.),(short,short));
    assert_eq!(step(tall,1.),(short,tall));
    let half=step(tall,1.125);
    assert!(half.0.height()>short.height()&&half.0.height()<tall.height());
    assert_eq!(half.1,tall);
    assert_eq!(step(short,1.125).0,half.0);
    assert_eq!(step(short,1.50),(short,short));
    assert_eq!(step(tall,3.),(short,tall));
    assert_eq!(step(tall,3.3),(tall,tall));
    assert_eq!(step(short,4.),(tall,tall));
    assert_eq!(step(short,4.2).1,tall);
    assert_eq!(step(short,4.3),(short,short));
    assert_eq!(PanelResize::update(&mut state,tall,false,4.4,false),(tall,tall));
    assert!(QUICK_OPEN>0.38&&QUICK_OPEN<PAGE_OPEN&&PAGE_OPEN<t::ANIM_MENU_OPEN);
}

#[test]
fn jarvis_respects_panels_alerts_and_work_area(){
    let face=Rect::from_min_size(pos2(10.,0.),vec2(404.,136.));
    let below=Rect::from_min_size(pos2(10.,144.),vec2(404.,595.));
    let alert=Rect::from_min_size(pos2(50.,144.),vec2(318.,50.));
    let quick=Rect::from_min_size(pos2(422.,8.),vec2(320.,310.));
    for work in [Rect::from_min_max(pos2(-700.,0.),pos2(1080.,800.)),Rect::from_min_max(pos2(-400.,-900.),pos2(425.,145.))]{
        for neighbor in [below,alert,quick]{
            let at=jarvis_bounds(work,face,&[neighbor],8.).unwrap();
            assert!(work.contains_rect(at)&&!face.intersects(at)&&!neighbor.intersects(at));
        }
    }
    assert!(jarvis_bounds(face,face,&[],8.).is_none());
}


#[test]
fn one_surface_fits_every_page_flyout_and_hidden_cover() {
    let base=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    for size in [vec2(2048.,1088.), vec2(1376.,800.), vec2(915.,620.), vec2(750.,510.)] {
        for x in [0.,0.17,0.5,0.87,1.] {
            for y in [0.,0.15,0.33,0.45,0.52,0.73,0.91,1.] {
                let work=Rect::from_min_size(
                    pos2(-x*(size.x-base.width()),-y*(size.y-base.height())),size);
                for gap in [4.,8.,16.] {
                    let fixed=panel_envelope(work,base,gap);
                    let check=|panel:Rect| {
                        assert!(fixed.expand(0.01).contains_rect(panel),
                            "изменится поверхность при открытии {panel:?}, резерв {fixed:?}, экран {work:?}");
                        assert!(work.expand(0.01).contains_rect(panel),
                            "панель за краем: {panel:?}, экран {work:?}, gap={gap}");
                    };
                    check(base);
                    for h in [49.,235.,278.,306.,318.,367.,385.,408.,410.,430.,450.,469.,480.,492.,520.,525.,554.,595.] {
                        check(deck_bounds(work,h));
                    }
                    for music_right in [false,true] {
                        let slots=CoverLayout{music_right,..Default::default()}.slots(base,gap);
                        for art in [false,true] {
                            let face=visible_face(slots,art);
                            for h in [223.,248.,250.,310.,384.] {
                                check(flyout_bounds(work,face,h,gap));
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn lower_bridge_moves_inside_the_shared_side_without_flattening() {
    let pixel=1./0.9375;
    let base=Rect::from_min_size(Pos2::ZERO,vec2(t::WINDOW_W,MINI_BLOCK_H));
    let slots=CoverLayout{music_right:true,timer_top:true,..Default::default()}.slots(base,8.);
    let side=LinkEdge::side(slots[ACTIONS],true,0.);
    let mut previous=None;
    let mut travel=egui::Rangef::NOTHING;
    for frame in 0..=240 {
        let phase=frame as f32 * std::f32::consts::TAU/240.;
        let light=CoverLight{level:1.,phase,beat:1.,sway:phase.sin(),tint:Color32::WHITE,light:false,color_on:true};
        let mut art=slots[ART].shrink(0.75*pixel);
        art.max.y-=cover_depth(0.,phase,light.beat,light.level);
        let edge=LinkEdge::side(art,false,1.);
        let span=LinkSpan::lower(side,edge,pixel,light);
        let reversed=LinkSpan::lower(edge,side,pixel,light);
        assert_eq!(span.center,reversed.center);
        assert!(span.high-span.center>=5. && span.center-span.low>=5.);
        if let Some(y)=previous {
            let step:f32=span.center-y;
            assert!(step.abs()<0.18,"скачок шейки {step}");
        }
        travel.min=travel.min.min(span.center);
        travel.max=travel.max.max(span.center);
        previous=Some(span.center);
    }
    assert!(travel.span()/pixel>3.5,"перемычка перестала ходить в такт");
}

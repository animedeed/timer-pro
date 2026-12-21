
use super::*;
use serde::{Deserialize,Serialize};
use std::sync::mpsc::{channel,Receiver};

#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash,Serialize,Deserialize)]
pub(crate) enum Page { Timers, History, Notes, Music, Audio, Wifi, Bt, Options, System, Links, Layout, Events, Voice, Keys, Reminders, Buttons }
use Page::*;
impl Page {
    fn title(self)->&'static str { match self {Timers=>"Таймеры",History=>"История",Notes=>"Заметки",Music=>"Плеер",Audio=>"Звук",Wifi=>"Wi-Fi",Bt=>"Bluetooth",Options=>"Опции",System=>"Система",Links=>"Сеть и устройства",Layout=>"Настроить остров",Events=>"События",Voice=>"Джарвис",Keys=>"Горячие клавиши",Reminders=>"Напоминания",Buttons=>"Быстрые кнопки"} }
    fn icon(self)->&'static str {match self {Timers=>ph::TIMER,History=>ph::CALENDAR,Notes=>ph::NOTEPAD,Music=>ph::MUSIC_NOTE,Audio=>ph::SPEAKER_HIGH,Wifi=>ph::WIFI_HIGH,Bt=>ph::BLUETOOTH,Options=>ph::SLIDERS_HORIZONTAL,System=>ph::GRID_FOUR,Links=>ph::WIFI_HIGH,Layout=>ph::GEAR,Events=>ph::BELL,Voice=>ph::MICROPHONE,Keys=>ph::KEYBOARD,Reminders=>ph::BELL,Buttons=>ph::GRID_FOUR}}
}
#[derive(Clone,Copy,Default,PartialEq,Serialize,Deserialize)]
pub(crate) enum Expand { #[default] Home, Notes, Timers, Music, Audio }
#[cfg(test)]
impl Expand {
    pub(super) fn page(self)->Option<Page>{match self{Self::Home=>None,Self::Notes=>Some(Notes),Self::Timers=>Some(Timers),Self::Music=>Some(Music),Self::Audio=>Some(Audio)}}
}
const SHORTCUTS:[Page;6]=[Notes,History,Audio,Wifi,Bt,Music];
#[derive(Clone,Debug,Default)]
struct RadioInfo { on:Option<bool>, names:Vec<String>, message:String, can_toggle:bool, connected:Option<String>, devices:Vec<BlueDevice> }
#[derive(Clone,Debug,PartialEq,Eq)]
struct BlueDevice {id:String,name:String,paired:bool,connected:bool}
#[derive(Clone,Serialize,Deserialize)]
#[serde(default)]
pub(crate) struct LayoutPrefs {
    #[serde(skip_serializing_if="Option::is_none")]
    pub cover:Option<CoverLayout>,
    #[serde(skip_serializing_if="Option::is_none")]
    pub cover_keys:Option<Vec<Page>>,
    #[serde(skip_serializing_if="std::ops::Not::not")]
    pub neutral_tiles:bool,
    pub scale:f32,pub scale_revision:u8,pub note_preview:bool,pub detached_shelf:bool,pub shelf_above:bool,pub mini_layout:u8,pub mini_order:Option<[MiniTile;3]>,pub wave_speed:u8,pub expand:Expand,
    quick:Vec<Page>,rail:u8,notes:u8,pub player:bool,pub animate:bool,
}
impl Default for LayoutPrefs{
    fn default()->Self { Self{cover:None,cover_keys:None,neutral_tiles:false,scale:0.90,scale_revision:0,note_preview:false,detached_shelf:true,shelf_above:false,mini_layout:0,mini_order:None,wave_speed:1,expand:Expand::Home,quick:SHORTCUTS[..5].to_vec(),rail:0,notes:0,player:true,animate:true} }
}
#[derive(Default)]
pub(super) struct Phase { t:Option<f64>,phase:f32,running:bool }
impl Phase {
    pub(super) fn advance(&mut self, now:f64,running:bool,speed:u8)->f32{
        if let Some(last)=self.t.replace(now) {if self.running && running {
            // Общий период для кромки, свечения и перемычек. Частоты кратны 0,1.
            let step=(now-last).clamp(0.0,0.12) as f32 * [0.55,1.0,1.55][speed.min(2) as usize];
            self.phase=(self.phase+step) % (std::f32::consts::TAU*10.);
        }}
        self.running=running; self.phase
    }
}
#[derive(Default)]
pub(super) struct Progress { key:(String,String,String),position:Option<f32>,raw_paused:Option<f32>,playing:bool }
impl Progress {
    pub(super) fn update(&mut self,s:&Snapshot,seeking:bool)->Option<f32>{
        let key=(s.source_id.clone(),s.title.clone(),s.artist.clone());
        let pos=s.progress;
        if self.key!=key || seeking || s.playing || (!self.playing && pos!=self.raw_paused) {self.position=pos;}
        self.key=key;
        if !s.playing {self.raw_paused=pos;}
        self.playing=s.playing;
        self.position
    }
}
#[derive(Default)]
pub(super) struct WaveUi {
    deck_motion:crate::reveal::Motion,last_deck:Option<(Page,Rect)>,cover:CoverUi,pub(super) option_group:u8,pub(super) window_options:bool,pub(super) test_pulse:Option<Duration>,pub(super) test_open:Option<f32>,#[cfg(test)] pub(super) tools_drag:Option<(f32,f32)>, #[cfg(test)] pub(super) tools_snap:Option<(f32,Instant)>,
    pub(super) page:Option<Page>,trail:Vec<Page>, pub phase:Phase,pub progress:Progress, pub(super) edge_fade:f32,
    pub(super) quick:Option<Quick>, suppress_nav_release:Option<Page>, quick_hits:HashMap<Page,Rect>, quick_ctx:Option<egui::Context>, pub(super) quick_last:Option<Quick>, pub(super) quick_motion:crate::reveal::Motion, pub(super) radio_flags:HashMap<Page,bool>, pub(super) radio_probe:Option<(Instant,Receiver<(Option<bool>,Option<bool>)>)>, pub(super) radio_checked:Option<Instant>, pub(super) alert:Option<(String,Option<u64>,Instant)>, zoom_preview:Option<f32>, note_choice:Option<u64>, reminder_note:Option<u64>, reminder_when:String, reminder_message:String, reminder_rule:Option<Repeat>, reminder_edit:Option<usize>, reminder_hint:String, sheet_since:Option<Instant>, pub(super) mini_until:Option<Instant>, #[cfg(test)] mini_focus:bool, quick_title:String,quick_note:String,command:String,
    jarvis:JarvisToast, events:Vec<(String,Option<u64>,String)>, last_note:Option<u64>,
    radio:HashMap<Page,RadioInfo>, wifi_selected:Option<String>, wifi_password:String, bt_selected:Option<BlueDevice>,task:Option<(Page,Receiver<RadioInfo>)>,
}
impl WaveUi {
    pub(super) fn panels_settled(&self)->bool {
        self.deck_motion.at_target(self.page.is_some()) && self.quick_motion.at_target(self.quick.is_some())
    }
    pub(super) fn preview_radios(&mut self){
        for (page,on) in [(Wifi,true),(Bt,false)]{
            self.radio_flags.insert(page,on);
            self.radio.insert(page,RadioInfo{on:Some(on),message:"Тестовый профиль".into(),..Default::default()});
        }
    }
    pub(super) fn cover_edit_for_preview(&mut self,active:bool){self.cover.editing=active;}
}
fn icon_button(ui:&mut Ui,glyph:&str,label:&str)->Response {
    let resp=ui.add_sized([34.,30.],egui::Button::new(egui::RichText::new(glyph).font(t::icon(16.,false))).frame(false));
    resp.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,label));
    resp.on_hover_text(label)
}
fn row(ui:&mut Ui,label:&str)->Response {
    let (r,response)=ui.allocate_exact_size(vec2(ui.available_width().max(40.),36.),Sense::click());
    let accent=if response.hovered(){t::TEXT_PRIMARY()}else{t::TEXT_SECONDARY()};
    if response.hovered(){ui.ctx().set_cursor_icon(CursorIcon::PointingHand);}
    let hovered=ui.ctx().animate_bool(response.id.with("row"),response.hovered());
    ui.painter().rect_filled(r,13,t::tint(t::SURFACE_3(),(hovered*210.) as u8));
    let name=label.trim_end_matches(['›','↗']).trim_end();
    kit::text_trunc(ui,pos2(r.left()+10.,r.center().y),Align2::LEFT_CENTER,name,t::regular(13.),t::TEXT_PRIMARY(),r.width()-37.);
    if label.ends_with('›')||label.ends_with('↗'){
        let r=Rect::from_center_size(pos2(r.right()-13.,r.center().y),vec2(16.,16.));
        static_icon(ui,r,if label.ends_with('›'){ph::CARET_RIGHT}else{ph::ARROW_UP_RIGHT},13.,false,accent);
    }
    response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,name));
    response
}
fn wave_switch(ui:&mut Ui,label:&str,value:&mut bool,enabled:bool,accent:Color32)->bool{
    let (rect,res)=ui.allocate_exact_size(vec2(ui.available_width().max(42.),32.),Sense::hover());
    kit::toggle_row(ui,rect,res.id.with("switch"),label,6.,value,accent,enabled)
}
impl TimerApp {
    pub(super) fn wave_go(&mut self,page:Page){
        self.wave.quick=None;
        #[cfg(windows)] if let Some(ctx)=&self.wave.quick_ctx{quick_input::arm(None,ctx);}
        if self.wave.page==Some(page){return;}
        self.wave.sheet_since=Some(Instant::now());
        if let Some(current)=self.wave.page.replace(page){self.wave.trail.push(current);}
        self.wave_apply_page();
    }
    fn wave_apply_page(&mut self){
        if self.wave.page!=Some(Layout){self.wave.zoom_preview=None;}
        if self.wave.page!=Some(Wifi)&&self.wave.page!=Some(Links){self.wave.wifi_password.clear();}
        self.cancel_hotkey_edit();self.accent_picker_open=false;
        self.menu_open=self.wave.page.is_some_and(|p|p!=Notes);
        self.notes_open=self.wave.page==Some(Notes);
        if !self.notes_open{self.folder_edit=None;}
        self.tab=match self.wave.page{Some(Timers)=>Tab::Timers,Some(History)=>Tab::Calendar,Some(Keys|System|Voice)=>Tab::System,_=>Tab::Settings};
        if self.wave.page==Some(Audio){self.sound.show(false);}else if self.sound.is_open(){
            let mut ignored=false;self.sound.close(&mut ignored);
        }
    }
    pub(super) fn wave_home(&mut self,_mini:Option<bool>){
        self.wave.page=None;self.wave.quick=None;self.wave.trail.clear();self.wave_apply_page();
        #[cfg(windows)] if let Some(ctx)=&self.wave.quick_ctx{quick_input::arm(None,ctx);}
    }
    pub(super) fn wave_back(&mut self){
        self.wave.page=self.wave.trail.pop();self.wave.sheet_since=Some(Instant::now());self.wave_apply_page();
    }
    fn wave_scroll(&mut self,ui:&mut Ui,area:Rect,accent:Color32,page:Page){
        egui::ScrollArea::vertical().id_salt(("wave_body",page as u8)).auto_shrink([false,false]).max_height(area.height()).show(ui,|ui|{
            // У плавающей полосы свой отступ даже при наведении.
            ui.set_width(scroll_content_width(ui.available_width(),ui.spacing().scroll.bar_width));
            match page {
                Music=>self.wave_player(ui,accent),
                Options=>self.draw_options_content(ui,ui.available_rect_before_wrap(),accent),
                System=>self.wave_system(ui),
                Layout=>self.wave_layout(ui),
                Buttons=>self.wave_buttons(ui,accent),
                Links=>{self.wave_radio_body(ui,Wifi);ui.separator();self.wave_radio_body(ui,Bt);if row(ui,"Звук  ›").clicked(){self.wave_go(Audio);}},
                Wifi|Bt=>self.wave_radio_body(ui,page),
                Events=>self.wave_events(ui),
                Reminders=>self.wave_reminders(ui),
                Voice=>self.wave_voice(ui,accent),
                Keys=>self.wave_keys(ui,accent),
                _=>{}
            }
        });
    }
}

include!("wave_controls.rs");
include!("wave_buttons.rs");
include!("wave_mini_blocks.rs");
include!("wave_cover.rs");
include!("wave_panels.rs");
include!("wave_deck.rs");
include!("wave_pages.rs");
include!("wave_jarvis.rs");
include!("wave_wireless.rs");
#[cfg(test)]
include!("wave_qa_tests.rs");

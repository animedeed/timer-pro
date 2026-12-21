
#[derive(Clone)]
enum RadioAction { Read,Toggle(bool),Connect(String,String),Pair(String) }
impl TimerApp{
    fn wave_radio_request(&mut self,ctx:&egui::Context,p:Page,a:RadioAction){
        if self.wave_preview.is_some(){return;}
        let (tx,rx)=channel();let ctx=ctx.clone();self.wave.task=Some((p,rx));
        std::thread::spawn(move||{let _=tx.send(native_radio(p,a));ctx.request_repaint();});
    }
    pub(super) fn wave_radio_poll(&mut self,ctx:&egui::Context){
        if let Some((p,rx))=&self.wave.task{
            match rx.try_recv(){
                Ok(info)=>{if let Some(on)=info.on{self.wave.radio_flags.insert(*p,on);}self.wave.radio.insert(*p,info);self.wave.task=None;ctx.request_repaint();}
                Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.wave.task=None;}
                _=>{}
            }
        }
    }
    pub(super) fn wave_radio_status(&mut self,ctx:&egui::Context){
        if self.wave_preview.is_some(){return;}
        if let Some((at,rx))=&self.wave.radio_probe{
            match rx.try_recv(){
                Ok((wifi,bt))=>{for (key,on) in [(Wifi,wifi),(Bt,bt)]{if let Some(on)=on{self.wave.radio_flags.insert(key,on);}}self.wave.radio_probe=None;ctx.request_repaint();}
                Err(std::sync::mpsc::TryRecvError::Disconnected)=>self.wave.radio_probe=None,
                Err(_) if at.elapsed()>Duration::from_secs(8)=>self.wave.radio_probe=None,
                _=>{}
            }
        }
        if self.wave.radio_probe.is_none()&&self.wave.radio_checked.is_none_or(|at|at.elapsed()>Duration::from_secs(12)){
            let now=Instant::now();let(tx,rx)=channel();let ctx=ctx.clone();
            self.wave.radio_checked=Some(now);self.wave.radio_probe=Some((now,rx));
            std::thread::spawn(move||{let _=tx.send(native_radio_flags());ctx.request_repaint();});
        }
    }
    fn wave_radio_body(&mut self,ui:&mut Ui,p:Page){
        let busy=self.wave.task.is_some();
        let data=self.wave.radio.get(&p).cloned();
        if data.is_none()&&!busy {self.wave_radio_request(ui.ctx(),p,RadioAction::Read);}
        let data=data.unwrap_or_default();
        let uri=if p==Wifi{"ms-settings:network-wifi"}else{"ms-settings:bluetooth"};
        if let Some(mut on)=data.on{
            if wave_switch(ui,if on{if p==Wifi{"Wi-Fi включён"}else{"Bluetooth включён"}}else{if p==Wifi{"Wi-Fi выключен"}else{"Bluetooth выключен"}},&mut on,!busy&&data.can_toggle,accent_of(&self.config)){
                self.wave_radio_request(ui.ctx(),p,RadioAction::Toggle(on));
            }
        }
        let status=if busy{"Читаю устройства…"}else if data.on.is_none(){"Статус радио недоступен"}else{"Обновить список"};
        if ui.add_enabled(!busy,egui::Button::new(status).corner_radius(10)).clicked(){self.wave_radio_request(ui.ctx(),p,RadioAction::Read);}
        if !data.message.is_empty(){ui.label(&data.message);}
        ui.separator();
        if p==Wifi{
            if let Some(ssid)=&data.connected{ui.label(format!("Подключено: {ssid}"));}
            if !data.names.is_empty(){ui.label("Доступные сети");}
            for name in data.names.iter().take(24){
                let here=data.connected.as_ref()==Some(name);
                let label=format!("{}{}  ›",if here{"✓  "}else{""},name);
                if ui.add_enabled_ui(!busy,|ui|row(ui,&label)).inner.clicked(){
                    self.wave.wifi_password.clear();
                    self.wave.wifi_selected=Some(name.clone());
                }
                if !here && self.wave.wifi_selected.as_ref()==Some(name){
                    ui.add(egui::TextEdit::singleline(&mut self.wave.wifi_password).password(true).hint_text("Пароль, если у Windows он не сохранён").char_limit(64).desired_width(f32::INFINITY));
                    if ui.add_enabled(!busy,egui::Button::new("Подключиться").corner_radius(12)).clicked(){
                        let secret=std::mem::take(&mut self.wave.wifi_password);
                        self.wave_radio_request(ui.ctx(),p,RadioAction::Connect(name.clone(),secret));
                    }
                }
            }
        }else{
            for dev in &data.devices {
                let badge=if dev.connected{"Подключено"}else if dev.paired{"Сопряжено"}else{"Доступно"};
                if ui.add_enabled_ui(!busy,|ui|row(ui,&format!("{} · {badge}  ›",dev.name))).inner.clicked(){
                    self.wave.bt_selected=Some(dev.clone());
                }
                if self.wave.bt_selected.as_ref().is_some_and(|s|s.id==dev.id){
                    if !dev.paired{
                        if ui.add_enabled(!busy,egui::Button::new("Сопрячь устройство").corner_radius(12)).clicked(){
                            self.wave_radio_request(ui.ctx(),p,RadioAction::Pair(dev.id.clone()));
                        }
                    }else{
                        if row(ui,"Выбрать как устройство звука  ›").clicked(){self.wave_go(Audio);}
                        ui.label(if dev.connected{"Устройство уже подключено."}else{"Включи устройство. Для ручного подключения открой Bluetooth Windows."});
                    }
                }
            }
        }
        if p==Bt&&row(ui,"Устройства звука  ›").clicked(){self.wave_go(Audio);}
        if row(ui,"Открыть параметры Windows  ↗").clicked(){wave_settings(uri);}
    }
}
#[cfg(windows)]
fn native_radio_flags()->(Option<bool>,Option<bool>){
    use windows::Devices::Radios::{Radio,RadioKind,RadioState};
    use windows::Win32::System::Com::{CoInitializeEx,CoUninitialize,COINIT_MULTITHREADED};
    let init=unsafe{CoInitializeEx(None,COINIT_MULTITHREADED).is_ok()};
    let (mut wifi,mut bt)=(None,None);
    if let Ok(radios)=Radio::GetRadiosAsync().and_then(|op|op.join()){
        for radio in radios {
            let on=match radio.State().ok(){Some(s) if s==RadioState::On=>Some(true),Some(s) if s==RadioState::Off||s==RadioState::Disabled=>Some(false),_=>None};
            match radio.Kind().ok(){Some(k) if k==RadioKind::WiFi=>wifi=on,Some(k) if k==RadioKind::Bluetooth=>bt=on,_=>{}}
        }
    }
    if init{unsafe{CoUninitialize();}}
    (wifi,bt)
}
#[cfg(not(windows))]
fn native_radio_flags()->(Option<bool>,Option<bool>){(None,None)}
#[cfg(not(windows))]
fn native_radio(_:Page,_:RadioAction)->RadioInfo{RadioInfo{message:"Доступно только на Windows".into(),..Default::default()}}
#[cfg(windows)]
fn native_radio(p:Page,action:RadioAction)->RadioInfo{
    use windows::Devices::{Bluetooth::{BluetoothDevice,BluetoothLEDevice,BluetoothConnectionStatus},Enumeration::{DeviceInformation,DevicePairingResultStatus},Radios::{Radio,RadioAccessStatus,RadioKind,RadioState},WiFi::{WiFiAdapter,WiFiConnectionStatus,WiFiReconnectionKind}};
    use windows::Networking::Connectivity::NetworkInformation;
    use windows::{core::HSTRING,Security::Credentials::PasswordCredential};
    use windows::Win32::System::Com::{CoInitializeEx,CoUninitialize,COINIT_MULTITHREADED};
    let init=unsafe{CoInitializeEx(None,COINIT_MULTITHREADED).is_ok()};
    let wifi=p==Wifi;
    let mut result=RadioInfo::default();
    let radio=Radio::GetRadiosAsync().and_then(|op|op.join()).ok().and_then(|rs|rs.into_iter().find(|r|r.Kind().ok()==Some(if wifi{RadioKind::WiFi}else{RadioKind::Bluetooth})));
    if let Some(r)=&radio{
        result.can_toggle=true;
        if let RadioAction::Toggle(on)=action{
            let flag=if on{RadioState::On}else{RadioState::Off};
            let allowed=Radio::RequestAccessAsync().and_then(|op|op.join()).is_ok_and(|v|v==RadioAccessStatus::Allowed);
            if !allowed||!r.SetStateAsync(flag).and_then(|op|op.join()).is_ok_and(|v|v==RadioAccessStatus::Allowed){
                result.message="Windows не дала изменить переключатель. Открой параметры Windows.".into();
            }
        }
        result.on=r.State().ok().and_then(|s|if s==RadioState::On{Some(true)}else if s==RadioState::Off||s==RadioState::Disabled{Some(false)}else{None});
    }
    if result.on!=Some(false) && wifi {
        let adapters=WiFiAdapter::FindAllAdaptersAsync().and_then(|op|op.join());
        if let Ok(adapters)=adapters{
            let mut tried=false;
            for a in adapters {
                let _=a.ScanAsync().and_then(|op|op.join());
                if let Ok(networks)=a.NetworkReport().and_then(|v|v.AvailableNetworks()){
                    for network in networks {
                        let Ok(ssid)=network.Ssid() else{continue;};
                        let name=ssid.to_string();
                        if name.is_empty(){continue;}
                        if let RadioAction::Connect(ref wanted,ref secret)=action {
                            if !tried&&wanted==&name {
                                tried=true;
                                let connection=if secret.is_empty(){a.ConnectAsync(&network,WiFiReconnectionKind::Automatic)}
                                    else{PasswordCredential::CreatePasswordCredential(&ssid,&HSTRING::new(),&HSTRING::from(secret.as_str()))
                                        .and_then(|cred|a.ConnectWithPasswordCredentialAsync(&network,WiFiReconnectionKind::Automatic,&cred))};
                                result.message=match connection.and_then(|op|op.join()).and_then(|r|r.ConnectionStatus()){
                                    Ok(s) if s==WiFiConnectionStatus::Success=>"Подключение установлено.".into(),
                                    _=>"Не удалось подключиться. Проверь пароль или открой параметры Windows.".into()
                                };
                            }
                        }
                        if !result.names.contains(&name){result.names.push(name);}
                    }
                }
            }
        }
        if let Ok(ssid)=NetworkInformation::GetInternetConnectionProfile().and_then(|p|p.WlanConnectionProfileDetails()).and_then(|d|d.GetConnectedSsid()){
            result.connected=Some(ssid.to_string());
        }
        if result.message.is_empty() && result.names.is_empty(){result.message="Windows не вернула список сетей. Он доступен в параметрах системы.".into();}
    }
    if !wifi && result.on!=Some(false) {
        if let RadioAction::Pair(id)=&action{
            let reply=DeviceInformation::CreateFromIdAsync(&HSTRING::from(id.as_str())).and_then(|op|op.join())
                .and_then(|d|d.Pairing()).and_then(|p|p.PairAsync()).and_then(|op|op.join()).and_then(|r|r.Status());
            result.message=match reply{
                Ok(s) if s==DevicePairingResultStatus::Paired||s==DevicePairingResultStatus::AlreadyPaired=>"Устройство сопряжено.".into(),
                _=>"Windows не смогла завершить сопряжение. Проверь режим сопряжения и попробуй через параметры Windows.".into(),
            };
        }
        let mut connected=std::collections::HashSet::new();
        for sel in [BluetoothDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected),BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(BluetoothConnectionStatus::Connected)].into_iter().flatten(){
            if let Ok(list)=DeviceInformation::FindAllAsyncAqsFilter(&sel).and_then(|op|op.join()){
                connected.extend(list.into_iter().filter_map(|d|d.Id().ok()).map(|id|id.to_string()));
            }
        }
        for paired in [true,false]{
            for sel in [BluetoothDevice::GetDeviceSelectorFromPairingState(paired),BluetoothLEDevice::GetDeviceSelectorFromPairingState(paired)].into_iter().flatten(){
                if let Ok(list)=DeviceInformation::FindAllAsyncAqsFilter(&sel).and_then(|op|op.join()){
                    for d in list{
                        let (Ok(id),Ok(name))=(d.Id(),d.Name()) else{continue;};
                        if name.is_empty() || (!paired&&!d.Pairing().and_then(|p|p.CanPair()).unwrap_or_default()){continue;}
                        let (id,name)=(id.to_string(),name.to_string());
                        if result.devices.iter().any(|d|d.id==id){continue;}
                        let connected=connected.contains(&id);
                        result.devices.push(BlueDevice{id,name,paired,connected});
                    }
                }
            }
        }
        result.devices.sort_by_key(|d|(!d.connected,!d.paired,d.name.to_lowercase()));
        result.devices.truncate(24);
        if result.message.is_empty()&&result.devices.is_empty(){result.message="Устройства не найдены. Включи режим сопряжения и обнови список.".into();}
    }
    if result.on==Some(false)&&result.message.is_empty(){result.message="Радио выключено.".into();}
    drop(radio);if init{unsafe{CoUninitialize();}}
    result
}

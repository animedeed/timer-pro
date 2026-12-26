#Requires -Version 7.0
# Проверяем только локальную release-сборку с новым профилем.
$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[System.Text.UTF8Encoding]::new($false)
$here=Split-Path -Parent $PSScriptRoot
$target=Join-Path $here 'target'
$exe=Join-Path $target 'release\timer_pro_wave.exe'
if(!(Test-Path -LiteralPath $exe -PathType Leaf)){throw 'Сначала соберите релиз.'}
$testedHash=(Get-FileHash -LiteralPath $exe).Hash
if(!('WavePreview' -as [type])){Add-Type -Path (Join-Path $here 'qa\WavePreview.cs')}
$root=Join-Path $target ('native-wave-test-'+[guid]::NewGuid().ToString('N'))
$null=New-Item -ItemType Directory -Path $root
$ui=Join-Path $root 'ui'
$voice=Join-Path $root 'voice'
$wav=Join-Path $root 'wav'
$null=New-Item -ItemType Directory -Path $wav
function Run-Isolated($name,[string[]]$arguments) {
  $p=Start-Process -FilePath $exe -ArgumentList $arguments -WindowStyle Hidden -PassThru
  try {
    if(!$p.WaitForExit(60000)){Stop-Process -Id $p.Id;throw "$name timed out"}
    if($p.ExitCode -ne 0){throw "$name returned exit $($p.ExitCode)"}
  }finally{$p.Dispose()}
}
[WavePreview]::Run($exe,$ui)
if(Test-Path -LiteralPath (Join-Path $ui 'native-wave-error.txt')){
  throw (Get-Content -LiteralPath (Join-Path $ui 'native-wave-error.txt') -Raw)
}
foreach($name in @('native-blocks.png','native-docked.png','native-wave-ok.txt')){
  if(!(Test-Path -LiteralPath (Join-Path $ui $name))){throw "Missing $name in $ui"}
}
Add-Type -AssemblyName System.Drawing.Common
$expected='blocks','docked','expanded','wifi','history','options','system','timers','player-paused','layout','cover-right','docked-media','toast','timer-top','docked-75','user-75','quick','events','notes','reminders','paused-75','no-art','empty','no-session','edit','player','music-settings','theme','audio','menu-75','long','system-open','keys','radios','pulse-left','pulse-right','pulse-rest','options-75','music-75','theme-75','light','bt','join-right-low','join-right-high','flyout-bud','flyout-label','flyout-opening','flyout-full','deck-label','deck-opening','deck-full','hidden-side','jarvis-listening','jarvis-reply','jarvis-both','jarvis-expired','jarvis-panel'
$measure=@{}
foreach($name in $expected){
  $path=Join-Path $ui ("native-"+$name+".png")
  if(!(Test-Path -LiteralPath $path)){throw "Missing $name in $ui"}
  $b=[System.Drawing.Bitmap]::new($path)
  try {
    $corner=$b.GetPixel(0,0).A
    $width=$b.Width
    $height=$b.Height
    if($width -lt 245 -or $height -lt 67 -or $corner -ne 0){throw "Unexpected geometry of $name in $ui"}
    $opaque=0
    for($y=4;$y -lt $height;$y+=8){for($x=4;$x -lt $width;$x+=8){if($b.GetPixel($x,$y).A -ge 128){$opaque++}}}
    if($opaque -lt 100){throw "Empty frame $name"}
    $measure[$name]=@{W=$width;H=$height;Opaque=$opaque;Alpha=$b.GetPixel([int]($width*150/424),[int]($height*32/136)).A;Art=$b.GetPixel([int]($width*75/424),[int]($height*60/136)).A}
    if($name -in @('blocks','docked','cover-right')){
      $scale=$width/424.0
      $joinX=if($name -eq 'cover-right'){274}else{150}
      $neck=0
      for($y=[int](16*$scale);$y -lt [int](53*$scale);$y++){
        if($b.GetPixel([int]($joinX*$scale),$y).A -ge 160){$neck++}
      }
      if($neck -lt 3*$scale){throw "Нет боковой перемычки в $name"}
      $measure[$name].BridgePixels=$neck
      $measure[$name].Top=$b.GetPixel([int]($joinX*$scale),1).A
    }
    if($name -in @('flyout-full','deck-full','hidden-side')){
      $neck=0
      if($name -eq 'deck-full'){
        $at=[int]($width*140/424)
        for($x=0;$x -lt $width;$x++){if($b.GetPixel($x,$at).A -ge 160){$neck++}}
        $scale=$width/424.0
      }else{
        $scale=$width/$(if($name -eq 'hidden-side'){598.0}else{742.0})
        $at=[int]($width-324*$scale)
        for($y=0;$y -lt $height;$y++){if($b.GetPixel($at,$y).A -ge 160){$neck++}}
      }
      if($neck -lt 3*$scale -or $neck -gt 23*$scale){throw "Нет тонкой перемычки в $name ($neck px)"}
      $measure[$name].BridgePixels=$neck
    }
    if($name -in @('pulse-left','pulse-right','pulse-rest')){
      # Поперечное сечение правой перемычки между плиткой действий и таймером.
      $xs=@()
      $peak=0
      for($x=[int]($width*241/424);$x -lt [int]($width*400/424);$x++){
        $pixel=$b.GetPixel($x,[int]($height/2))
        if($pixel.A -ge 160){$xs+=$x;$peak=[Math]::Max([int]$peak,([int]$pixel.R+$pixel.G+$pixel.B))}
      }
      if($xs.Count -lt 3){throw "Нет перемычки в кадре $name"}
      $measure[$name].Center=($xs|Measure-Object -Average).Average
      $measure[$name].Peak=$peak
    }
    if($name -in @('blocks','player-paused','user-75','paused-75')){
      $edge=@()
      for($x=[int]($width*36/424);$x -le [int]($width*120/424);$x+=2){
        for($y=$height-1;$y -ge $height*0.8;$y--){
          if($b.GetPixel($x,$y).A -ge 128){$edge+=$y;break}
        }
      }
      if($edge.Count -lt 14){throw "Missing album cover $name"}
      $m=$edge|Measure-Object -Minimum -Maximum
      $measure[$name].Edge=$m.Maximum-$m.Minimum
    }
    "$name $width x $height"
  }finally{$b.Dispose()}
}
foreach($n in 'blocks','user-75'){if($measure[$n].Edge -lt 2){throw "No silhouette in $n"}}
foreach($n in 'player-paused','paused-75'){if($measure[$n].Edge -gt 1){throw "Unexpected underline in $n"}}
if($measure.blocks.Top -ge 128 -or $measure.docked.Top -lt 128){throw 'Неверная верхняя кромка в свободном или закреплённом режиме.'}
if($measure.empty.Art -ge 128 -or $measure.'no-session'.Art -lt 128){throw 'No-session policy mismatch'}
if($measure.expanded.H -lt 2*$measure.docked.H -or $measure.wifi.W -le $measure.docked.W){throw 'Missing deck or quick panel'}
if($measure.'options-75'.H -ne $measure.'music-75'.H -or $measure.'options-75'.H -ne $measure.'theme-75'.H){throw 'Высота окна при переключении опций изменилась.'}
if($measure.'pulse-left'.W -ne $measure.'pulse-right'.W -or $measure.'pulse-rest'.H -ne $measure.'pulse-right'.H){throw 'Меняется размер острова в ритм музыки.'}
function Test-PanelReveal([string[]]$Frames){
    $first=$measure[$Frames[0]]
    $covered=0
    foreach($n in $Frames){
        $m=$measure[$n]
        if($m.W -ne $first.W -or $m.H -ne $first.H){throw "Скачок размеров окна в $n"}
        if($m.Opaque -le $covered){throw "Панель не увеличивается в $n"}
        $covered=$m.Opaque
    }
}
Test-PanelReveal @('flyout-bud','flyout-label','flyout-opening','flyout-full')
Test-PanelReveal @('deck-label','deck-opening','deck-full')
if($measure.'jarvis-listening'.H -ne $measure.'jarvis-reply'.H -or
   $measure.'jarvis-listening'.H -le $measure.'join-right-high'.H -or
   $measure.'jarvis-both'.H -le $measure.'jarvis-reply'.H -or
   $measure.'jarvis-expired'.H -ge $measure.'jarvis-both'.H -or
   $measure.'jarvis-expired'.H -le $measure.'join-right-high'.H -or
   $measure.'jarvis-panel'.H -le $measure.'menu-75'.H){throw 'Нарушена геометрия отклика Джарвиса и уведомлений'}
# Отдельные источники — клиентский размер HWND, область ввода Windows и
# непрозрачность всех четырёх плиток в серии кадров на настоящей поверхности Glow.
$allWindows=@(Import-Csv -LiteralPath (Join-Path $ui 'window.csv'))
$islandFrame=$measure.'user-75'
$homeVisible={([int]$_.right-[int]$_.left) -eq $islandFrame.W -and ([int]$_.bottom-[int]$_.top) -eq $islandFrame.H}
$first75=$allWindows|Where-Object $homeVisible|Select-Object -First 1
if(!$first75){throw 'Остров 75% не найден в области Windows.'}
# При изменении масштаба Windows иногда обновляет маску раньше размера окна.
# Учитываем только свою смену масштаба до открытия первой панели.
$start75=$first75
foreach($event in $allWindows){
    if([long]$event.ms -le [long]$first75.ms){continue}
    if([long]$event.ms -gt [long]$first75.ms+150 -or !($event|Where-Object $homeVisible)){break}
    $start75=$event
}
$observed=@($allWindows|Where-Object {[long]$_.ms -ge [long]$start75.ms})
$layouts=@($observed|Group-Object x,y,width,height)
if($layouts.Count -ne 1 -or $observed.Count -lt 12){throw "Окно изменилось или не хватило замеров. См. $ui\window.csv"}
foreach($event in $observed){
    if([int]$event.region -lt 2 -or [int]$event.left -lt 0 -or [int]$event.top -lt 0 -or
       [int]$event.right -gt [int]$event.width -or [int]$event.bottom -gt [int]$event.height){throw 'Некорректная область окна.'}
}
$lastWindow=$observed|Select-Object -Last 1
if(!($lastWindow|Where-Object $homeVisible)){throw 'После закрытия панелей осталась лишняя область ввода.'}
$motion=@(Import-Csv -LiteralPath (Join-Path $ui 'motion.csv'))
foreach($step in 0..6){
    $samples=@($motion|Where-Object {[int]$_.step -eq $step})
    if($samples.Count -lt 4 -or @($samples | Where-Object {$_.settled -eq '1'}).Count -lt 3){throw "Не хватило кадров на этапе $step."}
}
$minAlpha=($motion|ForEach-Object {[int]$_.alpha}|Measure-Object -Minimum).Minimum
if($minAlpha -lt 240 -or @($motion|Where-Object {$_.width -ne $start75.width -or $_.height -ne $start75.height}).Count){throw "Пропал остров или изменился размер кадра. См. $ui\motion.csv"}
"HWND $($start75.width) x $($start75.height), $($observed.Count) regions, no window move or resize at 75%. Glow: $($motion.Count) frames, minimum alpha $minAlpha."
$left=$measure.'pulse-left'
$right=$measure.'pulse-right'
$rest=$measure.'pulse-rest'
if($left.Center -ge $rest.Center-2 -or $right.Center -le $rest.Center+2){throw 'Перемычка не сместилась в обе стороны.'}
if([Math]::Min($left.Peak,$right.Peak) -le $rest.Peak+24){throw 'Не обнаружена подсветка на импульсе.'}
"Bridge x: $($left.Center) / $($rest.Center) / $($right.Center) px, RGB sums: $($left.Peak) / $($rest.Peak) / $($right.Peak)"
$measure|ConvertTo-Json -Depth 3|Set-Content (Join-Path $root 'geometry.json') -Encoding utf8
"Frames: $($expected.Count), moving edge $($measure.blocks.Edge) px, paused $($measure.'player-paused'.Edge) px"
$wave=Join-Path $wav 'silence.wav'
$f=[System.IO.BinaryWriter]::new([System.IO.File]::Create($wave))
try{
  $ascii=[System.Text.Encoding]::ASCII
  $f.Write($ascii.GetBytes('RIFF'));$f.Write([uint32]32036)
  $f.Write($ascii.GetBytes('WAVEfmt '));$f.Write([uint32]16)
  $f.Write([uint16]1);$f.Write([uint16]1);$f.Write([uint32]16000);$f.Write([uint32]32000)
  $f.Write([uint16]2);$f.Write([uint16]16)
  $f.Write($ascii.GetBytes('data'));$f.Write([uint32]32000);$f.Write([byte[]]::new(32000))
}finally{$f.Dispose()}
Run-Isolated 'Jarvis model' @('--test-profile',('"' + $voice + '"'),'--voice-test',('"' + $wav + '"'))
if(!(Test-Path -LiteralPath (Join-Path $voice 'jarvis-vosk-ok.txt'))){throw 'Jarvis native model was not verified'}
Get-Content -LiteralPath (Join-Path $ui 'native-wave-ok.txt')
Get-Content -LiteralPath (Join-Path $voice 'jarvis-vosk-ok.txt')
if((Get-FileHash -LiteralPath $exe).Hash -ne $testedHash){throw 'Во время проверки файл программы изменился.'}
[ordered]@{
  Executable=$exe; Version=(Get-Item -LiteralPath $exe).VersionInfo.ProductVersion
  Sha256=$testedHash; Frames=$expected.Count; IsolatedDesktop=$true; VoskWav=$true
  RegionSamples=$observed.Count; StableSurface=$true; MotionFrames=$motion.Count; MinAlpha=$minAlpha
} | ConvertTo-Json | Set-Content -LiteralPath (Join-Path $root 'verified-build.json') -Encoding UTF8
"QA artifacts: $root"

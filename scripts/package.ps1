# Windows PowerShell 5.1 или PowerShell 7. Предварительно нужны
# scripts\get-vosk.ps1 и cargo build --release --locked.
param([switch]$PortableOnly)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
Set-Location -LiteralPath $root
$ver = (Select-String -Path Cargo.toml -Pattern '^version = "(\d+\.\d+\.\d+)"').Matches[0].Groups[1].Value
$exe = Join-Path $root 'target\release\timer_pro_wave.exe'
$publicName = 'TimerPro2-Wave-MiniBlocks.exe'
if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw 'Сначала выполните cargo build --release --locked.' }
if ((Get-Item -LiteralPath $exe).VersionInfo.ProductVersion -ne $ver) { throw "Нужна сборка $ver." }
if ($env:GITHUB_REF -like 'refs/tags/*' -and $env:GITHUB_REF -ne "refs/tags/v$ver") { throw 'Версия Cargo.toml не соответствует тегу.' }

# Общий набор для установщика и переносной версии. В локальных папках могут
# оказаться записи, результаты тестов и старые библиотеки. Их не упаковываем.
$voice = @(
    'libgcc_s_seh-1.dll', 'libstdc++-6.dll', 'libvosk.dll', 'libwinpthread-1.dll',
    'model/README', 'model/am/final.mdl', 'model/conf/mfcc.conf', 'model/conf/model.conf',
    'model/graph/disambig_tid.int', 'model/graph/Gr.fst', 'model/graph/HCLr.fst',
    'model/graph/phones/word_boundary.int', 'model/ivector/final.dubm',
    'model/ivector/final.ie', 'model/ivector/final.mat', 'model/ivector/global_cmvn.stats',
    'model/ivector/online_cmvn.conf', 'model/ivector/splice.conf'
)
$vosk = (Resolve-Path -LiteralPath 'resources\vosk').Path
$found = @(Get-ChildItem -LiteralPath $vosk -Recurse -File -Force | ForEach-Object {
    $_.FullName.Substring($vosk.Length + 1).Replace('\','/')
})
if (Compare-Object -ReferenceObject $voice -DifferenceObject $found) {
    throw 'Состав resources\vosk отличается от штатной поставки. Проверьте scripts\get-vosk.ps1.'
}
$files = [ordered]@{}
$files[$publicName] = $exe
$files['LICENSE.txt'] = Join-Path $root 'LICENSE'
$files['THIRD_PARTY.md'] = Join-Path $root 'THIRD_PARTY.md'
foreach ($name in 'Inter-LICENSE.txt','JetBrainsMono-LICENSE.txt') {
    $files["licenses/$name"] = Join-Path $root "resources\fonts\$name"
}
foreach ($name in $voice) { $files["vosk/$name"] = Join-Path $vosk $name }
foreach ($path in $files.Values) {
    $f = Get-Item -LiteralPath $path
    if ($f.Length -eq 0 -or ($f.Attributes -band [IO.FileAttributes]::ReparsePoint)) { throw "Проверьте файл $path" }
}

$dir = Join-Path $root 'installer'
$null = New-Item -ItemType Directory -Force -Path $dir
$name = "TimerPro-$ver-portable"
$zip = Join-Path $dir "$name.zip"
$setup = Join-Path $dir "TimerPro-$ver-Setup.exe"
if (!$PortableOnly) {
    $iscc = @("$env:LOCALAPPDATA\Programs\Inno Setup 6\ISCC.exe", "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe") |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (!$iscc) { throw 'Для установщика нужен Inno Setup 6. Для сборки только ZIP используйте -PortableOnly.' }
    & $iscc /Q "/DAppVersion=$ver" setup.iss
    if ($LASTEXITCODE -ne 0 -or !(Test-Path -LiteralPath $setup)) { throw 'Ошибка сборки Inno Setup.' }
}

Add-Type -AssemblyName System.IO.Compression.FileSystem
Add-Type -AssemblyName System.IO.Compression
$tmp = Join-Path $dir ("$name-" + [guid]::NewGuid().ToString('N') + '.partial')
$archive = [IO.Compression.ZipFile]::Open($tmp, [IO.Compression.ZipArchiveMode]::Create)
try {
    foreach ($entry in $files.GetEnumerator()) {
        $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $entry.Value, "$name/$($entry.Key)")
    }
} finally { $archive.Dispose() }

$check = [IO.Compression.ZipFile]::OpenRead($tmp)
try {
    if ($check.Entries.Count -ne $files.Count) { throw 'Неверное число файлов в ZIP.' }
    foreach ($entry in $files.GetEnumerator()) {
        $z = $check.GetEntry("$name/$($entry.Key)")
        if (!$z -or $z.Length -ne (Get-Item -LiteralPath $entry.Value).Length) { throw "Повреждён $($entry.Key)" }
        $stream = $z.Open()
        try {
            if ((Get-FileHash -InputStream $stream).Hash -ne (Get-FileHash -LiteralPath $entry.Value).Hash) {
                throw "Не совпал SHA256 $($entry.Key)"
            }
        } finally { $stream.Dispose() }
    }
} finally { $check.Dispose() }
if (Test-Path -LiteralPath $zip) { [IO.File]::Replace($tmp, $zip, $null) }
else { [IO.File]::Move($tmp, $zip) }
if (!$PortableOnly) {
    $extra = Get-ChildItem -LiteralPath $dir -File | Where-Object { $_.Extension -in '.zip','.exe' -and $_.FullName -notin $zip,$setup }
    if ($extra) { throw 'В installer есть другие сборки. Перед публикацией разделите их.' }
    Get-FileHash -LiteralPath $setup
}
Get-FileHash -LiteralPath $zip

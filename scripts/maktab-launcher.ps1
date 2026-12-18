# MAKTAB - peluncur lokal untuk percobaan di browser (Windows PowerShell 5.1+).
# Dipanggil oleh start-maktab.bat / stop-maktab.bat / status-maktab.bat di akar repo.
#
#   maktab-launcher.ps1 start [prod|dev]   nyalakan PostgreSQL, backend, frontend, buka Chrome
#   maktab-launcher.ps1 stop               matikan semua proses MAKTAB dari folder ini
#   maktab-launcher.ps1 status             tampilkan status
#
# Port bisa diubah lewat variabel lingkungan MAKTAB_API_PORT / MAKTAB_WEB_PORT.
# Default sengaja bukan 3000/8080 agar tidak bentrok dengan aplikasi lain.

param(
    [ValidateSet('start', 'stop', 'status')][string]$Action = 'start',
    [ValidateSet('prod', 'dev')][string]$Mode = 'prod'
)

$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'

$Root = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$Backend = Join-Path $Root 'backend'
$Frontend = Join-Path $Root 'frontend'
$PgBin = Join-Path $Root '.devtools\pgsql\bin'
$PgData = Join-Path $Root '.devtools\pgdata'
$LogDir = Join-Path $Root 'data\logs'

$ApiPort = 8180; if ($env:MAKTAB_API_PORT) { $ApiPort = [int]$env:MAKTAB_API_PORT }
$WebPort = 3180; if ($env:MAKTAB_WEB_PORT) { $WebPort = [int]$env:MAKTAB_WEB_PORT }
$PgPort = 54329
$ApiUrl = "http://127.0.0.1:$ApiPort"
# Alamat situs memakai nama host "localhost" (wajib untuk passkey/WebAuthn);
# server tetap hanya mendengarkan di 127.0.0.1. Pemeriksaan kesiapan memakai IP.
$WebUrl = "http://localhost:$WebPort"
$WebProbe = "http://127.0.0.1:$WebPort"

# Jalankan program eksternal tanpa menganggap keluaran stderr sebagai kegagalan.
function Invoke-Native([scriptblock]$block) {
    $old = $ErrorActionPreference
    $ErrorActionPreference = 'Continue'
    try { & $block } finally { $ErrorActionPreference = $old }
}

function Write-Step([string]$m) { Write-Host "==> $m" -ForegroundColor Cyan }
function Write-Ok([string]$m) { Write-Host "    $m" -ForegroundColor Green }
function Write-Info([string]$m) { Write-Host "    $m" }
function Stop-WithError([string]$m) { Write-Host ""; Write-Host "GAGAL: $m" -ForegroundColor Red; exit 1 }

function Test-IsOurs($proc) {
    if (-not $proc) { return $false }
    $text = ("" + $proc.ExecutablePath + " " + $proc.CommandLine) -replace '/', '\'
    return $text.ToLower().Contains($Root.ToLower())
}

function Get-PortOwner([int]$port) {
    $c = Get-NetTCPConnection -LocalPort $port -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1
    if (-not $c) { return $null }
    $p = Get-CimInstance Win32_Process -Filter "ProcessId=$($c.OwningProcess)"
    if ($p) { return $p }
    return [pscustomobject]@{ ProcessId = $c.OwningProcess; Name = '?'; ExecutablePath = ''; CommandLine = '' }
}

function Assert-PortUsable([int]$port, [string]$what) {
    $owner = Get-PortOwner $port
    if (-not $owner) { return 'free' }
    if (Test-IsOurs $owner) { return 'ours' }
    Stop-WithError ("Port $port (untuk $what) sudah dipakai program lain: $($owner.Name) PID $($owner.ProcessId). " +
        "Tutup program itu, atau pakai port lain, mis.: set MAKTAB_WEB_PORT=3280 lalu jalankan lagi.")
}

function Get-NewestWrite([string[]]$paths, [string[]]$include) {
    $newest = [datetime]::MinValue
    foreach ($p in $paths) {
        if (-not (Test-Path $p)) { continue }
        $item = Get-Item $p
        if ($item.PSIsContainer) {
            $f = Get-ChildItem $p -Recurse -File -Include $include -ErrorAction SilentlyContinue |
                Sort-Object LastWriteTime -Descending | Select-Object -First 1
            if ($f -and $f.LastWriteTime -gt $newest) { $newest = $f.LastWriteTime }
        } elseif ($item.LastWriteTime -gt $newest) { $newest = $item.LastWriteTime }
    }
    return $newest
}

function Wait-Http([string]$url, [int]$timeoutSec, $proc, [string]$logFile) {
    $deadline = (Get-Date).AddSeconds($timeoutSec)
    while ((Get-Date) -lt $deadline) {
        if ($proc -and $proc.HasExited) {
            if ($logFile -and (Test-Path $logFile)) { Get-Content $logFile -Tail 25 | ForEach-Object { Write-Host "    | $_" -ForegroundColor DarkGray } }
            Stop-WithError "Proses berhenti sebelum siap (kode $($proc.ExitCode)). Log: $logFile"
        }
        try {
            $r = Invoke-WebRequest -Uri $url -UseBasicParsing -TimeoutSec 5
            if ($r.StatusCode -lt 500) { return }
        } catch {
            $resp = $_.Exception.Response
            if ($resp -and [int]$resp.StatusCode -lt 500) { return }
        }
        Start-Sleep -Milliseconds 700
    }
    Stop-WithError "Tidak ada respons dari $url setelah $timeoutSec detik. Log: $logFile"
}

function Get-MaktabProcesses {
    Get-CimInstance Win32_Process | Where-Object {
        ($_.Name -eq 'maktab-server.exe' -or $_.Name -eq 'node.exe') -and (Test-IsOurs $_)
    }
}

function Start-Hidden([string]$file, [string[]]$arguments, [string]$cwd, [string]$name) {
    $out = Join-Path $LogDir "$name.log"
    $err = Join-Path $LogDir "$name.err.log"
    $p = Start-Process -FilePath $file -ArgumentList $arguments -WorkingDirectory $cwd -WindowStyle Hidden `
        -RedirectStandardOutput $out -RedirectStandardError $err -PassThru
    return @{ Proc = $p; Log = $err }
}

# ------------------------------------------------------------------ stop
function Invoke-Stop {
    Write-Step "Menghentikan backend dan frontend MAKTAB"
    $procs = @(Get-MaktabProcesses)
    if ($procs.Count -eq 0) { Write-Info "tidak ada yang berjalan" }
    foreach ($p in $procs) {
        Write-Info "stop $($p.Name) PID $($p.ProcessId)"
        Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
    }
    Write-Step "Menghentikan PostgreSQL (port $PgPort)"
    $owner = Get-PortOwner $PgPort
    if ($owner -and (Test-IsOurs $owner)) {
        Invoke-Native { & (Join-Path $PgBin 'pg_ctl.exe') -D $PgData -m fast -w stop } | Out-Null
        Write-Ok "PostgreSQL dihentikan"
    } else { Write-Info "tidak berjalan" }
}

# ------------------------------------------------------------------ status
function Invoke-Status {
    foreach ($s in @(@{ N = 'PostgreSQL'; P = $PgPort }, @{ N = 'Backend   '; P = $ApiPort }, @{ N = 'Frontend  '; P = $WebPort })) {
        $o = Get-PortOwner $s.P
        if (-not $o) { Write-Host "$($s.N) port $($s.P): mati" }
        elseif (Test-IsOurs $o) { Write-Host "$($s.N) port $($s.P): BERJALAN (PID $($o.ProcessId))" -ForegroundColor Green }
        else { Write-Host "$($s.N) port $($s.P): dipakai program lain ($($o.Name) PID $($o.ProcessId))" -ForegroundColor Yellow }
    }
    $others = @(Get-MaktabProcesses)
    if ($others.Count) { Write-Host "Proses MAKTAB dari folder ini: $(@($others | ForEach-Object { "$($_.Name)#$($_.ProcessId)" }) -join ', ')" }
}

# ------------------------------------------------------------------ start
function Invoke-Start {
    New-Item -ItemType Directory -Force $LogDir | Out-Null

    Write-Step "Memeriksa prasyarat"
    if (-not (Test-Path (Join-Path $Backend '.env'))) { Stop-WithError "backend\.env tidak ada. Salin .env.example ke backend\.env lalu isi nilainya (lihat README)." }
    if (-not (Test-Path (Join-Path $PgBin 'pg_ctl.exe'))) { Stop-WithError "PostgreSQL portabel tidak ditemukan di .devtools\pgsql (lihat PROJECT_STATUS.md)." }
    if (-not (Test-Path $PgData)) { Stop-WithError "Data PostgreSQL .devtools\pgdata tidak ada." }
    $node = Get-Command node.exe -ErrorAction SilentlyContinue
    if (-not $node) { Stop-WithError "Node.js tidak ditemukan di PATH. Pasang Node.js 20+." }
    Write-Ok "OK (mode frontend: $Mode)"

    # --- PostgreSQL
    Write-Step "PostgreSQL (port $PgPort)"
    if ((Assert-PortUsable $PgPort 'PostgreSQL') -eq 'ours') { Write-Ok "sudah berjalan" }
    else {
        $pgLog = Join-Path $Root '.devtools\pg.log'
        Start-Process -FilePath (Join-Path $PgBin 'pg_ctl.exe') -ArgumentList @('-D', "`"$PgData`"", '-l', "`"$pgLog`"", '-w', 'start') `
            -WindowStyle Hidden -PassThru | ForEach-Object { $_.WaitForExit() }  # -Wait ikut menunggu proses postgres
        if (-not (Get-PortOwner $PgPort)) { Stop-WithError "PostgreSQL gagal menyala. Lihat .devtools\pg.log" }
        Write-Ok "menyala"
    }

    # --- Backend
    Write-Step "Backend API (port $ApiPort)"
    $apiState = Assert-PortUsable $ApiPort 'backend'
    if ($apiState -eq 'ours') { Write-Ok "sudah berjalan" }
    else {
        $running = @(Get-MaktabProcesses | Where-Object { $_.Name -eq 'maktab-server.exe' })
        if ($running.Count) {
            Stop-WithError ("Backend MAKTAB lain dari folder ini sudah berjalan (PID $($running[0].ProcessId)) di port lain " +
                "dan memegang kunci indeks. Jalankan stop-maktab.bat dulu.")
        }
        $srcTime = Get-NewestWrite @((Join-Path $Backend 'crates'), (Join-Path $Backend 'Cargo.toml'), (Join-Path $Backend 'Cargo.lock')) @('*.rs', '*.sql', '*.toml')
        $release = Join-Path $Backend 'target\release\maktab-server.exe'
        $debug = Join-Path $Backend 'target\debug\maktab-server.exe'
        $exe = $null
        if ((Test-Path $release) -and (Get-Item $release).LastWriteTime -ge $srcTime) { $exe = $release }
        else {
            $cargo = Join-Path $env:USERPROFILE '.cargo\bin\cargo.exe'
            if (-not (Test-Path $cargo)) { $c = Get-Command cargo.exe -ErrorAction SilentlyContinue; if ($c) { $cargo = $c.Source } else { $cargo = $null } }
            if ($cargo) {
                Write-Info "binary release belum ada/usang - membangun (bisa beberapa menit)..."
                Push-Location $Backend
                try { Invoke-Native { & $cargo build --release -p maktab-server }; if ($LASTEXITCODE -ne 0) { Stop-WithError "cargo build gagal" } }
                finally { Pop-Location }
                $exe = $release
            } elseif (Test-Path $release) { $exe = $release; Write-Info "PERINGATAN: binary mungkin usang dan cargo tidak tersedia" }
            elseif (Test-Path $debug) { $exe = $debug; Write-Info "PERINGATAN: memakai binary debug (lebih lambat)" }
            else { Stop-WithError "Binary backend tidak ada dan Rust (cargo) tidak terpasang." }
        }
        $env:BIND_ADDR = "127.0.0.1:$ApiPort"
        $env:PUBLIC_BASE_URL = $WebUrl
        $env:COOKIE_SECURE = 'false'
        $b = Start-Hidden $exe @('serve') $Backend 'backend'
        Wait-Http "$ApiUrl/api/healthz" 90 $b.Proc $b.Log
        Write-Ok "siap ($(Split-Path (Split-Path $exe -Parent) -Leaf) build)"
    }

    # --- Frontend
    Write-Step "Frontend web (port $WebPort, mode $Mode)"
    $env:BACKEND_URL = $ApiUrl
    $env:NEXT_PUBLIC_SITE_URL = $WebUrl
    $env:NEXT_TELEMETRY_DISABLED = '1'
    $webState = Assert-PortUsable $WebPort 'frontend'
    if ($webState -eq 'ours') { Write-Ok "sudah berjalan" }
    else {
        if (-not (Test-Path (Join-Path $Frontend 'node_modules\next'))) {
            Write-Info "memasang dependensi npm..."
            Push-Location $Frontend
            try { Invoke-Native { & npm.cmd ci }; if ($LASTEXITCODE -ne 0) { Stop-WithError "npm ci gagal" } } finally { Pop-Location }
        }
        if ($Mode -eq 'dev') {
            $nextBin = Join-Path $Frontend 'node_modules\next\dist\bin\next'
            $w = Start-Hidden $node.Source @("`"$nextBin`"", 'dev', '-p', "$WebPort", '-H', '127.0.0.1') $Frontend 'frontend'
            Write-Info "mode dev: kompilasi halaman pertama bisa 10-60 detik"
            Wait-Http "$WebProbe/" 300 $w.Proc $w.Log
        } else {
            $next = Join-Path $Frontend '.next'
            $buildId = Join-Path $next 'BUILD_ID'
            $marker = Join-Path $next 'maktab-launcher.txt'
            $want = "backend=$ApiUrl site=$WebUrl"
            $srcTime = Get-NewestWrite @((Join-Path $Frontend 'src'), (Join-Path $Frontend 'public'), (Join-Path $Frontend 'next.config.ts'), (Join-Path $Frontend 'package.json')) @('*')
            $needBuild = -not (Test-Path $buildId)
            if (-not $needBuild) { $needBuild = (Get-Item $buildId).LastWriteTime -lt $srcTime }
            if (-not $needBuild) { $needBuild = -not (Test-Path $marker) -or ((Get-Content $marker -Raw).Trim() -ne $want) }
            if ($needBuild) {
                Write-Info "membangun frontend produksi (sekitar 1-3 menit, hanya bila kode berubah)..."
                Push-Location $Frontend
                try { Invoke-Native { & npm.cmd run build }; if ($LASTEXITCODE -ne 0) { Stop-WithError "npm run build gagal" } } finally { Pop-Location }
                Set-Content -Path $marker -Value $want -Encoding ASCII
            } else { Write-Info "build produksi masih baru, dipakai ulang" }
            $standalone = Join-Path $next 'standalone'
            $server = Join-Path $standalone 'server.js'
            if (-not (Test-Path $server)) { Stop-WithError "frontend\.next\standalone\server.js tidak ada setelah build." }
            # Output standalone tidak menyertakan aset statis; salin seperti di Dockerfile.
            $dstStatic = Join-Path $standalone '.next\static'
            if (Test-Path $dstStatic) { Remove-Item $dstStatic -Recurse -Force }
            Copy-Item (Join-Path $next 'static') $dstStatic -Recurse
            $pub = Join-Path $Frontend 'public'
            if (Test-Path $pub) {
                $dstPub = Join-Path $standalone 'public'
                if (Test-Path $dstPub) { Remove-Item $dstPub -Recurse -Force }
                Copy-Item $pub $dstPub -Recurse
            }
            $env:PORT = "$WebPort"
            $env:HOSTNAME = '127.0.0.1'
            $env:NODE_ENV = 'production'
            $w = Start-Hidden $node.Source @("`"$server`"") $standalone 'frontend'
            Wait-Http "$WebProbe/" 90 $w.Proc $w.Log
        }
        Write-Ok "siap"
    }

    # --- Browser (MAKTAB_NO_BROWSER=1: jangan buka browser, mis. saat restart otomatis)
    if ($env:MAKTAB_NO_BROWSER) { Write-Info "Aplikasi: $WebUrl" } else {
    Write-Step "Membuka $WebUrl di Chrome"
    $chrome = @(
        (Join-Path $env:ProgramFiles 'Google\Chrome\Application\chrome.exe'),
        (Join-Path ${env:ProgramFiles(x86)} 'Google\Chrome\Application\chrome.exe'),
        (Join-Path $env:LOCALAPPDATA 'Google\Chrome\Application\chrome.exe')
    ) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if ($chrome) { Start-Process -FilePath $chrome -ArgumentList $WebUrl }
    else { Write-Info "Chrome tidak ditemukan - membuka browser bawaan"; Start-Process $WebUrl }
    }

    $adminLine = Select-String -Path (Join-Path $Backend '.env') -Pattern '^BOOTSTRAP_ADMIN_EMAIL=(.+)$' | Select-Object -First 1
    Write-Host ""
    Write-Host "MAKTAB berjalan." -ForegroundColor Green
    Write-Host "  Situs        : $WebUrl"
    Write-Host "  Panel admin  : $WebUrl/admin"
    Write-Host "  API backend  : $ApiUrl/api/healthz"
    if ($adminLine) { Write-Host "  Login admin  : $($adminLine.Matches[0].Groups[1].Value)  (kata sandi: BOOTSTRAP_ADMIN_PASSWORD di backend\.env)" }
    Write-Host "  Log          : $LogDir"
    Write-Host "  Matikan      : stop-maktab.bat"
}

switch ($Action) {
    'start' { Invoke-Start }
    'stop' { Invoke-Stop }
    'status' { Invoke-Status }
}
exit 0

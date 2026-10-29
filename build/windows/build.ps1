# Run from PowerShell on Windows 10/11 x64. Native dependencies/Rust run in
# the SAME pinned Linux container as Debian; no VS/MSYS2 host setup is needed.
param(
    [ValidateSet('x64', 'x86')][string]$Architecture = 'x64'
)
$ErrorActionPreference = 'Stop'
$Root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path

function Invoke-Docker {
    & docker @args
    if ($LASTEXITCODE -ne 0) { throw "Docker failed with exit code $LASTEXITCODE" }
}

if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
    if (Get-Command winget -ErrorAction SilentlyContinue) {
        & winget install --exact --id Docker.DockerDesktop --accept-package-agreements --accept-source-agreements
        if ($LASTEXITCODE -ne 0) { throw 'Docker Desktop installation failed; check whether Windows requested a restart.' }
    } else {
        # Windows installations without App Installer/winget need no manual tool
        # download. Trust the official HTTPS endpoint AND Windows Authenticode.
        $Installer = Join-Path $env:TEMP ('ctp-docker-' + [Guid]::NewGuid().ToString('N') + '.exe')
        try {
            [Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12
            Invoke-WebRequest -UseBasicParsing -Uri 'https://desktop.docker.com/win/main/amd64/Docker%20Desktop%20Installer.exe' -OutFile $Installer
            $Signature = Get-AuthenticodeSignature -LiteralPath $Installer
            if ($Signature.Status -ne 'Valid' -or $Signature.SignerCertificate.Subject -notmatch '(^|,\s*)O=Docker Inc\.?($|,)') {
                throw 'Docker Desktop installer signature/publisher verification failed.'
            }
            $Process = Start-Process -FilePath $Installer -Verb RunAs -Wait -PassThru -ArgumentList @('install', '--quiet', '--accept-license', '--backend=wsl-2')
            if ($Process.ExitCode -notin @(0, 3010)) { throw "Docker Desktop installer failed ($($Process.ExitCode))." }
        } finally {
            if (Test-Path -LiteralPath $Installer) { Remove-Item -LiteralPath $Installer -Force }
        }
    }
    throw 'Docker Desktop installed. Enable WSL2/virtualization if prompted, reboot if required, start Docker Desktop in Linux-container mode, reopen PowerShell and rerun this command.'
}
Invoke-Docker info
$Image = "ctp-client-windows:$Architecture"
Invoke-Docker build --platform linux/amd64 --build-arg "ARCH=$Architecture" -t $Image (Join-Path $Root 'build/windows')
$Revision = 'unknown'
if (Get-Command git -ErrorAction SilentlyContinue) {
    $Candidate = & git -C $Root rev-parse HEAD
    if ($LASTEXITCODE -eq 0) { $Revision = $Candidate }
}
$Jobs = '2'
if ($env:CTP_BUILD_JOBS) { $Jobs = $env:CTP_BUILD_JOBS }
$Container = & docker create --platform linux/amd64 `
    --mount "type=bind,source=$Root,target=/src,readonly" `
    --mount 'type=volume,target=/work' `
    --env "CTP_BUILD_REVISION=$Revision" --env "CTP_BUILD_JOBS=$Jobs" $Image
if ($LASTEXITCODE -ne 0) { throw 'Could not create the Windows build container.' }
try {
    Invoke-Docker start -a $Container
    $Status = & docker inspect --format '{{.State.ExitCode}}' $Container
    if ($LASTEXITCODE -ne 0 -or $Status -ne '0') { throw "Windows build failed ($Status)" }
    $Output = Join-Path $Root "dist/windows-$Architecture"
    New-Item -ItemType Directory -Force -Path $Output | Out-Null
    Invoke-Docker cp "${Container}:/out/." $Output
    Write-Host "Windows runtime ZIP, sources and SHA256: $Output"
} finally {
    & docker rm -fv $Container | Out-Null
    if ($LASTEXITCODE -ne 0) { Write-Warning "Could not remove build container $Container" }
}

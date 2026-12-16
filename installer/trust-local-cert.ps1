<#
.SYNOPSIS
  Creates a local trusted Authenticode certificate on Windows 11 and signs
  velox-player.exe and velox-player-setup.exe so Windows SmartScreen/UAC does
  not display "Unknown Publisher" on this machine.
  Note: For public distribution to other PCs without warnings, use an EV/OV
  Code Signing Certificate or Microsoft Trusted Signing in GitHub Actions.
#>
param(
    [string]$Subject = "CN=Velox Media Local Signer",
    [string]$ExePath = "..\target\x86_64-pc-windows-msvc\release\velox-player.exe",
    [string]$SetupPath = ".\Output\velox-player-setup.exe"
)

$ErrorActionPreference = "Stop"

$cert = Get-ChildItem Cert:\LocalMachine\My -CodeSigningCert |
    Where-Object { $_.Subject -eq $Subject } |
    Select-Object -First 1

if (-not $cert) {
    $cert = New-SelfSignedCertificate `
        -Type CodeSigningCert `
        -Subject $Subject `
        -CertStoreLocation "Cert:\LocalMachine\My" `
        -NotAfter (Get-Date).AddYears(5)
}

$tmpCer = Join-Path $env:TEMP "velox-local-signer.cer"
Export-Certificate -Cert $cert -FilePath $tmpCer | Out-Null
Import-Certificate -FilePath $tmpCer -CertStoreLocation "Cert:\LocalMachine\Root" | Out-Null
Import-Certificate -FilePath $tmpCer -CertStoreLocation "Cert:\LocalMachine\TrustedPublisher" | Out-Null
Remove-Item $tmpCer -Force -ErrorAction SilentlyContinue

foreach ($target in @($ExePath, $SetupPath)) {
    if (Test-Path $target) {
        Set-AuthenticodeSignature -FilePath $target -Certificate $cert -HashAlgorithm SHA256 | Out-Null
        Write-Host "Signed: $target"
    }
}

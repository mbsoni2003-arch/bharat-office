# Build Bharat Office (--release) on Windows and package an .msi (WiX v4) + portable .zip.
param(
    [string]$Version = "0.21.0",
    [string]$OutDir = "$PSScriptRoot\..\..\dist"
)

$ErrorActionPreference = "Stop"
$RootDir = Resolve-Path "$PSScriptRoot\..\.."
$Manifest = Join-Path $RootDir "wordcraft\Cargo.toml"

Write-Host "==> Building Bharat Office release binary for Windows..."
cargo build --release --manifest-path $Manifest -p bharat-office

$ExePath = Join-Path $RootDir "wordcraft\target\release\bharat-office.exe"
if (-not (Test-Path $ExePath)) {
    throw "Expected binary not found at $ExePath"
}

New-Item -ItemType Directory -Force -Path $OutDir | Out-Null
$ZipPath = Join-Path $OutDir "BharatOffice-$Version-windows-x64.zip"
Compress-Archive -Path $ExePath -DestinationPath $ZipPath -Force
Write-Host "==> Created portable archive: $ZipPath"

if (Get-Command wix -ErrorAction SilentlyContinue) {
    $Wxs = Join-Path $OutDir "BharatOffice.wxs"
    @"
<Wix xmlns="http://wixtoolset.org/schemas/v4/wxs">
  <Package Name="Bharat Office" Manufacturer="Bharat Office Contributors" Version="$Version"
           UpgradeCode="7B94B72D-9B4B-4F31-9B18-8E5F08D3B001">
    <MediaTemplate EmbedCab="yes" />
    <StandardDirectory Id="ProgramFiles64Folder">
      <Directory Id="INSTALLFOLDER" Name="Bharat Office">
        <Component Id="MainExe" Guid="*">
          <File Source="$ExePath" KeyPath="yes" />
        </Component>
      </Directory>
    </StandardDirectory>
    <Feature Id="Main" Title="Bharat Office" Level="1">
      <ComponentRef Id="MainExe" />
    </Feature>
  </Package>
</Wix>
"@ | Set-Content -Path $Wxs -Encoding UTF8
    $MsiPath = Join-Path $OutDir "BharatOffice-$Version-x64.msi"
    wix build $Wxs -o $MsiPath
    Write-Host "==> Created Windows installer: $MsiPath"
} else {
    Write-Host "NOTE: WiX v4 CLI ('wix') not installed; install via 'dotnet tool install --global wix' to build .msi."
}

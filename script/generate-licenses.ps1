$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

$CARGO_ABOUT_VERSION = (Get-Content -Raw script/licenses/cargo-about-version).Trim()
$outputFile=$args[0] ? $args[0] : "$(Get-Location)/assets/licenses.md"
$templateFile="script/licenses/template.md.hbs"

if (-not (Get-Command cargo-about -CommandType Application -ErrorAction SilentlyContinue) -or
    (cargo about --version) -ne "cargo-about $CARGO_ABOUT_VERSION") {
    Write-Host "Installing cargo-about@$CARGO_ABOUT_VERSION..."
    cargo install --locked --features cli "cargo-about@$CARGO_ABOUT_VERSION"
} else {
    Write-Host "cargo-about@$CARGO_ABOUT_VERSION is already installed"
}

Write-Host "Generating cargo licenses"

$flags = @('--locked')
if (-not $env:ALLOW_MISSING_LICENSES) { $flags += '--fail' }
# cargo-about requires -o on PowerShell and replaces the file, so prepend notices afterwards.
cargo about generate @flags -c script/licenses/zed-licenses.toml $templateFile -o $outputFile

Write-Host "Applying replacements"
$replacements = @{
    '&quot;' = '"'
    '&#x27;' = "'"
    '&#x3D;' = '='
    '&#x60;' = '`'
    '&lt;'   = '<'
    '&gt;'   = '>'
}
$content = Get-Content -LiteralPath $outputFile -Raw
foreach ($find in $replacements.keys) {
    $content = $content.Replace($find, $replacements[$find])
}
@(
    "# ###### THEME LICENSES ######`n"
    Get-Content assets/themes/LICENSES
    "`n# ###### ICON LICENSES ######`n"
    Get-Content assets/icons/LICENSES
    "`n# ###### CODE LICENSES ######`n"
    $content
) | Set-Content -LiteralPath $outputFile

Write-Host "generate-licenses completed. See $outputFile"

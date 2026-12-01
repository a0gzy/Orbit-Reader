# Puts the Android signing key and the Dropbox app key into the secrets of the
# GitHub repository, so the Release workflow can sign the APK. Reads them from
# android\local.properties; the values are sent only to GitHub (gh secret set).
#
#   .\scripts\set-release-secrets.ps1
#   .\scripts\set-release-secrets.ps1 -Repo a0gzy/Orbit-Reader
param([string]$Repo = 'a0gzy/Orbit-Reader')

$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$file = Join-Path $root 'android\local.properties'
if (-not (Test-Path $file)) { throw "Not found: $file" }

$props = @{}
foreach ($line in Get-Content $file) {
    if ($line -match '^\s*([^#=]+?)\s*=\s*(.*)$') { $props[$Matches[1]] = $Matches[2] }
}
foreach ($key in 'signing.storeFile', 'signing.storePassword', 'signing.keyAlias') {
    if (-not $props[$key]) { throw "No $key in local.properties" }
}
# local.properties escapes ':' and '\' in paths.
$store = $props['signing.storeFile'] -replace '\\:', ':' -replace '\\\\', '\'
if (-not (Test-Path $store)) { throw "Signing key not found: $store" }

$keystore = [Convert]::ToBase64String([IO.File]::ReadAllBytes($store))
$keystore | gh secret set ANDROID_KEYSTORE_BASE64 --repo $Repo
$props['signing.storePassword'] | gh secret set ANDROID_KEYSTORE_PASSWORD --repo $Repo
$props['signing.keyAlias'] | gh secret set ANDROID_KEY_ALIAS --repo $Repo
if ($props['dropbox.appKey']) {
    $props['dropbox.appKey'] | gh secret set DROPBOX_APP_KEY --repo $Repo
} else {
    Write-Output 'No dropbox.appKey in local.properties: the APK will ask for a key in settings.'
}
Write-Output "Secrets set for $Repo."
